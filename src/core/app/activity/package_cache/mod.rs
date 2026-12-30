//! Reuse the parser cache only for the pinned system packages on this product.
//! Run after the Core locks the volume, before installd or SystemServer opens it.

use crate::core::constants::android::storage as storage_paths;
use crate::core::constants::profile as profile_paths;
use crate::core::constants::units::MIB;

mod code;
mod product;
mod records;
mod recovery;

pub(super) use code::{clear_code_cache, stage_application, stage_code, stage_update};
#[cfg(test)]
use records::commit_component_use;
pub(super) use records::{
    check_pending_state, commit_update, component_used, installed_state, package_records,
    publish_checked, state_of_another,
};
use recovery::framework_status;
#[cfg(test)]
use recovery::{cold_recovery_needed, recovery_launch_state};

use super::*;
use crate::android::package::settings;
use crate::linux::verity::IntegrityEnvironment;
use std::{
    fs::FileTimes,
    os::unix::fs::OpenOptionsExt,
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) const SYSTEM: &str = "1ce6380c7efeecfc6ae7c22be1634b994e7c54c814e341646bae3dcfe21dd662";
pub(super) const PRODUCT: &str = "5f2e4511fb96a7293c3745e8af633388fa78a381e6a4b6eeb6f049e9bed6be17";
const VERSION: &[u8] = b"63ba151acd04f3de1b4002feb8c2ef0bbbcbf66f";
pub(super) const PINS: &str = include_str!("../package_cache.lock");
const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;

const LIMIT: u64 = MIB;

pub(super) fn directory(path: &Path) -> io::Result<File> {
    File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
}

/// A partition of the reviewed platform image, by the digest of its product.
pub(super) fn image(name: &str) -> io::Result<File> {
    directory(
        &crate::platforms::runtime::root()
            .join(profile_paths::AOSP_PROFILE)
            .join(name),
    )
}

/// The Store, where each object is named by its own SHA-256. The name proves
/// nothing: every reader still compares the bytes with its pin.
pub(super) fn store() -> io::Result<File> {
    directory(&crate::platforms::runtime::root().join(profile_paths::SHA256_STORE))
}

// Callers supply a pinned or already validated SHA-256 hex digest.
fn blob_parts(digest: &str) -> [&str; 2] {
    [&digest[..2], digest]
}

/// Host lookup for a pinned object. Existence does not verify its contents.
pub(super) fn stored_blob(digest: &str) -> std::path::PathBuf {
    let mut path = crate::platforms::runtime::root().join(profile_paths::SHA256_STORE);
    path.extend(blob_parts(digest));
    path
}

/// Where an object is in the Store, as a path from its root.
pub(super) fn blob(digest: &str) -> String {
    let [shard, name] = blob_parts(digest);
    format!("/{shard}/{name}")
}

// Retain the same directory and code through the handoff to installd.
// The Core holds its exclusive volume lock before requesting this grant.
pub(super) struct Setup {
    volume: File,
    pub(super) owner: [u8; 16],
    app: AdmittedApp,
    installed: File,
    version: fs::Metadata,
}

fn check_version(label: &str, before: &fs::Metadata, observed: &fs::Metadata) -> io::Result<()> {
    same_version(before, observed).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "{label} changed (inode={}, length={}, modified={}, status={})",
                (before.dev(), before.ino()) != (observed.dev(), observed.ino()),
                before.len() != observed.len(),
                before.modified().ok() != observed.modified().ok(),
                (before.ctime(), before.ctime_nsec()) != (observed.ctime(), observed.ctime_nsec())
            ),
        )
    })
}

// Every field of the version except ctime. On this host a metadata-only
// ctime change was observed on session files without any change of mode,
// links, owner, size, mtime or content, and without an attributable writer.
// Callers that accept such a change must verify the full content again.
pub(super) fn same_identity(before: &fs::Metadata, after: &fs::Metadata) -> bool {
    let key = |m: &fs::Metadata| {
        (
            m.dev(),
            m.ino(),
            m.len(),
            m.nlink(),
            m.mode(),
            m.uid(),
            m.gid(),
            m.mtime(),
            m.mtime_nsec(),
        )
    };
    key(before) == key(after)
}

fn read_limited(mut file: &File) -> io::Result<Vec<u8>> {
    use std::io::Seek;
    file.rewind()?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT || !bytes.ends_with(b"\n") {
        return Err(INVALID.into());
    }
    Ok(bytes)
}

// The bound manifest is the only source of published bytes. A later reader
// of the named file must still see exactly these bytes on the same inode.
fn check_manifest(
    label: &str,
    before: &fs::Metadata,
    content: &[u8],
    file: &File,
) -> io::Result<()> {
    let observed = file.metadata()?;
    if same_version(before, &observed).is_ok() {
        return Ok(());
    }
    if !same_identity(before, &observed) {
        return check_version(label, before, &observed);
    }
    let bytes = read_limited(file)?;
    // Diagnose the same observation that failed, even if the file changes
    // again before we report the mismatch.
    let after = file.metadata()?;
    if bytes != content || same_version(&observed, &after).is_err() {
        check_version(label, before, &after)?;
        return Err(io::Error::new(INVALID, format!("{label} content changed")));
    }
    Ok(())
}

fn cache_dir(volume: &File) -> io::Result<File> {
    // The volume stays with its lease. Validate the first child just like
    // every other directory before trusting a cache entry beneath it.
    let checked = |parent: &File, part: &[u8]| -> io::Result<File> {
        let child = private_files::open_directory(parent, part)?;
        let m = child.metadata()?;
        // SAFETY: geteuid takes no arguments and transfers no ownership.
        if m.mode() & 0o7777 != 0o700 || m.uid() != unsafe { libc::geteuid() } {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(child)
    };
    let mut dir = checked(volume, b"data")?;
    for part in [b"system".as_slice(), b"package_cache", VERSION] {
        dir = checked(&dir, part)?;
    }
    Ok(dir)
}

fn matches(cache: &File, name: &str, expected: &str, modified: SystemTime) -> io::Result<bool> {
    let file = private_files::open(cache, name.as_bytes(), true, false, false)?;
    let m = file.metadata()?;
    let size = m.len();
    let seconds = modified
        .duration_since(UNIX_EPOCH)
        .map_err(|_| INVALID)?
        .as_secs();
    if !m.is_file()
        || m.nlink() != 1
        || m.uid() != cache.metadata()?.uid()
        || m.mode() & 0o7777 != 0o600
        || !(1..=LIMIT).contains(&size)
        || m.mtime() <= seconds as i64
    {
        return Ok(false);
    }
    if !sha256_matches(&file, size..=size, expected)? {
        return Ok(false);
    }
    unchanged(cache, name, &m)?;
    Ok(true)
}

fn unchanged(cache: &File, name: &str, before: &fs::Metadata) -> io::Result<()> {
    let after = private_files::open(cache, name.as_bytes(), true, false, false)?.metadata()?;
    same_version(before, &after)
}

pub(super) use private_files::same_version;

// Pin the version that proved this was a regular file. Pending::check
// reopens the name and rejects replacement before publication.
fn apk(root: &File, relative: &str) -> io::Result<(File, File, fs::Metadata)> {
    let (parents, name) = relative.rsplit_once('/').ok_or(INVALID)?;
    let mut parts = parents.split('/');
    // A pinned APK always has a parent below the borrowed profile root.
    let first = parts.next().ok_or(INVALID)?;
    let mut dir = private_files::open_directory(root, first.as_bytes())?;
    for part in parts {
        dir = private_files::open_directory(&dir, part.as_bytes())?;
    }
    let file = private_files::open(&dir, name.as_bytes(), true, false, false)?;
    let version = file.metadata()?;
    if !version.is_file() {
        return Err(INVALID.into());
    }
    Ok((dir, file, version))
}

// No APK bytes are visible before the locked decision. Keep open handles
// across the adapter handoff so an unlinked inode cannot be recycled.
struct Package {
    guest: String,
    digest: String,
    cache_name: String,
    cache_digest: String,
    source: File,
    version: fs::Metadata,
    origin: fs::Metadata,
    single: bool,
    dest: File,
    empty: fs::Metadata,
}

pub(super) struct Pending {
    system: std::path::PathBuf,
    snapshot: File,
    // Retain the original CLOEXEC file through the atomic publication.
    // Never reopen an untrusted replacement to obtain the bytes to publish.
    original: File,
    manifest: fs::Metadata,
    content: Vec<u8>,
    deferred: Vec<u8>,
    packages: Vec<Package>,
}

/// Open the system snapshot relative to the pinned log directory.
pub(super) fn session(logs: &Path) -> io::Result<File> {
    private_files::open_directory(&directory(logs)?, b"session")
}

fn optional<T: Default>(result: io::Result<T>) -> io::Result<T> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        other => other,
    }
}

const PACKAGES: &[u8] = storage_paths::PACKAGE_PRIMARY.as_bytes();
const RESTRICTIONS: &[u8] = storage_paths::RESTRICTIONS_PRIMARY.as_bytes();
const PACKAGE_REPLICAS: [(&[u8], &[u8], &[u8]); 2] = [
    (
        PACKAGES,
        storage_paths::PACKAGE_RESERVE.as_bytes(),
        storage_paths::PACKAGE_BACKUP.as_bytes(),
    ),
    (
        RESTRICTIONS,
        storage_paths::RESTRICTIONS_RESERVE.as_bytes(),
        storage_paths::RESTRICTIONS_BACKUP.as_bytes(),
    ),
];

fn open_store(volume: &File, owner: [u8; 16]) -> io::Result<IntegrityEnvironment> {
    IntegrityEnvironment::open(
        private_files::open_directory(volume, b"anchor")?,
        private_files::open_directory(volume, b"objects")?,
        owner,
    )
}

/// Verified package store, with the same replica constraints for QuickCore
/// admission and reading a completed package transaction.
fn verified_store(volume: &File, owner: [u8; 16]) -> io::Result<IntegrityEnvironment> {
    let store = open_store(volume, owner)?;
    for (name, reserve, backup) in PACKAGE_REPLICAS {
        store.check_replicas(name, reserve, backup, 0o660)?;
    }
    Ok(store)
}

/// Public package identity used only to verify a stopped installation. A
/// different type is still required for all worker/admission operations.
#[derive(Clone, Copy)]
pub(super) struct PackageIdentity<'a> {
    pub(super) package: &'a str,
    pub(super) digest: &'a str,
    pub(super) version: i64,
    pub(super) target: u16,
    pub(super) uid: u32,
    pub(super) debuggable: bool,
}

impl From<AdmittedApp> for PackageIdentity<'_> {
    fn from(app: AdmittedApp) -> Self {
        Self {
            package: app.package(),
            digest: app.digest(),
            version: app.version(),
            target: app.target_sdk(),
            uid: crate::android::binder::FixturePrincipal::VisualProbe(app).uid(),
            debuggable: false,
        }
    }
}

/// The private volume is unpublished until its owner is visible. packages.list
/// is a separate session projection, never a verity record or a launch grant.
#[cfg(test)]
pub(super) fn publish_initial(
    lease: &volume::Lease,
    path: &Path,
    app: AdmittedApp,
    files: &settings::initial::PackageFiles,
) -> io::Result<[u8; 16]> {
    publish_checked(lease, path, app.into(), files)
}

pub(super) struct StoppedInstallation {
    pub(super) state: settings::LaunchState,
    pub(super) code: visual_request::VerifiedPackage,
}

enum FrameworkCache {
    Regular(u8),
    ColdRecovery,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};

    #[test]
    fn cold_recovery_is_only_for_authenticated_restrictions_backup() -> io::Result<()> {
        for fault in [
            "stable",
            "backup-only",
            "reserve-equal",
            "reserve-different",
            "wrong-mode",
            "main-backup",
            "missing",
            "packages-backup",
            "packages-different",
        ] {
            let mut nonce = [0; 16];
            process::entropy(&mut nonce)?;
            let root = std::env::temp_dir()
                .join(format!("cache-recovery-{:x}", u128::from_ne_bytes(nonce)));
            for dir in [&root, &root.join("anchor"), &root.join("objects")] {
                fs::DirBuilder::new().mode(0o700).create(dir)?;
            }
            let volume = directory(&root)?;
            let mut store = IntegrityEnvironment::create(
                directory(&root.join("anchor"))?,
                directory(&root.join("objects"))?,
            )?;
            let owner = store.identity();
            let [
                (packages, package_reserve, package_backup),
                (main, reserve, backup),
            ] = PACKAGE_REPLICAS;
            if fault == "packages-backup" {
                store.replace(package_backup, b"packages", 0o660)?;
            } else {
                store.replace(packages, b"packages", 0o660)?;
                store.replace(
                    package_reserve,
                    if fault == "packages-different" {
                        b"different"
                    } else {
                        b"packages"
                    },
                    0o660,
                )?;
            }
            match fault {
                "stable" => {
                    store.replace(main, b"users", 0o660)?;
                    store.replace(reserve, b"users", 0o660)?;
                }
                "missing" => (),
                _ => {
                    store.replace(
                        backup,
                        b"users",
                        if fault == "wrong-mode" { 0o600 } else { 0o660 },
                    )?;
                    match fault {
                        "reserve-equal" => {
                            store.replace(reserve, b"users", 0o660)?;
                        }
                        "reserve-different" => {
                            store.replace(reserve, b"different", 0o660)?;
                        }
                        "main-backup" => {
                            store.replace(main, b"users", 0o660)?;
                        }
                        _ => (),
                    }
                }
            }
            let before = fs::read(root.join("anchor/head"))?;
            match fault {
                "stable" => {
                    assert!(!cold_recovery_needed(&store, true)?);
                    assert!(!cold_recovery_needed(&store, false)?);
                }
                "backup-only" => {
                    assert!(cold_recovery_needed(&store, true)?);
                    assert!(cold_recovery_needed(&store, false).is_err());
                }
                _ => {
                    assert!(cold_recovery_needed(&store, true).is_err(), "{fault}");
                    assert!(cold_recovery_needed(&store, false).is_err(), "{fault}");
                }
            }
            assert_eq!(fs::read(root.join("anchor/head"))?, before);
            drop(store);
            let reopen = |id| volume::released(|| verified_store(&volume, id));
            assert!(reopen([0; 16]).is_err());
            assert_eq!(reopen(owner).is_ok(), fault == "stable");
            assert_eq!(fs::read(root.join("anchor/head"))?, before);
            fs::remove_dir_all(root)?;
        }
        Ok(())
    }

    #[test]
    fn recovery_backup_must_describe_the_admitted_package() -> io::Result<()> {
        visual_request::with_installed_code(|_, lease, code| {
            let app = code.app();
            let volume = &lease.root;
            for dir in [b"anchor".as_slice(), b"objects"] {
                private_files::make_directory(volume, dir)?;
            }
            let mut store = IntegrityEnvironment::create(
                private_files::open_directory(volume, b"anchor")?,
                private_files::open_directory(volume, b"objects")?,
            )?;
            let (packages, users) = settings::stopped_installation(app, false);
            store.replace(PACKAGES, &packages, 0o660)?;
            store.replace(PACKAGE_REPLICAS[0].1, &packages, 0o660)?;
            store.replace(PACKAGE_REPLICAS[1].2, &users, 0o660)?;
            let expected = settings::package_state(
                &packages,
                &users,
                app.package(),
                app.version(),
                app.target_sdk(),
            )?;
            assert_eq!(recovery_launch_state(&store, app)?, expected);
            store.replace(PACKAGE_REPLICAS[1].2, b"invalid protected content", 0o660)?;
            assert!(cold_recovery_needed(&store, true)?);
            assert!(recovery_launch_state(&store, app).is_err());
            Ok(())
        })
    }

    #[test]
    #[ignore = "read-only preserved own Counter recovery evidence"]
    fn archived_counter_recovery_is_authentic_and_admitted() -> io::Result<()> {
        use std::os::fd::AsFd;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("essentials/references/counter-recovery/volume");
        assert_eq!(root.canonicalize()?, root);
        let volume = directory(&root)?;
        crate::platforms::memory::file::lock_exclusive(volume.as_fd())?;
        let owner = identity(&volume)?;
        let before = fs::read(root.join("anchor/head"))?;
        let code = visual_request::InstalledCode::acquire(
            &volume,
            crate::android::visual_fixture::VisualFixture::Counter.app(),
        )?;
        let store = open_store(&volume, owner)?;
        assert!(cold_recovery_needed(&store, true)?);
        assert!(cold_recovery_needed(&store, false).is_err());
        let state = recovery_launch_state(&store, code.app())?;
        code.check_path(&volume, &state.package.code_path)?;
        drop(store);
        let cache = cache_dir(&volume)?;
        assert!(matches!(
            framework_status(&volume, owner, &cache, Some(&code))?,
            FrameworkCache::ColdRecovery
        ));
        assert!(framework_status(&volume, owner, &cache, None).is_err());
        assert_eq!(fs::read(root.join("anchor/head"))?, before);
        println!(
            "preserved own Counter backup authentic, package and code path bound, cold cache; no write"
        );
        Ok(())
    }

    #[test]
    fn recovery_publication_drops_cache_preservation() -> io::Result<()> {
        for (decision, expected) in [
            (FrameworkCache::Regular(2), [1, 2]),
            (FrameworkCache::ColdRecovery, [0, 0]),
        ] {
            let mut nonce = [0; 16];
            process::entropy(&mut nonce)?;
            let root =
                std::env::temp_dir().join(format!("cache-cold-{:x}", u128::from_ne_bytes(nonce)));
            fs::DirBuilder::new().mode(0o700).create(&root)?;
            let manifest = root.join("session/manifest.txt");
            let source = root.join("system/app/base.apk");
            let dest = root.join("session/system/app/base.apk");
            fs::create_dir_all(source.parent().unwrap())?;
            fs::create_dir_all(dest.parent().unwrap())?;
            fs::write(&manifest, b"original\n")?;
            fs::write(&source, b"original")?;
            let old = UNIX_EPOCH + Duration::from_secs(100);
            File::open(&source)?.set_modified(old)?;
            File::open(source.parent().unwrap())?.set_modified(old)?;
            let cache = root.join("cache");
            fs::DirBuilder::new().mode(0o700).create(&cache)?;
            let cache = directory(&cache)?;
            private_files::publish(&cache, b"entry", b"cached", false)?;
            let pins = format!(
                "system/app/base.apk {} entry {}",
                sha256_hex(b"original"),
                sha256_hex(b"cached")
            );
            let pending = Pending::bind(
                &root,
                &root,
                &pins,
                b"file /system/app/base.apk\n".to_vec(),
                File::open(&manifest)?,
            )?;
            let result = pending.publish_decision(&root, Some(&cache), decision)?;
            assert_eq!(result, expected);
            assert_eq!(fs::read(&dest)?, b"original");
            assert_eq!(
                fs::read(&manifest)?,
                b"original\nfile /system/app/base.apk\n"
            );
            assert_eq!(
                dest.parent().unwrap().metadata()?.modified()? == old,
                expected[0] != 0
            );
            fs::remove_dir_all(root)?;
        }
        Ok(())
    }

    #[test]
    fn only_the_admitted_stopped_package_advances_its_user_replicas() -> io::Result<()> {
        visual_request::with_installed_code(|_, lease, code| {
            let app = code.app();
            let volume = &lease.root;
            for dir in [b"anchor".as_slice(), b"objects"] {
                private_files::make_directory(volume, dir)?;
            }
            let mut store = IntegrityEnvironment::create(
                private_files::open_directory(volume, b"anchor")?,
                private_files::open_directory(volume, b"objects")?,
            )?;
            let owner = store.identity();
            let (packages, users) = settings::stopped_installation(app, false);
            let (with_installer, _) = settings::stopped_installation(app, true);
            for (path, bytes) in [(PACKAGES, &packages), (RESTRICTIONS, &users)] {
                store.replace(path, bytes, 0o660)?;
                store.replace(&[path, b".reservecopy"].concat(), bytes, 0o660)?;
            }
            let state = settings::package_state(
                &packages,
                &users,
                app.package(),
                app.version(),
                app.target_sdk(),
            )?;
            assert_eq!(
                component_used(lease, owner, app, &state)
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::WouldBlock
            );
            drop(store);
            // Only retry the read-only reopen after the previous owner drops.
            // Never replay the transaction or accept contention as a policy denial.
            let reopen = |id| volume::released(|| verified_store(volume, id));
            let commit = |expected: &settings::LaunchState| {
                commit_component_use(reopen(owner)?, app, expected)
            };
            let read_state = || volume::released(|| installed_state(volume, owner, app));
            assert_eq!(read_state()?, state);
            assert!(state.package.stopped);
            let mut changed = state.clone();
            changed.data = Some([42, 43]);
            assert_eq!(
                commit(&changed).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
            changed.data = state.data;
            changed.package.last_update_time += 1;
            assert_eq!(
                commit(&changed).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
            assert_eq!(
                reopen([0; 16]).err().unwrap().kind(),
                io::ErrorKind::InvalidData
            );
            assert_eq!(reopen(owner)?.read(RESTRICTIONS)?, users);
            assert_eq!(
                settings::package_state(
                    &with_installer,
                    &users,
                    app.package(),
                    app.version(),
                    app.target_sdk()
                )
                .err()
                .unwrap()
                .kind(),
                io::ErrorKind::Unsupported
            );
            commit(&state)?;
            let mut expected = state.clone();
            expected.package.stopped = false;
            assert_eq!(read_state()?, expected);
            assert_eq!(reopen(owner)?.read(PACKAGES)?, packages);
            assert_eq!(
                commit(&state).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
            assert_eq!(
                commit(&expected).unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
            Ok(())
        })
    }

    #[test]
    fn locked_publication_requires_original_generation_even_without_cache() -> io::Result<()> {
        for fault in [
            "absent",
            "cold",
            "digest",
            "remove",
            "update",
            "swap",
            "parent",
            "occupied",
            "link",
            "manifest",
            "manifest-swap",
            "manifest-restored-time",
            "manifest-same-length",
            "manifest-metadata-only",
            "manifest-mode",
            "during-swap",
            "during-write",
            "during-remove",
        ] {
            let mut id = [0; 16];
            process::entropy(&mut id)?;
            let root =
                std::env::temp_dir().join(format!("projection-{:x}", u128::from_ne_bytes(id)));
            fs::DirBuilder::new().mode(0o700).create(&root)?;
            let volume = directory(&root)?;
            private_files::publish(&volume, b"identity", &id, false)?;
            let manifest = root.join("session/manifest.txt");
            let source = root.join("system/app/base.apk");
            let dest = root.join("session/system/app/base.apk");
            fs::create_dir_all(source.parent().unwrap())?;
            fs::create_dir_all(dest.parent().unwrap())?;
            fs::write(&manifest, b"original\n")?;
            fs::write(&source, b"original")?;
            let hash = sha256_hex(if fault == "digest" {
                b"modified"
            } else {
                b"original"
            });
            let pins = format!("system/app/base.apk {hash} entry unused");
            let pending = Pending::bind(
                &root,
                &root,
                &pins,
                b"file /system/app/base.apk\n".to_vec(),
                File::open(&manifest)?,
            )?;
            assert_eq!(fs::read(&manifest)?, b"original\n");
            assert!(!dest.try_exists()?);
            match fault {
                "remove" => fs::remove_file(&source)?,
                "update" => {
                    let time = source.metadata()?.modified()?;
                    fs::write(&source, b"modified")?;
                    File::open(&source)?.set_modified(time)?;
                }
                "swap" => {
                    fs::rename(&source, root.join("previous"))?;
                    fs::write(&source, b"original")?;
                }
                "parent" => {
                    let dir = dest.parent().unwrap();
                    fs::rename(dir, root.join("previous"))?;
                    fs::create_dir(dir)?;
                }
                "occupied" => fs::write(&dest, b"private")?,
                "link" => symlink(&source, &dest)?,
                "manifest" => fs::write(&manifest, b"modified")?,
                "manifest-swap" => {
                    fs::rename(&manifest, root.join("retired"))?;
                    fs::write(&manifest, b"original\n")?;
                }
                "manifest-restored-time" => {
                    let time = manifest.metadata()?.modified()?;
                    fs::write(&manifest, b"modified\n")?;
                    File::open(&manifest)?.set_modified(time)?;
                }
                "manifest-same-length" => {
                    let time = manifest.metadata()?.modified()?;
                    fs::write(&manifest, b"origina1\n")?;
                    File::open(&manifest)?.set_modified(time)?;
                }
                // Same mode, owner, size, mtime and bytes: only ctime moves.
                "manifest-metadata-only" => {
                    let before = manifest.metadata()?;
                    fs::set_permissions(&manifest, before.permissions())?;
                    assert!(same_version(&before, &manifest.metadata()?).is_err());
                    assert!(same_identity(&before, &manifest.metadata()?));
                }
                // Always a different mode, whatever the process umask.
                "manifest-mode" => {
                    let mode = manifest.metadata()?.mode() & 0o777;
                    fs::set_permissions(&manifest, fs::Permissions::from_mode(mode ^ 0o040))?;
                }
                "during-swap" | "during-write" | "during-remove" => {
                    pending.check(&root)?;
                    let mut reached = false;
                    let result = pending.publish(&root, None, || {
                        assert_eq!(fs::read(&dest)?, b"original");
                        match fault {
                            "during-swap" => {
                                fs::rename(&dest, root.join("retired"))?;
                                fs::write(&dest, b"original")?;
                            }
                            "during-write" => fs::write(&dest, b"modified")?,
                            _ => fs::remove_file(&dest)?,
                        }
                        reached = true;
                        Ok(0)
                    });
                    assert!(reached && result.is_err());
                    assert_eq!(fs::read(&manifest)?, b"original\n");
                    fs::remove_dir_all(root)?;
                    continue;
                }
                "cold" => {
                    assert_eq!(pending.prepare(&volume, id, &root, true, None)?, [0, 0]);
                    assert_eq!(fs::read(&dest)?, b"original");
                    fs::remove_dir_all(root)?;
                    continue;
                }
                _ => (),
            }
            let decisions = visual_request::Decisions::default();
            decisions.bind_packages(pending)?;
            let decision = decisions.cache_decision(&volume, id, &root, None);
            if fault == "absent" || fault == "manifest-metadata-only" {
                assert_eq!(decision?, [0, 0]);
                assert_eq!(
                    fs::read(&manifest)?,
                    b"original\nfile /system/app/base.apk\n"
                );
                assert_eq!(fs::read(&dest)?, b"original");
            } else {
                assert!(decision.is_err(), "{fault}");
                assert!(decisions.cache.get().is_none());
            }
            assert!(decisions.cache_decision(&volume, id, &root, None).is_err());
            fs::remove_dir_all(root)?;
        }
        Ok(())
    }

    #[test]
    fn refuse_cache_replacement_or_in_place_change() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let root = std::env::temp_dir().join(format!("cache-swap-{:x}", u128::from_ne_bytes(id)));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let dir = directory(&root)?;
        let path = root.join("entry");
        fs::write(&path, b"one")?;
        let old = path.metadata()?;
        fs::write(&path, b"changed")?;
        assert!(unchanged(&dir, "entry", &old).is_err());
        let old = path.metadata()?;
        fs::rename(&path, root.join("retired"))?;
        fs::write(&path, b"changed")?;
        assert!(unchanged(&dir, "entry", &old).is_err());
        fs::remove_dir_all(root)
    }

    #[test]
    fn missing_cache_is_one_decision_per_generation() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let root = std::env::temp_dir().join(format!("cache-gen-{:x}", u128::from_ne_bytes(id)));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let volume = directory(&root)?;
        private_files::publish(&volume, b"identity", &id, false)?;
        fs::create_dir(root.join("session"))?;
        fs::write(root.join("session/manifest.txt"), b"fixture\n")?;
        for _ in 0..2 {
            let decisions = visual_request::Decisions::default();
            decisions.bind_packages(Pending::bind(
                &root,
                &root,
                "",
                Vec::new(),
                File::open(root.join("session/manifest.txt"))?,
            )?)?;
            let mut wrong = id;
            wrong[0] ^= 1;
            assert!(
                decisions
                    .cache_decision(&volume, wrong, &root, None)
                    .is_err()
            );
            assert!(decisions.cache.get().is_none());
            assert_eq!(decisions.cache_decision(&volume, id, &root, None)?, [0, 0]);
            assert_eq!(decisions.cache.get(), Some(&false));
            assert!(decisions.cache_decision(&volume, id, &root, None).is_err());
        }
        fs::remove_dir_all(root)
    }

    #[test]
    fn private_entry_requires_fresh_single_link_and_digest() -> io::Result<()> {
        let mut id = [0; 16];
        process::entropy(&mut id)?;
        let root = std::env::temp_dir().join(format!("cache-{:x}", u128::from_ne_bytes(id)));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let dir = directory(&root)?;
        let path = root.join("entry");
        let mut file = File::options()
            .write(true)
            .mode(0o600)
            .create_new(true)
            .open(&path)?;
        file.write_all(b"cached")?;
        let hash = sha256_hex(b"cached");
        assert!(matches(&dir, "entry", &hash, UNIX_EPOCH)?);
        assert!(!matches(&dir, "entry", "invalid", UNIX_EPOCH)?);
        assert!(!matches(
            &dir,
            "entry",
            &hash,
            file.metadata()?.modified()?
        )?);
        fs::hard_link(&path, root.join("second"))?;
        assert!(!matches(&dir, "entry", &hash, UNIX_EPOCH)?);
        symlink(&path, root.join("alias"))?;
        assert!(matches(&dir, "alias", &hash, UNIX_EPOCH).is_err());
        fs::remove_dir_all(root)
    }
}
