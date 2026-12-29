//! Reuse the parser cache only for the pinned system packages on this product.
//! Run after the Core locks the volume, before installd or SystemServer opens it.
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
pub(super) const PINS: &str = include_str!("package_cache.lock");
const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;
const LIMIT: u64 = 1024 * 1024;

pub(super) fn directory(path: &Path) -> io::Result<File> {
    File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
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

impl Setup {
    pub(super) fn new(volume: File, app: AdmittedApp) -> io::Result<Self> {
        let owner = identity(&volume)?;
        let (installed, version) = visual_request::verified_code(&volume, app)?;
        Ok(Self {
            volume,
            owner,
            app,
            installed,
            version,
        })
    }

    pub(super) fn decide(
        &self,
        store: &Path,
        logs: &Path,
        decisions: &visual_request::Decisions,
    ) -> io::Result<[u8; 2]> {
        verify_owner(store, &self.volume, &self.owner)?;
        let current = visual_request::revalidate_setup(
            &self.volume,
            self.app,
            &self.installed,
            &self.version,
        )?;
        let result = decisions.cache_decision(&self.volume, self.owner, logs, None)?;
        verify_owner(store, &self.volume, &self.owner)?;
        let after = self.installed.metadata()?;
        if same_version(&current, &after).is_err() {
            if !same_identity(&current, &after) {
                check_version("setup APK after cache", &current, &after)?;
            }
            visual_request::revalidate_setup(&self.volume, self.app, &self.installed, &current)?;
        }
        Ok(result)
    }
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

fn session(logs: &Path) -> io::Result<File> {
    private_files::open_directory(&directory(logs)?, b"session")
}

impl Pending {
    pub(super) fn new(logs: &Path, deferred: Vec<u8>, original: File) -> io::Result<Self> {
        let system = crate::platforms::runtime::root()
            .join("target/m05-aosp-profile")
            .join(SYSTEM);
        Self::bind(logs, &system, PINS, deferred, original)
    }

    fn bind(
        logs: &Path,
        system: &Path,
        pins: &str,
        deferred: Vec<u8>,
        original: File,
    ) -> io::Result<Self> {
        let snapshot = session(logs)?;
        let manifest = original.metadata()?;
        if !manifest.is_file() || manifest.nlink() != 1 || manifest.len() > LIMIT {
            return Err(INVALID.into());
        }
        let content = read_limited(&original)?;
        // Check both the open file after the read and its directory entry.
        same_version(&manifest, &original.metadata()?)?;
        unchanged(&snapshot, "manifest.txt", &manifest)?;
        let root = directory(system)?;
        let mut packages = Vec::new();
        for row in pins.lines() {
            let fields: Vec<_> = row.split_ascii_whitespace().collect();
            let [path, digest, name, expected] = fields[..] else {
                return Err(INVALID.into());
            };
            let guest = format!("/{path}");
            let (origin, source, version) = apk(&root, path)?;
            let (dest, _) = app_snapshot::relative(&snapshot, &guest, false)?;
            if !private_files::entries(&dest)?.is_empty() {
                return Err(INVALID.into());
            }
            packages.push(Package {
                guest,
                digest: digest.into(),
                cache_name: name.into(),
                cache_digest: expected.into(),
                version,
                source,
                origin: origin.metadata()?,
                single: private_files::entries(&origin)?.len() == 1,
                empty: dest.metadata()?,
                dest,
            });
        }
        Ok(Self {
            system: system.into(),
            snapshot,
            original,
            manifest,
            content,
            deferred,
            packages,
        })
    }

    fn check(&self, logs: &Path) -> io::Result<()> {
        let current = session(logs)?;
        same_version(&self.snapshot.metadata()?, &current.metadata()?)?;
        let named = app_snapshot::source(&current, "/manifest.txt")?;
        check_manifest("package manifest", &self.manifest, &self.content, &named)?;
        // The retained descriptor must still name the same inode.
        check_manifest(
            "bound manifest",
            &self.manifest,
            &self.content,
            &self.original,
        )?;
        let root = directory(&self.system)?;
        for p in &self.packages {
            let (origin, name) = app_snapshot::relative(&root, &p.guest, false)?;
            same_version(&p.origin, &origin.metadata()?)?;
            unchanged(&origin, &name, &p.version)?;
            let (dest, _) = app_snapshot::relative(&current, &p.guest, false)?;
            same_version(&p.dest.metadata()?, &dest.metadata()?)?;
        }
        Ok(())
    }

    pub(super) fn prepare(
        self,
        volume: &File,
        owner: [u8; 16],
        logs: &Path,
        cold: bool,
        recovery_code: Option<&visual_request::InstalledCode>,
    ) -> io::Result<[u8; 2]> {
        self.check(logs)?;
        let cache = if cold {
            None
        } else {
            optional(cache_dir(volume).map(Some))?
        };
        let decision = match &cache {
            Some(cache) => framework_status(volume, owner, cache, recovery_code)?,
            None => FrameworkCache::Regular(0),
        };
        self.publish_decision(logs, cache.as_ref(), decision)
    }

    fn publish_decision(
        self,
        logs: &Path,
        cache: Option<&File>,
        decision: FrameworkCache,
    ) -> io::Result<[u8; 2]> {
        match decision {
            FrameworkCache::Regular(status) => self.publish(logs, cache, || Ok(status)),
            FrameworkCache::ColdRecovery => {
                eprintln!(
                    "package-cache: authenticated restrictions backup, original cold recovery"
                );
                self.publish(logs, None, || Ok(0))
            }
        }
    }

    fn publish(
        self,
        logs: &Path,
        cache: Option<&File>,
        framework: impl FnOnce() -> io::Result<u8>,
    ) -> io::Result<[u8; 2]> {
        let mut count = 0;
        let mut copies = Vec::new();
        for p in &self.packages {
            same_version(&p.empty, &p.dest.metadata()?)?;
            let (_, name) = p.guest.rsplit_once('/').ok_or(INVALID)?;
            private_files::clone_file(&p.source, &p.dest, name.as_bytes())?;
            let copy = app_snapshot::source(&self.snapshot, &p.guest)?;
            let version = copy.metadata()?;
            if version.nlink() != 1 {
                return Err(INVALID.into());
            }
            system_profile::verify(&copy, &p.digest)?;
            if let Some(cache) = cache {
                let modified = p.origin.modified()?.max(p.version.modified()?);
                if p.single && optional(matches(cache, &p.cache_name, &p.cache_digest, modified))? {
                    p.dest.set_times(FileTimes::new().set_modified(modified))?;
                    count += 1;
                }
            }
            copies.push((p, name, version, p.dest.metadata()?));
        }
        let status = framework()?;
        // Validate both sides of the manifest rename. A successful check
        // before publication cannot speak for the names visible afterward.
        let verify_copies = || -> io::Result<()> {
            for (p, name, version, parent) in &copies {
                same_version(parent, &p.dest.metadata()?)?;
                unchanged(&p.dest, name, version)?;
                if private_files::entries(&p.dest)?.len() != 1 {
                    return Err(INVALID.into());
                }
            }
            Ok(())
        };
        self.check(logs)?;
        verify_copies()?;
        // Atomic rename keeps early readers on the complete initial manifest.
        // Publish the bytes bound before the decision, never a later read.
        let named = app_snapshot::source(&self.snapshot, "/manifest.txt")?;
        check_manifest("package manifest", &self.manifest, &self.content, &named)?;
        // This is the last use of the bound bytes. Keep the original FD
        // pinned through publication even as we reuse its saved buffer.
        let mut manifest = self.content;
        manifest.extend_from_slice(&self.deferred);
        let inode = private_files::publish(&self.snapshot, b"manifest.txt", &manifest, true)?;
        let current = session(logs)?;
        same_version(&self.snapshot.metadata()?, &current.metadata()?)?;
        let published = app_snapshot::source(&current, "/manifest.txt")?;
        if published.metadata()?.ino() != inode {
            return Err(INVALID.into());
        }
        verify_copies()?;
        Ok([count, status])
    }
}
fn optional<T: Default>(result: io::Result<T>) -> io::Result<T> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        other => other,
    }
}

const PACKAGES: &[u8] = b"/data/system/packages.xml";
const RESTRICTIONS: &[u8] = b"/data/system/users/0/package-restrictions.xml";
const PACKAGE_REPLICAS: [(&[u8], &[u8], &[u8]); 2] = [
    (
        PACKAGES,
        b"/data/system/packages.xml.reservecopy",
        b"/data/system/packages-backup.xml",
    ),
    (
        RESTRICTIONS,
        b"/data/system/users/0/package-restrictions.xml.reservecopy",
        b"/data/system/users/0/package-restrictions-backup.xml",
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

/// On a new lease only. No path supplied by the CLI contributes a component
/// of /data/app. The two random names are shared with the settings writer.
pub(super) fn stage_code<'a>(
    lease: &volume::Lease,
    path: &Path,
    app: AdmittedApp,
    application: settings::initial::Application<'a>,
) -> io::Result<(settings::initial::Application<'a>, i64)> {
    check_code(app, &application)?;
    stage_application(lease, path, application)
}

fn check_code(app: AdmittedApp, code: &settings::initial::Application<'_>) -> io::Result<()> {
    catalog::admit(app, code.inventory()).map_err(io::Error::other)?;
    if sha256_hex(code.apk()) != app.digest() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

/// The code of the next version, beside the one that the records still name.
pub(super) fn stage_update<'a>(
    lease: &volume::Lease,
    path: &Path,
    app: AdmittedApp,
    application: settings::initial::Application<'a>,
) -> io::Result<(settings::initial::Application<'a>, i64)> {
    check_code(app, &application)?;
    let version = write_code(&lease.data(path)?, &lease.root, &application)?;
    lease.binding.checked(path)?;
    let modified = regime::clock_millis(version.mtime(), version.mtime_nsec())?;
    Ok((application, modified))
}

/// The bytes that `packages.xml` and its reserve copy agree on.
pub(super) fn package_records(volume: &File, owner: [u8; 16]) -> io::Result<Vec<u8>> {
    verified_store(volume, owner)?.read(PACKAGES)
}

/// From here the records name the next version, and nothing else changes.
pub(super) fn commit_update(
    volume: &File,
    owner: [u8; 16],
    app: AdmittedApp,
    old: &settings::Recorded,
    packages: &[u8],
) -> io::Result<()> {
    let mut store = verified_store(volume, owner)?;
    let users = store.read(RESTRICTIONS)?;
    let before = settings::package_state(
        &store.read(PACKAGES)?,
        &users,
        app.package(),
        old.version,
        old.target_sdk,
    )?;
    let after = settings::package_state(
        packages,
        &users,
        app.package(),
        app.version(),
        app.target_sdk(),
    )?;
    if before.package.app_id != after.package.app_id
        || before.package.code_path == after.package.code_path
        || !after.single_app_image
    {
        return Err(INVALID.into());
    }
    let (name, reserve, backup) = PACKAGE_REPLICAS[0];
    store.replace_replicas(name, reserve, backup, 0o660, packages)
}

/// `FLAG_CLEAR_CODE_CACHE_ONLY`: what the old code generated is not of the
/// new one. The directories themselves stay, with their labels.
pub(super) fn clear_code_cache(volume: &File, package: &str) -> io::Result<()> {
    let data = private_files::open_directory(volume, b"data")?;
    let users = private_files::open_directory(&data, b"user_de")?;
    for parent in [
        private_files::open_directory(&data, b"data")?,
        private_files::open_directory(&users, b"0")?,
    ] {
        let home = private_files::open_directory(&parent, package.as_bytes())?;
        let cache = match private_files::open_directory(&home, b"code_cache") {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            other => other?,
        };
        for (name, directory) in private_files::entries(&cache)? {
            if directory {
                let inside = private_files::open_directory(&cache, &name)?;
                private_files::remove_tree(&cache, &name, &inside)?;
            } else {
                private_files::remove(&cache, &name)?;
            }
        }
    }
    Ok(())
}

pub(super) fn stage_application<'a>(
    lease: &volume::Lease,
    path: &Path,
    application: settings::initial::Application<'a>,
) -> io::Result<(settings::initial::Application<'a>, i64)> {
    let data = lease.data(path)?;
    crate::android::installd::prepare_empty(data.try_clone()?)?;
    let written = write_code(&data, &lease.root, &application)?;
    let manifest = application.inventory();
    let (_, version) = visual_request::verified_package(
        &lease.binding.checked(path)?,
        &manifest.manifest.package,
        &manifest.sha256,
    )?;
    same_version(&version, &written)?;
    Ok((
        application,
        regime::clock_millis(version.mtime(), version.mtime_nsec())?,
    ))
}

/// Writes all the APKs of an app in its new code directory.
fn write_code(
    data: &File,
    root: &File,
    application: &settings::initial::Application<'_>,
) -> io::Result<fs::Metadata> {
    use crate::android::inode::Identity;
    let apk = application.apk();
    let native = application.extracted_libraries()?;
    let (bucket, leaf) = application
        .code_path()
        .strip_prefix("/data/app/")
        .and_then(|s| s.split_once('/'))
        .ok_or(INVALID)?;
    let apps = private_files::open_directory(data, b"app")?;
    let identity = |mode| Identity {
        uid: 1000,
        gid: 1000,
        mode,
        label: "u:object_r:apk_data_file:s0".into(),
    };
    if Identity::of(&apps)? != identity(0o771) {
        return Err(INVALID.into());
    }
    let create = |parent: &File, name: &str, mode| -> io::Result<File> {
        private_files::make_directory(parent, name.as_bytes())?;
        let dir = private_files::open_directory(parent, name.as_bytes())?;
        identity(mode).record(&dir)?;
        Ok(dir)
    };
    let bucket = create(&apps, bucket, 0o771)?;
    let package = create(&bucket, leaf, 0o775)?;
    if let Some(copies) = native {
        let lib = create(&package, "lib", 0o755)?;
        let lib = create(&lib, "arm64", 0o755)?;
        for (apk, library) in copies {
            let bytes = crate::android::package::extract_native_library(apk, &library.path)
                .map_err(|error| io::Error::new(INVALID, error.message))?;
            let name = library.path.rsplit('/').next().ok_or(INVALID)?;
            if sha256_hex(&bytes) != library.sha256 {
                return Err(INVALID.into());
            }
            private_files::publish(&lib, name.as_bytes(), &bytes, false)?;
            // copyFileIfChanged leaves each copy as 0755.
            identity(0o755).record(&private_files::open(
                &lib,
                name.as_bytes(),
                true,
                false,
                false,
            )?)?;
        }
    }
    let inode = private_files::publish(&package, b"base.apk", apk, false)?;
    let base = private_files::open(&package, b"base.apk", true, false, false)?;
    let meta = base.metadata()?;
    if meta.ino() != inode || meta.nlink() != 1 || !meta.is_file() {
        return Err(INVALID.into());
    }
    identity(0o644).record(&base)?;
    for part in application.splits() {
        let name = part.split.file();
        private_files::publish(&package, name.as_bytes(), part.bytes, false)?;
        let file = private_files::open(&package, name.as_bytes(), true, false, false)?;
        identity(0o644).record(&file)?;
        visual_request::verify_apk(&file, root, &part.split.digest)?;
    }
    visual_request::verify_apk(&base, root, &application.inventory().sha256)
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

pub(super) fn publish_checked(
    lease: &volume::Lease,
    path: &Path,
    app: PackageIdentity<'_>,
    files: &settings::initial::PackageFiles,
) -> io::Result<[u8; 16]> {
    let root = lease.binding.checked(path)?;
    match private_files::open(&root, b"identity", true, false, false) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
        Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
    }
    package_list::check_build(
        files.list.as_bytes(),
        app.package,
        app.version,
        app.target,
        app.debuggable,
    )?;
    let state = settings::package_state(
        &files.packages,
        &files.restrictions,
        app.package,
        app.version,
        app.target,
    )?;
    verify_stopped_installation(&root, app, &state)?;
    let store = IntegrityEnvironment::create_replicas(
        private_files::open_directory(&root, b"anchor")?,
        private_files::open_directory(&root, b"objects")?,
        &[
            (
                PACKAGES,
                b"/data/system/packages.xml.reservecopy",
                &files.packages,
            ),
            (
                RESTRICTIONS,
                b"/data/system/users/0/package-restrictions.xml.reservecopy",
                &files.restrictions,
            ),
        ],
        0o660,
    )?;
    let owner = store.identity();
    if store.read(PACKAGES)? != files.packages || store.read(RESTRICTIONS)? != files.restrictions {
        return Err(INVALID.into());
    }
    lease.binding.checked(path)?;
    private_files::publish(&root, b"identity", &owner, false)?;
    Ok(owner)
}

/// Reopen a stopped installation through its committed Settings state and
/// original code/data identities. It is not a dispatch grant.
fn verify_stopped_installation(
    root: &File,
    app: PackageIdentity<'_>,
    state: &settings::LaunchState,
) -> io::Result<visual_request::VerifiedPackage> {
    // This single-app product's ordinary UID is the same fixed 10009 as
    // verified by package_list::check before publication and by installd.
    if !state.single_app_image
        || !state.package.stopped
        || state.data.is_none()
        || state.package.first_install_time != state.package.last_update_time
        || state.package.app_id as u32 != app.uid
    {
        return Err(INVALID.into());
    }
    let code = visual_request::VerifiedPackage::acquire(root, app.package, app.digest)?;
    code.check_path(root, &state.package.code_path)?;
    let (ce, de) = code.data_inodes(root, app.package)?;
    if state.data != Some([ce, de]) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(code)
}

pub(super) struct StoppedInstallation {
    pub(super) state: settings::LaunchState,
    pub(super) code: visual_request::VerifiedPackage,
}

pub(super) fn check_pending_state(
    volume: &File,
    owner: [u8; 16],
    app: PackageIdentity<'_>,
) -> io::Result<StoppedInstallation> {
    let state = read_installed_state(volume, owner, app)?;
    let code = verify_stopped_installation(volume, app, &state)?;
    Ok(StoppedInstallation { state, code })
}

pub(super) fn installed_state(
    volume: &File,
    owner: [u8; 16],
    app: AdmittedApp,
) -> io::Result<settings::LaunchState> {
    read_installed_state(volume, owner, app.into())
}

/// Of an app that is not the one of this session, whose APK was verified.
pub(super) fn state_of_another(
    volume: &File,
    owner: [u8; 16],
    package: &str,
    version: i64,
    target: i32,
) -> io::Result<settings::LaunchState> {
    let store = verified_store(volume, owner)?;
    settings::package_state(
        &store.read(PACKAGES)?,
        &store.read(RESTRICTIONS)?,
        package,
        version,
        u16::try_from(target).map_err(|_| io::ErrorKind::InvalidData)?,
    )
}

fn read_installed_state(
    volume: &File,
    owner: [u8; 16],
    app: PackageIdentity<'_>,
) -> io::Result<settings::LaunchState> {
    let store = verified_store(volume, owner)?;
    settings::package_state(
        &store.read(PACKAGES)?,
        &store.read(RESTRICTIONS)?,
        app.package,
        app.version,
        app.target,
    )
}

/// Only the stopped installation needs a second sealed view. The lease
/// is held across dispatch. Do not carry a writable store into the worker.
pub(super) fn component_used(
    lease: &volume::Lease,
    owner: [u8; 16],
    app: AdmittedApp,
    expected: &settings::LaunchState,
) -> io::Result<()> {
    commit_component_use(verified_store(&lease.root, owner)?, app, expected)
}

fn commit_component_use(
    mut store: IntegrityEnvironment,
    app: AdmittedApp,
    expected: &settings::LaunchState,
) -> io::Result<()> {
    let users = store.read(RESTRICTIONS)?;
    let system = store.read(PACKAGES)?;
    let read = |bytes: &[u8]| {
        settings::package_state(
            &system,
            bytes,
            app.package(),
            app.version(),
            app.target_sdk(),
        )
    };
    let before = read(&users)?;
    if !expected.package.stopped || &before != expected {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let updated = settings::on_component_use(&users, app.package())?.ok_or(INVALID)?;
    let after = read(&updated)?;
    let mut active = before;
    active.package.stopped = false;
    if after != active {
        return Err(INVALID.into());
    }
    store.replace_replicas(
        RESTRICTIONS,
        b"/data/system/users/0/package-restrictions.xml.reservecopy",
        b"/data/system/users/0/package-restrictions-backup.xml",
        0o660,
        &updated,
    )
}

enum FrameworkCache {
    Regular(u8),
    ColdRecovery,
}

fn cold_recovery_needed(
    store: &IntegrityEnvironment,
    recover_restrictions: bool,
) -> io::Result<bool> {
    let [
        (packages, package_reserve, package_backup),
        (restrictions, reserve, backup),
    ] = PACKAGE_REPLICAS;
    store.check_replicas(packages, package_reserve, package_backup, 0o660)?;
    match store.check_replicas(restrictions, reserve, backup, 0o660) {
        Ok(()) => Ok(false),
        Err(_)
            if recover_restrictions
                && store.has_only_backup(restrictions, reserve, backup, 0o660) =>
        {
            Ok(true)
        }
        Err(error) => Err(error),
    }
}

fn recovery_launch_state(
    store: &IntegrityEnvironment,
    app: AdmittedApp,
) -> io::Result<settings::LaunchState> {
    settings::package_state(
        &store.read(PACKAGES)?,
        &store.read(PACKAGE_REPLICAS[1].2)?,
        app.package(),
        app.version(),
        app.target_sdk(),
    )
}

fn framework_status(
    volume: &File,
    owner: [u8; 16],
    cache: &File,
    recovery_code: Option<&visual_request::InstalledCode>,
) -> io::Result<FrameworkCache> {
    let profiles = crate::platforms::runtime::root().join("target/m05-aosp-profile");
    let product = directory(&profiles.join(PRODUCT))?;
    let (_, _file, version) = apk(&product, "system/framework/framework-res.apk")?;
    let modified = version.modified()?;
    let cached = optional(matches(
        cache,
        "framework-res.apk-16-1571809725",
        "b57495e1b1b14fa2ed1d2635119bf0a8e04aaca42bc732356e5971c17ea3f47a",
        modified,
    ))?;
    if !cached {
        return Ok(FrameworkCache::Regular(0));
    }
    let store = open_store(volume, owner)?;
    if cold_recovery_needed(&store, recovery_code.is_some())? {
        let code = recovery_code.ok_or(INVALID)?;
        let state = recovery_launch_state(&store, code.app())?;
        code.check_path(volume, &state.package.code_path)?;
        return Ok(FrameworkCache::ColdRecovery);
    }
    let time = settings::framework_time(&store.read(PACKAGES)?)?;
    let millis = modified
        .duration_since(UNIX_EPOCH)
        .map_err(|_| INVALID)?
        .as_millis();
    Ok(FrameworkCache::Regular(
        1 + u8::from(time.map(u128::from) == Some(millis)),
    ))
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
