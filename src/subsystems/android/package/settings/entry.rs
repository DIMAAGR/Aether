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
