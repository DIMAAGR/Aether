//! Settings.writePackageRestrictionsLPr, Android 15 r1. Initial single-app
//! user only. No mutations of an existing user's preferences or restrictions.
mod certificates;
mod image;
mod libraries;
mod publication;

use super::{PackageRecords, named_records, system_se_info};
use super::{
    domains::Domains,
    entry::{self, Document, Header},
    signing, version,
};
use crate::android::binder::bundle::java_hash;
use crate::android::{admission::AdmittedApp, package::app_info, uuid};
pub(crate) use certificates::certificate_metadata;
use certificates::check_external_certificate;
#[cfg(test)]
use image::allocate;
pub(crate) use image::image_permissions;
use image::scan;
#[cfg(test)]
use libraries::{guest_abi, select_libraries};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use crate::android::{
    package::{
        Manifest, app_info::APPLICATION_UIDS, inspection, manifest,
        system_config::AbsentOptionalLibraries,
    },
    permissions::Permissions,
};

pub(crate) struct ImageApk {
    manifest: Manifest,
    path: String,
    pub(super) bytes: Vec<u8>,
    modified_ms: i64,
}

struct Scanned<'a> {
    code: &'a str,
    lib: String,
    abi: Option<&'static str>,
    info: crate::android::package::app_info::ImageFields,
    signing: super::signing::Signing<'a>,
}

#[cfg(test)]
fn app_abi(abis: &[&str]) -> io::Result<Option<&'static str>> {
    guest_abi(abis.iter().copied())
}

#[test]
fn select_only_guest_abi() {
    assert_eq!(app_abi(&[]).unwrap(), None);
    assert_eq!(
        app_abi(&["x86", "arm64-v8a", "armeabi-v7a"])
            .unwrap()
            .as_deref(),
        Some("arm64-v8a")
    );
    assert!(app_abi(&["x86_64", "armeabi-v7a"]).is_err());
}

#[cfg(test)]
fn copied_libraries<'a>(
    native: &'a [crate::android::package::NativeLibrary],
    abi: &str,
    extract: bool,
) -> io::Result<Vec<&'a crate::android::package::NativeLibrary>> {
    let mut copies = Vec::new();
    select_libraries(native, abi, extract, |lib| copies.push(lib))?;
    Ok(copies)
}

#[test]
fn copies_only_the_requested_libraries() {
    use crate::android::package::NativeLibrary;
    let lib = |abi: &str, name: &str, stored, data_offset| NativeLibrary {
        abi: abi.into(),
        known_abi: true,
        path: format!("lib/{abi}/{name}"),
        size: 1,
        stored,
        data_offset,
        sha256: String::new(),
    };
    let packed = [
        lib("arm64-v8a", "liba.so", false, 10),
        lib("arm64-v8a", "b.so", false, 20),
        lib("x86_64", "liba.so", false, 30),
    ];
    let copied = copied_libraries(&packed, "arm64-v8a", true).unwrap();
    assert_eq!(copied, [&packed[0]]);
    assert!(copied_libraries(&packed, "arm64-v8a", false).is_err());
    let direct = [
        lib("arm64-v8a", "liba.so", true, 0x4000),
        // Another ABI never decides for the guest.
        lib("x86_64", "liba.so", false, 30),
    ];
    assert!(
        copied_libraries(&direct, "arm64-v8a", false)
            .unwrap()
            .is_empty()
    );
    // Only the one that the pages of the host cannot map in place.
    let mixed = [
        lib("arm64-v8a", "liba.so", true, 0x4000),
        lib("arm64-v8a", "libb.so", true, 0x5000),
    ];
    assert_eq!(copied_libraries(&mixed, "arm64-v8a", false).unwrap(), [&mixed[1]]);
    let odd = [lib("arm64-v8a", "liba.so", true, 0x5010)];
    assert!(copied_libraries(&odd, "arm64-v8a", false).is_err());
    // An explicit request also copies what could be loaded in place.
    assert_eq!(
        copied_libraries(&direct, "arm64-v8a", true).unwrap().len(),
        1
    );
}

struct Scan<'a> {
    ids: Allocation,
    registry: Permissions,
    entries: Vec<Scanned<'a>>,
}

/// Fresh scan only. No removal, reuse, or allocation over a persistent volume.
struct Allocation {
    system: Vec<u32>,
    app: u32,
}

#[derive(Clone, Copy)]
struct Stamp {
    modified_ms: i64,
    updated_ms: i64,
}

// Resolve each stamp after its domain, in emission order. The serializer
// already knows the unique scanned image entry for this name.
trait PackageTimes {
    fn stamp(&mut self, name: &str, image: Option<&ImageApk>) -> io::Result<Stamp>;
}

struct InstallTimes<'a> {
    app: Stamp,
    previous: Option<super::Records<'a>>,
}

impl PackageTimes for InstallTimes<'_> {
    fn stamp(&mut self, name: &str, image: Option<&ImageApk>) -> io::Result<Stamp> {
        let Some(apk) = image else {
            return Ok(self.app);
        };
        let updated_ms = match &self.previous {
            None => self.app.updated_ms,
            Some(old) => {
                let row = old.get(name.as_bytes()).ok_or(io::ErrorKind::InvalidData)?;
                super::time(row, b"ut")?
            }
        };
        Ok(Stamp {
            modified_ms: apk.modified_ms,
            updated_ms,
        })
    }
}

// Reference captures supply both timestamps independently of the image.
#[cfg(test)]
impl<F: FnMut(&str) -> io::Result<Stamp>> PackageTimes for F {
    fn stamp(&mut self, name: &str, _: Option<&ImageApk>) -> io::Result<Stamp> {
        self(name)
    }
}

pub(crate) struct Application<'a> {
    inventory: &'a crate::android::package::Inventory,
    apk: &'a [u8],
    signing: signing::Signing<'a>,
    code: String,
    libraries: Option<AbsentOptionalLibraries>,
    /// The APKs beside the base, whose bytes the caller has verified.
    splits: &'a [SplitCode<'a>],
}

/// What the volume keeps of another APK of the app.
pub(crate) struct SplitCode<'a> {
    pub(crate) split: &'a crate::android::admission::Split,
    pub(crate) bytes: &'a [u8],
    pub(crate) native: &'a [crate::android::package::NativeLibrary],
}

pub(crate) struct PackageFiles {
    pub(crate) packages: Vec<u8>,
    pub(crate) list: String,
    pub(crate) restrictions: Vec<u8>,
}

pub(crate) struct Product<'a> {
    pub(crate) system: &'a [ImageApk],
    pub(crate) profile: crate::android::package::authority::SystemPackages,
    pub(crate) rules: crate::android::package::system_config::Collector,
}

#[cfg(test)]
pub(crate) fn compare_installation(
    xml: &[u8],
    system: &[ImageApk],
    apk: &[u8],
    modules: impl Iterator<Item = &'static str> + Clone,
    mut read: impl FnMut(&str) -> io::Result<Option<String>>,
    splits: impl FnOnce() -> io::Result<Vec<crate::android::package::system_config::SplitPermission>>,
) -> io::Result<()> {
    use crate::{
        android::{admission::AdmittedApp, package::inspect},
        shared::algorithms::digest::sha256_hex,
    };
    let bad = io::ErrorKind::InvalidData;
    let app = AdmittedApp::from_digest(&sha256_hex(apk)).ok_or(bad)?;
    let inventory = inspect(apk).map_err(io::Error::other)?;
    let m = &inventory.manifest;
    assert_eq!(app.package(), m.package);
    let scanned = scan(system, m, splits)?;
    let Scan {
        ids,
        registry,
        entries,
    } = &scanned;
    let records = super::named_records(xml, b"package", Some(b"packages"))?;
    assert_eq!(records.len(), system.len() + 1);
    let mut differences = Vec::new();
    for ((apk, uid), entry) in system.iter().zip(&ids.system).zip(entries) {
        let name = apk.name();
        let row = records.get(name.as_bytes()).ok_or(bad)?;
        assert_eq!(
            row[b"ft".as_slice()],
            (9, apk.modified_ms.to_be_bytes().as_slice()),
            "{name}"
        );
        assert_eq!(
            row[b"codePath".as_slice()],
            (2, entry.code.as_bytes()),
            "{name}"
        );
        assert_eq!(
            row[b"nativeLibraryPath".as_slice()],
            (2, entry.lib.as_bytes()),
            "{name}"
        );
        assert_eq!(
            row.get(b"primaryCpuAbi".as_slice()).copied(),
            entry.abi.map(|a| (2, a.as_bytes())),
            "{name}"
        );
        for (field, value) in [
            ("publicFlags", entry.info.flags),
            ("privateFlags", entry.info.private_flags),
            ("targetSdkVersion", entry.info.target_sdk_version),
        ] {
            let (kind, expected) = row[field.as_bytes()];
            assert_eq!(kind, 6);
            let expected = i32::from_be_bytes(expected.try_into().unwrap());
            if expected != value {
                differences.push((name, field, format!("{:08x}", expected ^ value)));
            }
        }
        assert_eq!(
            row[b"version".as_slice()],
            (8, entry.info.long_version_code.to_be_bytes().as_slice()),
            "{name}"
        );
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
    assert!(differences.is_empty(), "{differences:?}");
    println!("app uid {}", ids.app);
    super::signing::compare_signing(xml, system, app, apk)?;
    super::entry::compare_permissions(xml, registry)?;
    let reference = crate::android::binary_xml::domain_ids(xml)?;
    let stamp = |name: &str| {
        let row = records.get(name.as_bytes()).ok_or(bad)?;
        Ok(Stamp {
            modified_ms: i64::from_be_bytes(row[b"ft".as_slice()].1.try_into().map_err(|_| bad)?),
            updated_ms: super::time(row, b"ut")?,
        })
    };
    let installed = super::installation(xml, app.package(), app.version(), app.target_sdk())?;
    let actual = scanned.document(
        version::start(&mut read)?,
        system,
        &Application {
            splits: &[],
            inventory: &inventory,
            apk,
            signing: signing::admitted(apk, app)?,
            code: installed.code_path.to_owned(),
            libraries: None,
        },
        modules.clone(),
        stamp,
        |n| reference.get(n.as_bytes()).copied().ok_or(bad.into()),
    )?;
    assert_eq!(actual.iter().zip(xml).position(|(a, b)| a != b), None);
    assert_eq!(actual.len(), xml.len());
    println!(
        "complete packages.xml {} bytes, {} domains",
        actual.len(),
        reference.len()
    );
    let fresh = scanned.fresh_document(
        read,
        system,
        &Application {
            splits: &[],
            inventory: &inventory,
            apk,
            signing: signing::admitted(apk, app)?,
            code: app_info::code_path(&m.package, &[1; 16], &[2; 16]),
            libraries: None,
        },
        modules,
        stamp,
    )?;
    let current = super::installation(&fresh, app.package(), app.version(), app.target_sdk())?;
    assert_eq!(current.uid, ids.app);
    assert_eq!(current.abi, installed.abi);
    let domains = crate::android::binary_xml::domain_ids(&fresh)?;
    assert_eq!(domains.len(), reference.len());
    for (name, row) in super::named_records(&fresh, b"package", Some(b"packages"))? {
        assert!(domains[name] != reference[name]);
        assert_eq!(row[b"domainSetId".as_slice()].1, uuid::label(domains[name]));
    }
    Ok(())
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
    fn ordinary_installation_refuses_certificates_of_the_platform_image() -> io::Result<()> {
        let image = [b"platform".as_slice(), b"other-system-app".as_slice()];
        check_external_certificate(b"own-test-certificate", image.into_iter())?;
        for certificate in image {
            assert_eq!(
                check_external_certificate(certificate, image.into_iter())
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::Unsupported,
            );
        }
        Ok(())
    }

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
