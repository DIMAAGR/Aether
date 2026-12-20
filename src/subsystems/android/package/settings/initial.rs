//! Settings.writePackageRestrictionsLPr, Android 15 r1. Initial single-app
//! user only. No mutations of an existing user's preferences or restrictions.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "G6.7 temporary install composition")
)]
use super::entry::Document;
use crate::android::binder::bundle::java_hash;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use crate::android::{
    package::{Manifest, app_info::APPLICATION_UIDS, inspection, manifest},
    permissions::Permissions,
};

/// Fresh scan only. No removal, reuse, or allocation over a persistent volume.
struct Allocation {
    system: Vec<u32>,
    app: u32,
}

fn allocate(system: &[Manifest], app: &Manifest) -> io::Result<Allocation> {
    let bad = io::ErrorKind::InvalidData;
    if system.first().is_none_or(|m| m.package != "android")
        || app.shared_user_id.is_some()
        || !manifest::is_package_name(&app.package)
    {
        return Err(bad.into());
    }
    let mut names = BTreeSet::from([app.package.as_str()]);
    let mut ordinary = APPLICATION_UIDS;
    let mut ids = Vec::with_capacity(system.len());
    for m in system {
        if !names.insert(m.package.as_str()) {
            return Err(bad.into());
        }
        let id = match (m.package.as_str(), m.shared_user_id.as_deref()) {
            (
                "android" | "com.android.providers.settings" | "com.android.location.fused",
                Some("android.uid.system"),
            ) => 1000,
            ("com.android.shell", Some("android.uid.shell")) => 2000,
            (
                "android"
                | "com.android.providers.settings"
                | "com.android.location.fused"
                | "com.android.shell",
                _,
            ) => return Err(bad.into()),
            (name, None) if manifest::is_package_name(name) => ordinary.next().ok_or(bad)?,
            _ => return Err(bad.into()),
        };
        ids.push(id);
    }
    Ok(Allocation {
        system: ids,
        app: ordinary.next().ok_or(bad)?,
    })
}

/// The caller authenticates the complete product inventory before scanning.
/// No use of the installed package database to allocate IDs or order owners.
fn scan(
    system: &[(&str, &[u8])],
    app: &Manifest,
    splits: impl FnOnce() -> io::Result<Vec<crate::android::package::system_config::SplitPermission>>,
) -> io::Result<(Allocation, Permissions)> {
    let mut manifests = Vec::with_capacity(system.len());
    for &(name, bytes) in system {
        let parsed = if name == "android" {
            inspection::platform_manifest(bytes).map_err(io::Error::other)?
        } else {
            let xml = inspection::manifest_xml(bytes).map_err(io::Error::other)?;
            manifest::parse(&xml).map_err(io::Error::other)?
        };
        if parsed.package != name {
            return Err(io::ErrorKind::InvalidData.into());
        }
        manifests.push(parsed);
    }
    let ids = allocate(&manifests, app)?;
    let mut registry = Permissions::new(&manifests[0])?;
    for m in &manifests[1..] {
        registry.register_image(m)?;
    }
    registry.install(ids.app, app, None, splits)?;
    Ok((ids, registry))
}

#[cfg(test)]
pub(crate) fn compare_installation(
    xml: &[u8],
    system: &[(&str, &[u8])],
    apk: &[u8],
    splits: impl FnOnce() -> io::Result<Vec<crate::android::package::system_config::SplitPermission>>,
) -> io::Result<()> {
    use crate::{
        android::{admission::AdmittedApp, package::inspect},
        shared::algorithms::digest::sha256_hex,
    };
    let bad = io::ErrorKind::InvalidData;
    let app = AdmittedApp::from_digest(&sha256_hex(apk)).ok_or(bad)?;
    let m = inspect(apk).map_err(io::Error::other)?.manifest;
    assert_eq!(app.package(), m.package);
    let (ids, registry) = scan(system, &m, splits)?;
    let records = super::named_records(xml, b"package", Some(b"packages"))?;
    assert_eq!(records.len(), system.len() + 1);
    for ((name, _), uid) in system.iter().zip(&ids.system) {
        let row = records.get(name.as_bytes()).ok_or(bad)?;
        let key = if APPLICATION_UIDS.contains(uid) {
            b"userId".as_slice()
        } else {
            b"sharedUserId"
        };
        assert_eq!(
            row.get(key),
            Some(&(6, uid.to_be_bytes().as_slice())),
            "{name}"
        );
    }
    assert_eq!(
        ids.app,
        super::installation(xml, app.package(), app.version(), app.target_sdk())?.uid
    );
    println!("app uid {}", ids.app);
    super::signing::compare_signing(xml, system, app, apk)?;
    super::entry::compare_permissions(xml, &registry)
}

pub(crate) struct Installed<'a> {
    pub(crate) name: &'a str,
    pub(crate) first_install_ms: i64,
    // Packages without app data (e.g. APEX) have neither inode.
    pub(crate) data: Option<[u64; 2]>,
}

pub(crate) fn restrictions(system: &[Installed<'_>], app: &Installed<'_>) -> io::Result<Vec<u8>> {
    let invalid = io::ErrorKind::InvalidData;
    if app.data.is_none() || app.name == "android" || !system.iter().any(|p| p.name == "android") {
        return Err(invalid.into());
    }
    let mut rows = BTreeMap::new();
    let mut inodes = BTreeSet::new();
    for p in system.iter().chain([app]) {
        if p.first_install_ms <= 0
            || (p.name != "android" && !super::super::manifest::is_package_name(p.name))
            || p.name.len() > u16::MAX as usize
        {
            return Err(invalid.into());
        }
        if let Some(pair) = p.data {
            for inode in pair {
                if inode == 0 || inode > i64::MAX as u64 || !inodes.insert(inode) {
                    return Err(invalid.into());
                }
            }
        }
        // ArrayMap orders equal hashes by insertion history, not name.
        if rows.insert(java_hash(p.name), p).is_some() {
            return Err(invalid.into());
        }
    }

    let mut doc = Document::default();
    doc.bytes.extend(b"ABX\0\x10");
    doc.emit(0x32, b"package-restrictions", &[])?;
    for p in rows.into_values() {
        doc.emit(0x32, b"pkg", &[])?;
        doc.emit(0x2f, b"name", p.name.as_bytes())?;
        if let Some([ce, de]) = p.data {
            doc.emit(0x8f, b"ceDataInode", &ce.to_be_bytes())?;
            doc.emit(0x8f, b"deDataInode", &de.to_be_bytes())?;
        }
        if p.name == app.name {
            doc.emit(0xcf, b"stopped", &[])?;
            doc.emit(0xcf, b"nl", &[])?;
        }
        doc.emit(
            0x9f,
            b"first-install-time",
            &p.first_install_ms.to_be_bytes(),
        )?;
        doc.emit(0x33, b"pkg", &[])?;
    }
    for tag in [
        b"preferred-activities".as_slice(),
        b"persistent-preferred-activities",
        b"crossProfile-intent-filters",
        b"default-apps",
    ] {
        doc.emit(0x32, tag, &[])?;
        doc.emit(0x33, tag, &[])?;
    }
    doc.emit(0x33, b"package-restrictions", &[])?;
    doc.bytes.push(0x11);
    Ok(doc.bytes)
}

#[cfg(test)]
mod tests {
    use super::super::{named_records, on_component_use, time, user_state};
    use super::*;

    #[test]
    fn only_reviewed_shared_users_skip_ordinary_allocation() -> io::Result<()> {
        let make = |name: &str, shared: Option<&str>| Manifest {
            package: name.into(),
            shared_user_id: shared.map(str::to_owned),
            ..Manifest::default()
        };
        let mut image = [
            make("android", Some("android.uid.system")),
            make("dev.first", None),
            make("com.android.shell", Some("android.uid.shell")),
            make("dev.second", None),
        ];
        let app = make("dev.app", None);
        let ids = allocate(&image, &app)?;
        assert_eq!(ids.system, [1000, 10000, 2000, 10001]);
        assert_eq!(ids.app, 10002);
        assert!(allocate(&image[1..], &app).is_err());
        assert!(allocate(&image, &image[1]).is_err());
        assert!(allocate(&image, &make("dev.app", Some("android.uid.system"))).is_err());
        image[1].shared_user_id = Some("android.uid.shell".into());
        assert!(allocate(&image, &app).is_err());
        Ok(())
    }

    #[test]
    fn new_user_has_one_stopped_app_and_no_shared_directory() -> io::Result<()> {
        let platform = Installed {
            name: "android",
            first_install_ms: 1,
            data: Some([1, 2]),
        };
        let module = Installed {
            name: "dev.module",
            first_install_ms: 2,
            data: None,
        };
        let system = [platform, module];
        let app = Installed {
            name: "dev.Aa",
            first_install_ms: 3,
            data: Some([3, 4]),
        };
        let bytes = restrictions(&system, &app)?;
        let read = |b| named_records(b, b"pkg", Some(b"package-restrictions"));
        let users = read(&bytes)?;
        assert_eq!(users.len(), 3);
        assert_eq!(user_state(&users, app.name)?, (3, true));
        assert_eq!(user_state(&users, "dev.module")?, (2, false));
        let active = on_component_use(&bytes, app.name)?.unwrap();
        assert_eq!(user_state(&read(&active)?, app.name)?, (3, false));
        assert!(on_component_use(&active, app.name)?.is_none());
        for data in [
            None,
            Some([0, 5]),
            Some([5, 5]),
            Some([1, 5]),
            Some([5, u64::MAX]),
        ] {
            assert!(restrictions(&system, &Installed { data, ..app }).is_err());
        }
        for name in ["android", "dev.module", "bad/path", "dev."] {
            assert!(restrictions(&system, &Installed { name, ..app }).is_err());
        }
        assert!(
            restrictions(
                &system,
                &Installed {
                    first_install_ms: 0,
                    ..app
                }
            )
            .is_err()
        );
        let [platform, module] = system;
        let collision = Installed {
            name: "dev.BB",
            ..module
        };
        assert_eq!(java_hash(collision.name), java_hash(app.name));
        assert!(restrictions(&[platform, collision], &app).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires retained user-0 package restrictions and package name"]
    fn initial_records_match_after_first_component_use() -> io::Result<()> {
        let invalid = io::ErrorKind::InvalidData;
        let dir =
            std::path::PathBuf::from(std::env::var_os("AETHER_LIST_REFERENCE").ok_or(invalid)?);
        let package = std::env::var("AETHER_RESTRICTIONS_APP").map_err(|_| invalid)?;
        let bytes = std::fs::read(dir.join("users/0/package-restrictions.xml"))?;
        let records = named_records(&bytes, b"pkg", Some(b"package-restrictions"))?;
        let mut system = Vec::new();
        let mut app = None;
        for (name, row) in records {
            let data = super::super::data_inodes(&row)?;
            let p = Installed {
                name: std::str::from_utf8(name).map_err(|_| invalid)?,
                first_install_ms: time(&row, b"first-install-time")?,
                data,
            };
            if p.name == package {
                app = Some(p)
            } else {
                system.push(p)
            }
        }
        let initial = restrictions(&system, &app.ok_or(invalid)?)?;
        let actual = on_component_use(&initial, &package)?.ok_or(invalid)?;
        assert_eq!(actual, bytes);
        Ok(())
    }
}
