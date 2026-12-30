//! Settings.writePackageLPr for a new, unshared shell installation.
//! The document owner appends signing data before closing the package.

use crate::core::constants::android::apk::ARM64_ABI;
use crate::core::constants::android::identity::SHELL_PACKAGE;
use super::{PackageState, validate_code_path};
use crate::android::{
    binary_xml::intern,
    package::{Manifest, app_info, manifest::is_package_name},
};
use std::{collections::BTreeMap, io};

#[derive(Default)]
pub(super) struct Document {
    pub(super) bytes: Vec<u8>,
    strings: BTreeMap<&'static [u8], u16>,
}

impl Document {
    pub(super) fn emit(&mut self, kind: u8, key: &'static [u8], bytes: &[u8]) -> io::Result<()> {
        let length = if matches!(kind, 0x2f | 0x4f | 0x5f) {
            Some(u16::try_from(bytes.len()).map_err(|_| io::ErrorKind::InvalidData)?)
        } else {
            None
        };
        self.bytes.push(kind);
        intern(&mut self.strings, &mut self.bytes, key)?;
        if let Some(len) = length {
            self.bytes.extend(len.to_be_bytes());
        }
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
}

pub(super) fn start_package(
    doc: &mut Document,
    manifest: &Manifest,
    state: &PackageState,
    modified_ms: i64,
    domain: [u8; 36],
    libraries: Option<&crate::android::package::system_config::AbsentOptionalLibraries>,
) -> io::Result<()> {
    let name = &manifest.package;
    let code = &state.code_path;
    let info = app_info::scan_info_with_libraries(manifest, libraries)?;
    let invalid = io::ErrorKind::InvalidData;
    if !is_package_name(name)
        || !app_info::APPLICATION_UIDS.contains(&(state.app_id as u32))
        || modified_ms <= 0
        || state.first_install_time <= 0
        || state.first_install_time != state.last_update_time
        || state.se_info != app_info::default_se_info(info.target_sdk_version)
        || info.is_system_or_platform_signed()
    {
        return Err(invalid.into());
    }
    validate_code_path(code, name)?;
    if !matches!(state.primary_cpu_abi.as_deref(), None | Some(ARM64_ABI)) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let lib = format!("{code}/lib");
    if lib.len() > u16::MAX as usize {
        return Err(invalid.into());
    }
    write_header(
        doc,
        &Header {
            name,
            code,
            lib: &lib,
            abi: state.primary_cpu_abi.as_deref(),
            uid: state.app_id as u32,
            modified_ms,
            updated_ms: state.last_update_time,
            domain,
        },
        &app_info::ImageFields {
            flags: info.flags,
            private_flags: info.private_flags,
            target_sdk_version: info.target_sdk_version,
            long_version_code: info.long_version_code,
        },
    )
}

pub(super) struct Header<'a> {
    pub(super) name: &'a str,
    pub(super) code: &'a str,
    pub(super) lib: &'a str,
    pub(super) abi: Option<&'a str>,
    pub(super) uid: u32,
    pub(super) modified_ms: i64,
    pub(super) updated_ms: i64,
    pub(super) domain: [u8; 36],
}

pub(super) fn write_header(
    doc: &mut Document,
    h: &Header<'_>,
    info: &app_info::ImageFields,
) -> io::Result<()> {
    let Header {
        name,
        code,
        lib,
        abi,
        uid,
        modified_ms,
        updated_ms,
        domain,
    } = *h;
    if modified_ms < 0 || updated_ms <= 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // All string values here are ASCII and therefore identical in modified UTF-8.
    doc.emit(0x32, b"package", &[])?;
    doc.emit(0x2f, b"name", name.as_bytes())?;
    doc.emit(0x2f, b"codePath", code.as_bytes())?;
    doc.emit(0x2f, b"nativeLibraryPath", lib.as_bytes())?;
    if let Some(abi) = abi {
        doc.emit(0x2f, b"primaryCpuAbi", abi.as_bytes())?;
    }
    doc.emit(0x6f, b"publicFlags", &info.flags.to_be_bytes())?;
    doc.emit(0x6f, b"privateFlags", &info.private_flags.to_be_bytes())?;
    doc.emit(0x9f, b"ft", &modified_ms.to_be_bytes())?;
    doc.emit(0x9f, b"ut", &updated_ms.to_be_bytes())?;
    doc.emit(0x8f, b"version", &info.long_version_code.to_be_bytes())?;
    doc.emit(
        0x6f,
        b"targetSdkVersion",
        &info.target_sdk_version.to_be_bytes(),
    )?;
    doc.emit(0xdf, b"scannedAsStoppedSystemApp", &[])?;
    if app_info::APPLICATION_UIDS.contains(&uid) {
        doc.emit(0x6f, b"userId", &uid.to_be_bytes())?;
        doc.emit(0xdf, b"isSdkLibrary", &[])?;
    } else {
        doc.emit(0x6f, b"sharedUserId", &uid.to_be_bytes())?;
    }
    doc.emit(0x6f, b"packageSource", &0i32.to_be_bytes())?;
    if info.flags & app_info::FLAG_SYSTEM != 0 {
        doc.emit(0xcf, b"isOrphaned", &[])?;
    } else {
        doc.emit(0x2f, b"installInitiator", SHELL_PACKAGE.as_bytes())?;
    }
    doc.emit(0xaf, b"loadingProgress", &1f32.to_be_bytes())?;
    doc.emit(0x9f, b"loadingCompletedTime", &0i64.to_be_bytes())?;
    doc.emit(0x2f, b"domainSetId", &domain)?;
    doc.emit(0x6f, b"appMetadataSource", &0i32.to_be_bytes())
}

/// LegacyPermissionSettings writes definitions, never the grants of a UID.
pub(super) fn permissions(
    doc: &mut Document,
    registry: &crate::android::permissions::Permissions,
) -> io::Result<()> {
    use crate::android::{binder::bundle::java_hash, package::permission_decl::PROTECTION_NORMAL};
    let mut rows = BTreeMap::new();
    for row in registry.definitions() {
        if !row.name.is_ascii()
            || row.name.contains('\0')
            || row.name.len() > u16::MAX as usize
            || (row.package != "android" && !is_package_name(&row.package))
            || row.package.len() > u16::MAX as usize
            || rows.insert(java_hash(&row.name), row).is_some()
        {
            return Err(io::ErrorKind::Unsupported.into());
        }
    }
    let mut tree_rows = BTreeMap::new();
    for row in registry.permission_trees() {
        if row.name.is_empty()
            || row.name.contains('\0')
            || row.name.len() > u16::MAX as usize
            || (row.package != "android" && !is_package_name(&row.package))
            || row.package.len() > u16::MAX as usize
            || tree_rows.insert(java_hash(&row.name), row).is_some()
        {
            return Err(io::ErrorKind::Unsupported.into());
        }
    }
    doc.emit(0x32, b"permission-trees", &[])?;
    for row in tree_rows.into_values() {
        doc.emit(0x32, b"item", &[])?;
        doc.emit(0x2f, b"name", row.name.as_bytes())?;
        doc.emit(0x2f, b"package", row.package.as_bytes())?;
        doc.emit(0x33, b"item", &[])?;
    }
    doc.emit(0x33, b"permission-trees", &[])?;
    doc.emit(0x32, b"permissions", &[])?;
    for row in rows.into_values() {
        doc.emit(0x32, b"item", &[])?;
        doc.emit(0x2f, b"name", row.name.as_bytes())?;
        doc.emit(0x2f, b"package", row.package.as_bytes())?;
        if row.protection_level != PROTECTION_NORMAL {
            doc.emit(0x6f, b"protection", &row.protection_level.to_be_bytes())?;
        }
        doc.emit(0x33, b"item", &[])?;
    }
    doc.emit(0x33, b"permissions", &[])
}

#[cfg(test)]
pub(super) fn compare_permissions(
    xml: &[u8],
    registry: &crate::android::permissions::Permissions,
) -> io::Result<()> {
    use crate::android::binary_xml::package_sections;
    let mut doc = Document::default();
    permissions(&mut doc, registry)?;
    let expected = package_sections(xml, true)?;
    println!(
        "{} permissions, {} bytes",
        registry.definitions().len(),
        doc.bytes.len()
    );
    assert_eq!(doc.bytes.len(), expected.len());
    assert!(doc.bytes == expected);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::{
        binary_xml::named_records,
        package::{inspect, inspection_for_tests::counter},
    };
    fn document(m: &Manifest, p: &PackageState, ft: i64) -> io::Result<Vec<u8>> {
        let mut doc = Document::default();
        doc.bytes.extend(b"ABX\0\x10");
        doc.emit(0x32, b"packages", &[])?;
        start_package(&mut doc, m, p, ft, crate::android::uuid::random_v4()?, None)?;
        doc.emit(0x33, b"package", &[])?;
        doc.emit(0x33, b"packages", &[])?;
        doc.bytes.push(0x11);
        Ok(doc.bytes)
    }
    #[test]
    fn permission_records_keep_first_owner_and_refuse_unknown_hash_order() -> io::Result<()> {
        use crate::android::{package::permission_decl::test_manifest, permissions::Permissions};
        let platform = test_manifest("android", 35, &[], &[("dev.Aa", 0)]);
        let mut registry = Permissions::new(&platform)?;
        let mut image = test_manifest("dev.image", 35, &[], &[("dev.Aa", 2)]);
        registry.register_image(&image)?;
        let owner = registry.definitions().next().unwrap();
        assert_eq!(owner.package, "android");
        assert_eq!(owner.protection_level, 0);
        assert_eq!(registry.definitions().len(), 1);
        // A <permission-tree> without android:name must be refused, while a
        // valid literal tree name is accepted and recorded with first-owner rules.
        image.declared.permission_trees.push(Vec::new());
        assert!(crate::android::package::permission_decl::definitions(&image).is_err());
        image.declared.permission_trees = vec![vec![
            crate::android::package::axml::Attribute {
                name: "name".into(),
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                resource_id: Some(0x0101_0003),
                value: crate::android::package::axml::Value::Str("dev.tree".into()),
            },
        ]];
        assert_eq!(
            crate::android::package::permission_decl::permission_trees(&image)?.len(),
            1
        );
        let image = test_manifest("dev.image", 35, &[], &[("dev.BB", 0)]);
        registry.register_image(&image)?;
        let mut doc = Document::default();
        assert!(permissions(&mut doc, &registry).is_err());
        assert!(doc.bytes.is_empty());
        Ok(())
    }

    #[test]
    fn installation_header_binds_identity_and_excludes_user_flags() -> io::Result<()> {
        let m = counter();
        let info = app_info::scan_info(&m)?;
        let mut p = PackageState {
            app_id: 10001,
            code_path: app_info::code_path(&m.package, &[1; 16], &[2; 16]),
            se_info: app_info::default_se_info(info.target_sdk_version),
            primary_cpu_abi: None,
            first_install_time: 50,
            last_update_time: 50,
            stopped: true,
            splits: Vec::new(),
        };
        let xml = document(&m, &p, 41)?;
        let fields = &named_records(&xml, b"package", Some(b"packages"))?[m.package.as_bytes()];
        assert_eq!(
            fields[b"publicFlags".as_slice()],
            (6, info.flags.to_be_bytes().as_slice())
        );
        assert!(!fields.contains_key(b"primaryCpuAbi".as_slice()));
        assert_eq!(
            super::super::installation(
                &xml,
                &m.package,
                info.long_version_code,
                info.target_sdk_version as u16
            )?
            .uid,
            10001
        );
        assert!(document(&m, &p, 0).is_err());
        p.app_id = 1000;
        assert!(document(&m, &p, 41).is_err());
        p.app_id = 10001;
        p.code_path.push_str("/..");
        assert!(document(&m, &p, 41).is_err());
        Ok(())
    }
    #[test]
    #[ignore = "requires an archived installation and its APK"]
    fn package_header_matches_snapshot() -> io::Result<()> {
        use std::{fs, path::PathBuf};
        let invalid = io::ErrorKind::InvalidData;
        let dir = PathBuf::from(std::env::var_os("AETHER_LIST_REFERENCE").ok_or(invalid)?);
        let apk = fs::read(std::env::var_os("AETHER_LIST_APK").ok_or(invalid)?)?;
        let m = inspect(&apk).map_err(io::Error::other)?.manifest;
        let info = app_info::scan_info(&m)?;
        let xml = fs::read(dir.join("packages.xml"))?;
        let restrictions = fs::read(dir.join("users/0/package-restrictions.xml"))?;
        let state = super::super::package_state(
            &xml,
            &restrictions,
            &m.package,
            info.long_version_code,
            info.target_sdk_version as u16,
        )?;
        let name = m.package.as_bytes();
        let mut expected = named_records(&xml, b"package", Some(b"packages"))?
            .remove(name)
            .ok_or(invalid)?;
        let bytes = document(&m, &state.package, super::super::time(&expected, b"ft")?)?;
        let mut actual = named_records(&bytes, b"package", Some(b"packages"))?
            .remove(name)
            .ok_or(invalid)?;
        for map in [&mut expected, &mut actual] {
            let (kind, id) = map.remove(b"domainSetId".as_slice()).ok_or(invalid)?;
            assert_eq!((kind, id.len()), (2, 36));
        }
        assert_eq!(actual, expected);
        Ok(())
    }
}
