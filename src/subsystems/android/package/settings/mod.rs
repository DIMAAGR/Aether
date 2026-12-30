//! Read package identities from verified PackageManager ABX, without converting
//! modified UTF-8 or treating an unrelated nested package as the platform.
use crate::core::constants::android::identity::SHELL_PACKAGE;
mod domains;
mod entry;
pub(crate) mod initial;
pub(crate) use initial::ImageApk;
mod signing;
pub(crate) use signing::{
    platform_signing_info, signing_info_with_digest, verified_signing_info_from_file,
    verified_signing_info_with_digest,
};
mod version;
#[cfg(test)]
pub(crate) use initial::compare_installation;
#[cfg(test)]
pub(crate) use version::compare_version;

mod identity;
mod listing;
mod restrictions;

use super::{app_info, authority, parcel_info, system_config};
use identity::validate_code_path;
#[cfg(test)]
use identity::{core_shell, from_records};
pub(crate) use identity::{framework_time, recorded};
#[cfg(test)]
pub(crate) use listing::package_list;
use listing::system_se_info;
pub(crate) use restrictions::package_state;
#[cfg(test)]
use restrictions::{data_inodes, shell_installed};
use restrictions::{time, user_state};

use super::super::binary_xml::{Attributes, Records, named_records, records_with_flat_entry};
use super::app_info::{PackageState, default_se_info};
use std::io;

const SHELL: &[u8] = SHELL_PACKAGE.as_bytes();

/// The identity fields written by Settings.writePackageLPr for a regular
/// user-0 app. They do not grant execution, permissions, or data access.
#[derive(Debug, PartialEq)]
struct Installation<'a> {
    uid: u32,
    core_shell: bool,
    has_installer: bool,
    code_path: &'a str,
    updated: i64,
    abi: Option<&'a str>,
}

#[cfg(test)]
fn installation<'a>(
    bytes: &'a [u8],
    package: &str,
    version: i64,
    target_sdk: u16,
) -> io::Result<Installation<'a>> {
    let records = named_records(bytes, b"package", Some(b"packages"))?;
    from_records(bytes, &records, package, version, target_sdk)
}

/// What the records say of the app that is installed, whichever its version.
pub(crate) struct Recorded {
    pub(crate) version: i64,
    pub(crate) target_sdk: u16,
    pub(crate) code_path: String,
}

// Both projections of a fresh document borrow the same immutable ABX.
// No parsed data survives publication or crosses a volume operation.
struct PackageRecords<'a, 'p> {
    records: Records<'a>,
    installed: Installation<'a>,
    package: &'p str,
    version: i64,
    target_sdk: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LaunchState {
    pub(crate) single_app_image: bool,
    pub(crate) data: Option<[u64; 2]>,
    pub(crate) package: PackageState,
    pub(crate) shell_visible: bool,
}

/// PMS.notifyComponentUsed clears the first-launch markers together.
/// A subsequent use needs no write. The volume owner commits both replicas.
pub(crate) fn on_component_use(bytes: &[u8], package: &str) -> io::Result<Option<Vec<u8>>> {
    super::super::binary_xml::without_true_fields(
        bytes,
        b"pkg",
        b"package-restrictions",
        package.as_bytes(),
        &[b"stopped", b"nl"],
        |users| user_state(users, package).map(|(_, stopped)| stopped),
    )
}

#[cfg(test)]
pub(crate) use tests::stopped_installation;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_entire_document() {
        let mut data = b"ABX\0\x10\x32\xff\xff\0\x08packages\x32\xff\xff\0\x07package\x2f\xff\xff\0\x04name\0\x07android\x2f\xff\xff\0\x08codePath".to_vec();
        let path = b"/system/framework/framework-res.apk";
        data.extend([0, path.len() as u8]);
        data.extend(path);
        data.extend(b"\x9f\xff\xff\0\x02ft");
        data.extend(100000u64.to_be_bytes());
        let end = data.len();
        data.extend(b"\x33\0\x01\x33\0\0\x11");
        assert_eq!(framework_time(&data).unwrap(), Some(100000));
        for n in 0..data.len() - 1 {
            assert!(framework_time(&data[..n]).is_err());
        }
        let mut duplicate = data.clone();
        duplicate.splice(end..end, *b"\x1f\0\x02");
        assert!(framework_time(&duplicate).is_err());
        data[end + 2] = 55;
        assert!(framework_time(&data).is_err());
    }
    fn string(data: &mut Vec<u8>, value: &[u8]) {
        data.extend((value.len() as u16).to_be_bytes());
        data.extend(value);
    }
    fn field(data: &mut Vec<u8>, kind: u8, name: &[u8], value: &[u8]) {
        data.extend([kind << 4 | 15, 255, 255]);
        string(data, name);
        if kind == 2 {
            string(data, value);
        } else {
            data.extend(value);
        }
    }
    fn restrictions(extra: &[u8]) -> Vec<u8> {
        let mut bytes =
            b"ABX\0\x10\x32\xff\xff\0\x14package-restrictions\x32\xff\xff\0\x03pkg".to_vec();
        field(&mut bytes, 2, b"name", b"dev.test");
        field(&mut bytes, 9, b"first-install-time", &31i64.to_be_bytes());
        bytes.extend(extra);
        bytes.extend(b"\x33\0\x01\x33\0\0\x11");
        bytes
    }

    pub(crate) fn stopped_installation(
        app: crate::android::admission::AdmittedApp,
        installer: bool,
    ) -> (Vec<u8>, Vec<u8>) {
        let mut data = b"ABX\0\x10\x32\xff\xff\0\x08packages\x32\xff\xff\0\x07package".to_vec();
        let path = super::super::app_info::code_path(app.package(), &[1; 16], &[2; 16]);
        field(&mut data, 2, b"name", app.package().as_bytes());
        field(&mut data, 6, b"userId", &10009u32.to_be_bytes());
        field(&mut data, 9, b"ut", &42i64.to_be_bytes());
        field(&mut data, 8, b"version", &app.version().to_be_bytes());
        field(
            &mut data,
            6,
            b"targetSdkVersion",
            &i32::from(app.target_sdk()).to_be_bytes(),
        );
        field(&mut data, 2, b"codePath", path.as_bytes());
        if installer {
            field(&mut data, 2, b"installer", b"dev.installer");
        }
        data.extend(b"\x33\0\x01\x33\0\0\x11");
        let mut users =
            b"ABX\0\x10\x32\xff\xff\0\x14package-restrictions\x32\xff\xff\0\x03pkg".to_vec();
        field(&mut users, 2, b"name", app.package().as_bytes());
        field(&mut users, 12, b"stopped", &[]);
        field(&mut users, 12, b"nl", &[]);
        field(&mut users, 9, b"first-install-time", &31i64.to_be_bytes());
        users.extend(b"\x33\0\x01\x33\0\0\x11");
        (data, users)
    }

    #[test]
    fn shell_referrer_requires_both_core_identity_and_user_installation() {
        let id = 2000u32.to_be_bytes();
        let mut packages = Records::new();
        let mut shared = Records::new();
        let mut users = Records::new();
        assert!(!core_shell(&packages, &shared));
        assert!(!shell_installed(&users));
        let shell = packages.entry(SHELL).or_default();
        shell.insert(b"codePath", (2, b"/system/priv-app/Shell"));
        shell.insert(b"sharedUserId", (6, &id));
        assert!(!core_shell(&packages, &shared));
        shared
            .entry(b"android.uid.shell")
            .or_default()
            .insert(b"userId", (6, &id));
        assert!(core_shell(&packages, &shared));
        for (key, value) in [
            (b"userId".as_slice(), (6, id.as_slice())),
            (b"sharedUserId", (6, &[0, 0, 0, 1])),
            (b"codePath", (2, b"/data/app/Shell")),
        ] {
            let mut other = packages.clone();
            other.get_mut(SHELL).unwrap().insert(key, value);
            assert!(!core_shell(&other, &shared));
        }
        users.entry(SHELL).or_default().insert(b"name", (2, SHELL));
        assert!(shell_installed(&users));
        for (key, kind) in [
            (b"hidden".as_slice(), 12),
            (b"inst", 13),
            (b"instant-app", 12),
        ] {
            let mut restricted = users.clone();
            restricted.get_mut(SHELL).unwrap().insert(key, (kind, &[]));
            assert!(!shell_installed(&restricted));
        }
    }

    #[test]
    fn user_restrictions_are_not_lost_at_admission() {
        let user_state = |bytes: &[u8], package: &str| {
            let users = records_with_flat_entry(
                bytes,
                b"pkg",
                b"package-restrictions",
                package.as_bytes(),
            )?;
            super::user_state(&users, package)
        };
        let parse = |extra: &[u8]| user_state(&restrictions(extra), "dev.test");
        assert_eq!(parse(&[]).unwrap(), (31, false));
        let mut markers = Vec::new();
        field(&mut markers, 12, b"stopped", &[]);
        field(&mut markers, 12, b"nl", &[]);
        assert_eq!(parse(&markers).unwrap(), (31, true));
        for (kind, key) in [
            (13, b"inst".as_slice()),
            (12, b"hidden"),
            (12, b"suspended"),
            (13, b"stopped"),
            (12, b"nl"),
            (12, b"unknown"),
        ] {
            let mut extra = Vec::new();
            field(&mut extra, kind, key, &[]);
            assert!(parse(&extra).is_err());
        }
        let child = b"\x32\xff\xff\0\x13disabled-components\x33\0\x04";
        assert_eq!(parse(child).unwrap_err().kind(), io::ErrorKind::Unsupported);
        assert!(user_state(&restrictions(&[]), "dev.other").is_err());
    }

    #[test]
    fn first_use_reindexes_shared_names_and_only_unstops_the_target() {
        let mut flags = Vec::new();
        field(&mut flags, 12, b"stopped", &[]);
        for first in [false, true] {
            if first {
                field(&mut flags, 12, b"nl", &[]);
            }
            let mut bytes = restrictions(&flags);
            // Another pkg reuses the first pkg's interned tag and keys.
            let mut other = b"\x32\0\x01\x2f\0\x02".to_vec();
            string(&mut other, b"dev.other");
            other.extend(b"\x9f\0\x03");
            other.extend(45i64.to_be_bytes());
            other.extend(b"\xcf\0\x04");
            if first {
                other.extend(b"\xcf\0\x05");
            }
            other.extend(b"\x33\0\x01");
            bytes.splice(bytes.len() - 4..bytes.len() - 4, other);
            let changed = on_component_use(&bytes, "dev.test").unwrap().unwrap();
            let users = named_records(&changed, b"pkg", Some(b"package-restrictions")).unwrap();
            assert_eq!(user_state(&users, "dev.test").unwrap(), (31, false));
            assert_eq!(user_state(&users, "dev.other").unwrap(), (45, true));
            assert_eq!(
                users[b"dev.other".as_slice()].contains_key(b"nl".as_slice()),
                first
            );
            assert!(on_component_use(&changed, "dev.test").unwrap().is_none());
            assert!(on_component_use(&bytes[..bytes.len() - 3], "dev.test").is_err());
            assert!(on_component_use(&bytes, "dev.missing").is_err());
        }
    }

    #[test]
    fn first_use_preserves_unrelated_interned_values_and_opaque_bytes() {
        let mut flags = Vec::new();
        field(&mut flags, 12, b"stopped", &[]);
        let mut bytes = restrictions(&flags);
        // A nested pkg in another section has its own stopped marker. Its
        // key and value use the string removed from the outer record.
        let mut other = b"\x32\xff\xff\0\x05other\x32\0\x01\xcf\0\x04\x3f\0\x02\0\x04".to_vec();
        field(&mut other, 2, b"opaque", b"\xc0\x80\xed\xa0\x80");
        other.extend(b"\x33\0\x01\x33\0\x05");
        bytes.splice(bytes.len() - 4..bytes.len() - 4, other);
        let changed = on_component_use(&bytes, "dev.test").unwrap().unwrap();
        let all = named_records(&changed, b"pkg", None).unwrap();
        let nested = &all[b"stopped".as_slice()];
        assert_eq!(nested[b"stopped".as_slice()].0, 12);
        assert_eq!(nested[b"opaque".as_slice()].1, b"\xc0\x80\xed\xa0\x80");
        assert!(!user_state(&all, "dev.test").unwrap().1);
        for (kind, key) in [
            (12, b"hidden".as_slice()),
            (13, b"stopped"),
            (12, b"stopped"),
        ] {
            let mut bad = flags.clone();
            field(&mut bad, kind, key, &[]);
            assert!(on_component_use(&restrictions(&bad), "dev.test").is_err());
        }
    }

    #[test]
    fn package_identity_is_bound_to_the_typed_unshared_installation() {
        let path = super::super::app_info::code_path("dev.test", &[1; 16], &[2; 16]);
        let build = |uid: u32, kind, path: &str, extra: &[u8]| {
            let mut data = b"ABX\0\x10\x32\xff\xff\0\x08packages\x32\xff\xff\0\x07package".to_vec();
            field(&mut data, 2, b"name", b"dev.test");
            field(&mut data, kind, b"userId", &uid.to_be_bytes());
            field(&mut data, 9, b"ut", &42i64.to_be_bytes());
            field(&mut data, 8, b"version", &7i64.to_be_bytes());
            field(&mut data, 6, b"targetSdkVersion", &35i32.to_be_bytes());
            field(&mut data, 2, b"codePath", path.as_bytes());
            if extra == b"shared" {
                field(&mut data, 6, b"sharedUserId", &uid.to_be_bytes());
            }
            data.extend(b"\x33\0\x01");
            if extra == b"collision" {
                data.extend(b"\x32\0\x01");
                field(&mut data, 2, b"name", b"dev.other");
                field(&mut data, 6, b"userId", &uid.to_be_bytes());
                data.extend(b"\x33\0\x01");
            }
            data.extend(b"\x33\0\0\x11");
            data
        };
        let valid = build(10023, 6, &path, b"");
        assert_eq!(
            installation(&valid, "dev.test", 7, 35).unwrap(),
            Installation {
                uid: 10023,
                core_shell: false,
                has_installer: false,
                code_path: &path,
                updated: 42,
                abi: None,
            }
        );
        let state = package_state(&valid, &restrictions(&[]), "dev.test", 7, 35).unwrap();
        assert!(!state.shell_visible);
        assert!(!state.single_app_image);
        let state = state.package;
        assert_eq!(state.app_id, 10023);
        assert_eq!(state.first_install_time, 31);
        assert_eq!(state.last_update_time, 42);
        assert_eq!(state.se_info, "default:targetSdkVersion=35");
        assert!(installation(&valid, "dev.test", 8, 35).is_err());
        assert!(installation(&valid, "dev.test", 7, 36).is_err());
        assert!(installation(&valid, "dev.other", 7, 35).is_err());
        for invalid in [
            build(1000, 6, &path, b""),
            build(99001, 6, &path, b""),
            build(10023, 7, &path, b""),
            build(10023, 6, &path, b"shared"),
            build(10023, 6, &path, b"collision"),
            build(10023, 6, &format!("{path}/.."), b""),
            build(10023, 6, &path.replace("dev.test", "dev.other"), b""),
            valid[..valid.len() - 2].to_vec(),
        ] {
            assert!(installation(&invalid, "dev.test", 7, 35).is_err());
        }
    }
}
