//! Settings.writePackageRestrictionsLPr, Android 15 r1. Initial single-app
//! user only. No mutations of an existing user's preferences or restrictions.
#![cfg_attr(
    not(test),
    expect(dead_code, reason = "G6.7 temporary install composition")
)]
use crate::android::{binary_xml::intern, binder::bundle::java_hash};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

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

    let mut bytes = b"ABX\0\x10".to_vec();
    let mut strings = BTreeMap::new();
    let mut token = |out: &mut Vec<u8>, code, name: &'static [u8]| {
        out.push(code);
        intern(&mut strings, out, name)
    };
    token(&mut bytes, 0x32, b"package-restrictions")?;
    for p in rows.into_values() {
        token(&mut bytes, 0x32, b"pkg")?;
        token(&mut bytes, 0x2f, b"name")?;
        // Package names above are ASCII, identical in modified UTF-8.
        bytes.extend((p.name.len() as u16).to_be_bytes());
        bytes.extend_from_slice(p.name.as_bytes());
        if let Some([ce, de]) = p.data {
            token(&mut bytes, 0x8f, b"ceDataInode")?;
            bytes.extend(ce.to_be_bytes());
            token(&mut bytes, 0x8f, b"deDataInode")?;
            bytes.extend(de.to_be_bytes());
        }
        if p.name == app.name {
            token(&mut bytes, 0xcf, b"stopped")?;
            token(&mut bytes, 0xcf, b"nl")?;
        }
        token(&mut bytes, 0x9f, b"first-install-time")?;
        bytes.extend(p.first_install_ms.to_be_bytes());
        token(&mut bytes, 0x33, b"pkg")?;
    }
    for tag in [
        b"preferred-activities".as_slice(),
        b"persistent-preferred-activities",
        b"crossProfile-intent-filters",
        b"default-apps",
    ] {
        token(&mut bytes, 0x32, tag)?;
        token(&mut bytes, 0x33, tag)?;
    }
    token(&mut bytes, 0x33, b"package-restrictions")?;
    bytes.push(0x11);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::super::{named_records, on_component_use, time, user_state};
    use super::*;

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
            let data = match (
                row.get(b"ceDataInode".as_slice()),
                row.get(b"deDataInode".as_slice()),
            ) {
                (Some((8, ce)), Some((8, de))) => Some([
                    u64::from_be_bytes((*ce).try_into().unwrap()),
                    u64::from_be_bytes((*de).try_into().unwrap()),
                ]),
                (None, None) => None,
                _ => return Err(invalid.into()),
            };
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
