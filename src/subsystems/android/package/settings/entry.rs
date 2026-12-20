//! Settings.writePackageLPr for a new, unshared shell installation.
//! The document owner appends signing data before closing the package.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "G6.7 initial packages.xml composition")
)]

use super::{PackageState, validate_code_path};
use crate::android::{
    binary_xml::intern,
    package::{Manifest, app_info, manifest::is_package_name},
    uuid::random_v4,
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
) -> io::Result<()> {
    let name = &manifest.package;
    let code = &state.code_path;
    let info = app_info::scan_info(manifest)?;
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
    if !matches!(state.primary_cpu_abi.as_deref(), None | Some("arm64-v8a")) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let lib = format!("{code}/lib");
    if lib.len() > u16::MAX as usize {
        return Err(invalid.into());
    }
    let domain = random_v4()?;
    // All string values here are ASCII and therefore identical in modified UTF-8.
    doc.emit(0x32, b"package", &[])?;
    doc.emit(0x2f, b"name", name.as_bytes())?;
    doc.emit(0x2f, b"codePath", code.as_bytes())?;
    doc.emit(0x2f, b"nativeLibraryPath", lib.as_bytes())?;
    if let Some(abi) = &state.primary_cpu_abi {
        doc.emit(0x2f, b"primaryCpuAbi", abi.as_bytes())?;
    }
    doc.emit(0x6f, b"publicFlags", &info.flags.to_be_bytes())?;
    doc.emit(0x6f, b"privateFlags", &info.private_flags.to_be_bytes())?;
    doc.emit(0x9f, b"ft", &modified_ms.to_be_bytes())?;
    doc.emit(0x9f, b"ut", &state.last_update_time.to_be_bytes())?;
    doc.emit(0x8f, b"version", &info.long_version_code.to_be_bytes())?;
    doc.emit(
        0x6f,
        b"targetSdkVersion",
        &info.target_sdk_version.to_be_bytes(),
    )?;
    doc.emit(0xdf, b"scannedAsStoppedSystemApp", &[])?;
    doc.emit(0x6f, b"userId", &state.app_id.to_be_bytes())?;
    doc.emit(0xdf, b"isSdkLibrary", &[])?;
    doc.emit(0x6f, b"packageSource", &0i32.to_be_bytes())?;
    doc.emit(0x2f, b"installInitiator", b"com.android.shell")?;
    doc.emit(0xaf, b"loadingProgress", &1f32.to_be_bytes())?;
    doc.emit(0x9f, b"loadingCompletedTime", &0i64.to_be_bytes())?;
    doc.emit(0x2f, b"domainSetId", &domain)?;
    doc.emit(0x6f, b"appMetadataSource", &0i32.to_be_bytes())
}

/// LegacyPermissionSettings writes definitions, never the grants of a UID.
fn permissions(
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
    doc.emit(0x32, b"permission-trees", &[])?;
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
pub(crate) fn compare_permissions(
    xml: &[u8],
    system: &BTreeMap<String, Vec<u8>>,
    apk: &[u8],
    splits: impl FnOnce() -> io::Result<Vec<crate::android::package::system_config::SplitPermission>>,
) -> io::Result<()> {
    use crate::android::{
        admission::AdmittedApp,
        binary_xml::package_sections,
        package::{inspection, manifest},
        permissions::Permissions,
    };
    let bad = io::ErrorKind::InvalidData;
    let platform = inspection::platform_manifest(system.get("android").ok_or(bad)?)
        .map_err(io::Error::other)?;
    let mut registry = Permissions::new(&platform)?;
    println!("platform {}", registry.definitions().len());
    let records = super::named_records(xml, b"package", Some(b"packages"))?;
    let mut order = BTreeMap::new();
    for (name, bytes) in system {
        let fields = records.get(name.as_bytes()).ok_or(bad)?;
        assert!(
            order
                .insert(super::time(fields, b"ut")?, (name, bytes))
                .is_none()
        );
    }
    for (name, bytes) in order.into_values() {
        if name == "android" {
            continue;
        }
        let raw = inspection::manifest_xml(bytes).map_err(io::Error::other)?;
        let m = manifest::parse(&raw).map_err(io::Error::other)?;
        assert_eq!(&m.package, name);
        registry.register_image(&m)?;
    }
    let app =
        AdmittedApp::from_digest(&crate::shared::algorithms::digest::sha256_hex(apk)).ok_or(bad)?;
    let m = crate::android::package::inspect(apk)
        .map_err(io::Error::other)?
        .manifest;
    let record = super::installation(xml, app.package(), app.version(), app.target_sdk())?;
    registry.install(record.uid, &m, None, splits)?;
    let mut doc = Document::default();
    permissions(&mut doc, &registry)?;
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
        start_package(&mut doc, m, p, ft)?;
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
        image.declared.permission_tree = true;
        assert!(crate::android::package::permission_decl::definitions(&image).is_err());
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
