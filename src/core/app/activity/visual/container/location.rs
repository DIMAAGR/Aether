//! Locate and lease the managed directory, then validate the receipt on the descriptor in hand.
use super::*;

/// Reads persisted installer provenance (`schema 1.2`) from an installed `.aet`.
/// Returns manual-install defaults for `1.0`/`1.1` containers or missing entries.
pub(in crate::core::app::activity) fn install_source(
    package: &str,
) -> crate::android::package::authority::InstallSource {
    let loaded = (|| -> io::Result<_> {
        let dir = located(package)?;
        let saved = receipt(&dir, package)?;
        Ok(saved.details.and_then(|d| d.install_source))
    })();
    match loaded {
        Ok(Some(src)) => crate::android::package::authority::InstallSource {
            initiating_package: src.initiating,
            originating_package: src.originating,
            installing_package: src.installing,
            update_owner_package: src.update_owner,
            package_source: src.package_source,
        },
        _ => Default::default(),
    }
}

/// A display hint only. Never use it for admission or to find executable code.
pub(in crate::core::app::activity) fn launcher_name(app: AdmittedApp) -> Option<String> {
    let dir = checked_directory(app).ok()?;
    let (bytes, _) = files::read_object(&dir, b"launcher-name", 255).ok()?;
    let name = String::from_utf8(bytes).ok()?;
    (name.ends_with(".app") && !name.starts_with('.') && !name.contains('/')).then_some(name)
}

pub(in super::super) fn home() -> io::Result<PathBuf> {
    std::env::home_dir()
        .filter(|p| p.is_absolute())
        .ok_or_else(|| ErrorKind::NotFound.into())
}

pub(in super::super) fn root(home: &Path, create: bool) -> io::Result<File> {
    Ok(application_directories(home, create)?.1)
}

/// Keep the checked parent for siblings of Applications without reopening
/// the absolute path after walking the managed hierarchy.
pub(in super::super) fn application_directories(
    home: &Path,
    create: bool,
) -> io::Result<(File, File)> {
    managed_pair(home, b"Applications", create)
}

pub(super) fn managed(home: &Path, leaf: &[u8], create: bool) -> io::Result<File> {
    Ok(managed_pair(home, leaf, create)?.1)
}

fn managed_pair(home: &Path, leaf: &[u8], create: bool) -> io::Result<(File, File)> {
    let mut parent = package_cache::directory(home)?;
    let owner = parent.metadata()?.uid();
    for name in [b"Library".as_slice(), b"Application Support", b"Aether"] {
        parent = managed_entry(&parent, name, create, owner)?;
    }
    let directory = managed_entry(&parent, leaf, create, owner)?;
    Ok((parent, directory))
}

pub(in super::super) fn managed_entry(
    parent: &File,
    name: &[u8],
    create: bool,
    owner: u32,
) -> io::Result<File> {
    if create {
        files::make_directory_if_missing(parent, name)?;
    }
    let directory = files::open_directory(parent, name)?;
    let metadata = directory.metadata()?;
    if metadata.uid() != owner || metadata.mode() & 0o022 != 0 {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(directory)
}

#[cfg(feature = "bundled-runtime")]
pub(in crate::core::app::activity) fn sessions() -> io::Result<PathBuf> {
    let dir = managed(&home()?, b"Sessions", true)?;
    Ok(PathBuf::from(std::ffi::OsString::from_vec(files::path_of(
        &dir,
    )?)))
}

pub(super) fn folder(name: &str) -> String {
    format!("{name}.aet")
}

/// The manifest of the container of `name`, which must name that package.
pub(in super::super) fn receipt(dir: &File, name: &str) -> io::Result<Manifest> {
    versioned_receipt(dir, name).map(|(manifest, _)| manifest)
}

pub(super) fn versioned_receipt(dir: &File, name: &str) -> io::Result<(Manifest, std::fs::Metadata)> {
    let (bytes, version) =
        files::read_versioned_object(dir, MANIFEST_NAME.as_bytes(), MANIFEST_LIMIT)?;
    let manifest = Manifest::parse(&bytes).map_err(invalid)?;
    if manifest.package != name {
        return Err(invalid("pacote diferente do nome da pasta"));
    }
    Ok((manifest, version))
}

/// Manifest::parse confines every APK to package/ or a generation below it.
/// Start from the borrowed installation so the caller can still check its
/// receipt after the read. Only descendants need new file descriptors.
pub(super) fn apk_parent<'a>(dir: &File, manifest: &'a Manifest) -> io::Result<(File, &'a str)> {
    let mut parts = manifest.base.split('/');
    let file = parts.next_back().ok_or(ErrorKind::InvalidData)?;
    let first = parts.next().ok_or(ErrorKind::InvalidData)?;
    let mut place = files::open_directory(dir, first.as_bytes())?;
    for part in parts {
        place = files::open_directory(&place, part.as_bytes())?;
    }
    Ok((place, file))
}

/// The active base APK mapped read-only (`PROT_READ | MAP_PRIVATE`) and its
/// verified SHA-256 hex digest, avoiding a full heap copy.
fn base_mapped_with_digest(
    dir: &File,
    manifest: &Manifest,
) -> io::Result<(crate::platforms::memory::file::ReadOnlyMap, String)> {
    let (place, file) = apk_parent(dir, manifest)?;
    map_apk(&place, file, &manifest.sha256, None)
}

/// Base and splits use the same private-object and version checks. Pin the
/// directory in the caller so every member comes from the same generation.
pub(super) fn map_apk(
    place: &File,
    file: &str,
    expected: &str,
    split: Option<&str>,
) -> io::Result<(ReadOnlyMap, String)> {
    let (map, before) = files::map_versioned_object(place, file.as_bytes(), SOURCE_LIMIT as usize)?;
    let digest = sha256_hex(&map);
    files::same_version(&before, &map.metadata()?)?;
    if digest != expected {
        return Err(match split {
            Some(name) => invalid(format!("o hash do split {name} não confere")),
            None => invalid("o hash do APK não confere"),
        });
    }
    Ok((map, digest))
}

/// The active base APK and its verified SHA-256 hex digest.
fn base_with_digest(dir: &File, manifest: &Manifest) -> io::Result<(Vec<u8>, String)> {
    let (place, file) = apk_parent(dir, manifest)?;
    let (bytes, _) = files::read_object(&place, file.as_bytes(), SOURCE_LIMIT as usize)?;
    let digest = sha256_hex(&bytes);
    if digest != manifest.sha256 {
        return Err(invalid("o hash do APK não confere"));
    }
    Ok((bytes, digest))
}

/// The active base APK, with the digest the manifest promises.
pub(super) fn base(dir: &File, manifest: &Manifest) -> io::Result<Vec<u8>> {
    base_with_digest(dir, manifest).map(|(bytes, _)| bytes)
}

/// Where the user keeps the container of `name`: the managed folder, or
/// wherever Finder moved it. APFS never reuses the number of a directory and
/// gives a copy another one, so the number tells the two apart and also finds
/// the directory. Its manifest and APK are still checked like any other.
pub(in super::super) fn locate(parent: &File, name: &str) -> io::Result<File> {
    match files::open_directory(parent, folder(name).as_bytes()) {
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        other => return other,
    }
    let absent = || io::Error::new(ErrorKind::NotFound, format!("{name} não está instalado"));
    let known = match files::read_note(parent, index(name).as_bytes()) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Err(absent()),
        other => other?,
    };
    let inode: u64 = known
        .strip_prefix("AETI1 ")
        .and_then(|s| s.parse().ok())
        .ok_or(ErrorKind::InvalidData)?;
    let place = parent.metadata()?;
    let dir = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(format!("/.vol/{}/{inode}", place.dev()))
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => absent(),
            _ => e,
        })?;
    let found = dir.metadata()?;
    if (found.dev(), found.ino()) != (place.dev(), inode)
        || found.uid() != place.uid()
        || found.mode() & 0o022 != 0
    {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let path = PathBuf::from(std::ffi::OsString::from_vec(files::path_of(&dir)?));
    let trash =
        |c: std::path::Component| matches!(c.as_os_str().to_str(), Some(".Trash" | ".Trashes"));
    if path.components().any(trash) {
        return Err(absent());
    }
    Ok(dir)
}

pub(super) fn index(name: &str) -> String {
    format!("{name}.place")
}

/// Lets a later session find this container after Finder moves it.
pub(super) fn remember(parent: &File, name: &str, dir: &File) -> io::Result<()> {
    let (index, record) = (index(name), format!("AETI1 {}", dir.metadata()?.ino()));
    match files::read_note(parent, index.as_bytes()) {
        Ok(known) if known == record => return Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        _ => files::remove(parent, index.as_bytes())?,
    }
    match files::create_note(parent, index.as_bytes(), &record) {
        // Two sessions of the same app write the same record.
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
        other => other,
    }
}

/// Whether an app has a container, in the managed folder or moved.
pub fn has_app(name: &str) -> io::Result<bool> {
    if !package_name(name) || name.len() > 230 {
        return Ok(false);
    }
    match root(&home()?, false).and_then(|parent| locate(&parent, name)) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        other => other.map(|_| true),
    }
}

/// The shared lease of a session or preparation. Removing the container
/// needs the exclusive one.
pub(in super::super) fn share(app: AdmittedApp) -> io::Result<Held> {
    let parent = root(&home()?, false)?;
    let name = app.package();
    let held = hold_current(&parent, name)?;
    // Containers from before the index. Opening does not depend on it.
    if let Err(e) = remember(&parent, name, &held.0) {
        eprintln!("A posição de {name} não foi registrada ({e})");
    }
    Ok(held)
}

/// The second lookup is intentional. A removal or replacement can win
/// between locating the directory and acquiring its shared installation lock.
fn hold_current(parent: &File, name: &str) -> io::Result<Held> {
    let held = Held::shared(locate(parent, name)?).map_err(busy)?;
    // It may have been removed between the open and the lock.
    let current = locate(parent, name)?;
    if !files::same_directory(&held.0.metadata()?, &current.metadata()?) {
        return Err(busy(ErrorKind::WouldBlock.into()));
    }
    Ok(held)
}

/// A package named by the administrative API is never a path or a launcher
/// alias. Keep its lock through authorization without repairing the index.
#[cfg(feature = "telemetry")]
pub(in super::super) fn profile_target(name: &str) -> io::Result<(AdmittedApp, Held)> {
    let held = hold_current(&root(&home()?, false)?, name)?;
    Ok((installed_app(&held.0, name)?, held))
}

pub(in super::super) fn busy(error: io::Error) -> io::Error {
    if error.kind() == ErrorKind::WouldBlock {
        return io::Error::new(
            error.kind(),
            "aplicativo aberto ou em preparação. Feche-o e tente de novo",
        );
    }
    error
}

// The registry decides which exact digest can enter the runtime. Never
// take a digest supplied by a container as a launch grant.
pub(in super::super) fn path(app: AdmittedApp) -> io::Result<PathBuf> {
    path_of(app.package())
}

pub(in super::super) fn path_of(package: &str) -> io::Result<PathBuf> {
    let home = home()?;
    let managed = home.join(PLACE).join(folder(package));
    if managed.symlink_metadata().is_ok() {
        return Ok(managed);
    }
    match root(&home, false).and_then(|parent| locate(&parent, package)) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(managed),
        other => Ok(PathBuf::from(std::ffi::OsString::from_vec(files::path_of(
            &other?,
        )?))),
    }
}

// The path selects a managed installation. It never becomes a new root
// for the guest, even when a copied manifest and APK match the registry.
pub(in super::super) fn from_path(request: &Path) -> io::Result<AdmittedApp> {
    // Strip trailing separators so O_NOFOLLOW applies to the last component.
    let normalized: PathBuf = request.components().collect();
    let requested = package_cache::directory(&normalized)?;
    // Finder may have renamed the folder. The manifest only says which
    // installation to compare it with.
    let (bytes, _) = files::read_object(&requested, MANIFEST_NAME.as_bytes(), MANIFEST_LIMIT)
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => invalid("a pasta não tem manifesto"),
            _ => e,
        })?;
    let manifest = Manifest::parse(&bytes).map_err(invalid)?;
    let name = manifest.package.as_str();
    if !package_name(name) || name.len() > 230 {
        return Err(ErrorKind::InvalidInput.into());
    }
    let stranger = |reason: &str| {
        io::Error::new(
            ErrorKind::PermissionDenied,
            format!(
                "{reason}. Para usá-la, importe o APK dela com aether install \"{}\"",
                normalized.join(&manifest.base).display()
            ),
        )
    };
    let managed = root(&home()?, false)
        .and_then(|parent| locate(&parent, name))
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => stranger("esta pasta .aet não foi instalada neste Mac"),
            _ => e,
        })?;
    if !files::same_directory(&requested.metadata()?, &managed.metadata()?) {
        return Err(stranger(&format!(
            "esta pasta .aet é uma cópia de {name}, que já está instalado"
        )));
    }
    installed_app(&managed, name)
}

fn installed_app(managed: &File, name: &str) -> io::Result<AdmittedApp> {
    match AdmittedApp::all().find(|app| app.package() == name) {
        Some(app) => Ok(app),
        None => external_app_with_data(managed, name).map(|(app, _, _)| app),
    }
}

/// Like [`stored_with_digest`], mapping the APK read-only instead of copying
/// it into the Rust heap.
pub(in super::super) fn stored_mapped_with_digest(
    name: &str,
) -> io::Result<(File, crate::platforms::memory::file::ReadOnlyMap, String)> {
    stored_checked(name, base_mapped_with_digest)
}

/// Return one checked snapshot and its verified digest together. Callers
/// inspecting the same bytes need not hash them again. This check alone
/// never authorizes package execution.
pub(in super::super) fn stored_with_digest(name: &str) -> io::Result<(File, Vec<u8>, String)> {
    stored_checked(name, base_with_digest)
}

fn stored_checked<T>(
    name: &str,
    read: impl FnOnce(&File, &Manifest) -> io::Result<(T, String)>,
) -> io::Result<(File, T, String)> {
    let (dir, (apk, digest)) = with_receipt(name, read)?;
    Ok((dir, apk, digest))
}

/// A replacement while reading the APKs invalidates even byte-identical
/// receipts. Reopen the name under the pinned directory, without parsing
/// a second manifest that might describe a different set of splits.
pub(super) fn with_receipt<T>(
    name: &str,
    read: impl FnOnce(&File, &Manifest) -> io::Result<T>,
) -> io::Result<(File, T)> {
    let dir = located(name)?;
    let (manifest, version) = versioned_receipt(&dir, name)?;
    let value = read(&dir, &manifest)?;
    let current = files::open(&dir, MANIFEST_NAME.as_bytes(), true, false, false)?.metadata()?;
    files::same_version(&version, &current)?;
    Ok((dir, value))
}

/// The directory of an installed app.
pub(in super::super) fn located(name: &str) -> io::Result<File> {
    if !package_name(name) || name.len() > 230 {
        return Err(ErrorKind::InvalidInput.into());
    }
    locate(&root(&home()?, false)?, name)
}

/// The APK of an installed app, open and not checked.
pub(in super::super) fn base_file(name: &str) -> io::Result<File> {
    let dir = located(name)?;
    let manifest = receipt(&dir, name)?;
    let (place, file) = apk_parent(&dir, &manifest)?;
    files::open(&place, file.as_bytes(), true, false, false)
}

fn external_app_with_data(
    dir: &File,
    name: &str,
) -> io::Result<(
    AdmittedApp,
    crate::platforms::memory::file::ReadOnlyMap,
    package::Outline,
)> {
    let ((map, digest), others) = crate::platforms::stages::timed_result("select.hash", 0, || {
        let saved = receipt(dir, name)?;
        let (place, file) = apk_parent(dir, &saved)?;
        let base = map_apk(&place, file, &saved.sha256, None)?;
        let parts = others(&place, &saved).collect::<io::Result<Vec<_>>>()?;
        io::Result::Ok((base, parts))
    })?;
    let (app, outline) = external::authenticate_opening(&map, &digest, others)?;
    if app.package() != name {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok((app, map, outline))
}

/// The lookup authenticates nothing, so it cannot tell who admitted the app.
pub(in super::super) fn has_external_by_name(name: &str) -> io::Result<bool> {
    has_app(name)
}

pub(in super::super) fn external_by_name_with_data(
    name: &str,
) -> io::Result<
    Option<(
        AdmittedApp,
        crate::platforms::memory::file::ReadOnlyMap,
        package::Outline,
    )>,
> {
    if !package_name(name) || name.len() > 230 {
        return Ok(None);
    }
    let folder = root(&home()?, false).and_then(|parent| locate(&parent, name));
    match folder {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        other => external_app_with_data(&other?, name).map(Some),
    }
}

pub(in super::super) fn checked_directory(app: AdmittedApp) -> io::Result<File> {
    let parent = root(&home()?, false)?;
    let dir = locate(&parent, app.package())?;
    checked_receipt(&dir, app)?;
    Ok(dir)
}

/// The installation and the profiled opening must agree on the whole set,
/// including split order. The caller decides when a new check is required.
#[cfg(feature = "keystore")]
pub(in super::super) fn checked_receipt(dir: &File, app: AdmittedApp) -> io::Result<Manifest> {
    let saved = receipt(dir, app.package())?;
    validate_admitted(&saved, app)?;
    Ok(saved)
}

pub(super) fn validate_admitted(saved: &Manifest, app: AdmittedApp) -> io::Result<()> {
    let parts = app.splits().iter().map(|s| (&s.name, &s.digest));
    if !matches_set(saved, app.digest(), parts) {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "manifesto .aet não corresponde ao APK admitido",
        ));
    }
    Ok(())
}

/// Opens the active base APK and verifies its SHA-256 via a single 64 KiB
/// streaming buffer without materializing the archive in memory.
pub(in super::super) fn stored_file_and_digest(name: &str) -> io::Result<(File, File, String)> {
    stored_checked(name, |dir, saved| {
        let (parent, filename) = apk_parent(dir, saved)?;
        let (file, digest, _) = stream_base(&parent, filename, saved)?;
        Ok((file, digest))
    })
}

/// Keep the receipt and APK version checks around the entire inspection.
/// Neighbors must not publish a manifest read after the hashed file changed.
pub(in super::super) fn inspect_stored_base<T>(
    name: &str,
    inspect: impl FnOnce(&File, &str) -> io::Result<T>,
) -> io::Result<T> {
    with_receipt(name, |dir, saved| {
        let (parent, filename) = apk_parent(dir, saved)?;
        let (file, digest, before) = stream_base(&parent, filename, saved)?;
        let value = inspect(&file, &digest)?;
        files::same_version(&before, &file.metadata()?)?;
        Ok(value)
    })
    .map(|(_, value)| value)
}

pub(super) fn stream_base(
    parent: &File,
    filename: &str,
    manifest: &Manifest,
) -> io::Result<(File, String, std::fs::Metadata)> {
    // Streaming must enforce the same owner and mode as mapping or
    // copying. Verify the file version again after the full hash.
    let (file, before) = files::open_private_object(parent, filename.as_bytes(), SOURCE_LIMIT)?;
    let digest = crate::shared::algorithms::digest::sha256_stream_hex(&file, SOURCE_LIMIT)?;
    files::same_version(&before, &file.metadata()?)?;
    if digest != manifest.sha256 {
        return Err(invalid("o hash do APK não confere"));
    }
    Ok((file, digest, before))
}
