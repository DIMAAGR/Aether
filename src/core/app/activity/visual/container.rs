//! The persistent desktop installation is independent of the Android
//! execution volume. A directory, even one with a valid receipt, is never
//! sufficient authority to enter a worker.
use super::*;
use crate::android::{
    admission::{package_name, set_digest},
    package::{
        self,
        signature::{Lineage, Signers},
    },
};
use crate::core::app::admission_check;
use crate::platforms::{app_launcher, private_files as files};
use crate::subsystems::environment::{
    Details, FIRST_BASE, MANIFEST_LIMIT, MANIFEST_NAME, Manifest, ManifestInstallSource,
};
use super::splits::SplitApk;
use crate::platforms::memory::file::ReadOnlyMap;
use files::Held;
use std::fs::Metadata;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStringExt;

mod transaction;

const PLACE: &str = "Library/Application Support/Aether/Applications";
/// Work in progress inside the managed folder, never listed as an app.
const INSTALLING: &str = ".install-";
pub(super) const REMOVING: &str = ".remove-";

pub(super) fn home() -> io::Result<PathBuf> {
    std::env::home_dir()
        .filter(|p| p.is_absolute())
        .ok_or_else(|| ErrorKind::NotFound.into())
}

pub(super) fn root(home: &Path, create: bool) -> io::Result<File> {
    managed(home, b"Applications", create)
}

/// ADR 097: the directories r1 makes for a new user, and the ones it makes
/// for the package when its process starts.
fn storage_of(home: &Path, package: &str) -> io::Result<PathBuf> {
    let root = managed(home, b"Storage", true)?;
    let make = |parent: &File, name: &str| -> io::Result<File> {
        match files::make_directory(parent, name.as_bytes()) {
            Err(e) if e.kind() != ErrorKind::AlreadyExists => Err(e),
            _ => files::open_directory(parent, name.as_bytes()),
        }
    };
    let new = files::open_directory(&root, b"0").is_err();
    let user = make(&root, "0")?;
    if new {
        for name in STANDARD_DIRECTORIES {
            make(&user, name)?;
        }
    }
    let android = make(&user, "Android")?;
    make(&android, "media")?;
    for name in ["data", "obb"] {
        make(&make(&android, name)?, package)?;
    }
    Ok(home.join("Library/Application Support/Aether/Storage"))
}

pub(super) fn storage_root() -> io::Result<File> {
    managed(&home()?, b"Storage", false)
}

pub(crate) fn shared_storage(package: &str) -> io::Result<PathBuf> {
    storage_of(&home()?, package)
}

/// What r1 deletes with the package: its own directories, never the files
/// that it left in the rest of the storage.
pub(super) fn forget_storage(home: &Path, package: &str) -> io::Result<()> {
    let absent = |e: &io::Error| e.kind() == ErrorKind::NotFound;
    let android = managed(home, b"Storage", false)
        .and_then(|root| files::open_directory(&root, b"0"))
        .and_then(|user| files::open_directory(&user, b"Android"));
    let android = match android {
        Err(e) if absent(&e) => return Ok(()),
        other => other?,
    };
    for name in ["data", "obb", "media"] {
        let gone = files::open_directory(&android, name.as_bytes()).and_then(|parent| {
            let own = files::open_directory(&parent, package.as_bytes())?;
            files::remove_tree(&parent, package.as_bytes(), &own)
        });
        match gone {
            Err(e) if absent(&e) => (),
            other => other?,
        }
    }
    Ok(())
}

/// `Environment.STANDARD_DIRECTORIES`, which MediaProvider makes once. One
/// that the user deletes stays deleted.
const STANDARD_DIRECTORIES: [&str; 12] = [
    "Alarms",
    "Audiobooks",
    "DCIM",
    "Documents",
    "Download",
    "Movies",
    "Music",
    "Notifications",
    "Pictures",
    "Podcasts",
    "Recordings",
    "Ringtones",
];

fn managed(home: &Path, leaf: &[u8], create: bool) -> io::Result<File> {
    let mut parent = package_cache::directory(home)?;
    let owner = parent.metadata()?.uid();
    for name in [
        b"Library".as_slice(),
        b"Application Support",
        b"Aether",
        leaf,
    ] {
        if create {
            match files::make_directory(&parent, name) {
                Ok(()) => (),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e),
            }
        }
        parent = files::open_directory(&parent, name)?;
        let m = parent.metadata()?;
        if m.uid() != owner || m.mode() & 0o022 != 0 {
            return Err(ErrorKind::PermissionDenied.into());
        }
    }
    Ok(parent)
}

#[cfg(feature = "bundled-runtime")]
pub(in crate::core::app::activity) fn sessions() -> io::Result<PathBuf> {
    let dir = managed(&home()?, b"Sessions", true)?;
    Ok(PathBuf::from(std::ffi::OsString::from_vec(files::path_of(
        &dir,
    )?)))
}

fn folder(name: &str) -> String {
    format!("{name}.aet")
}

fn invalid(reason: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        ErrorKind::InvalidData,
        format!("manifesto .aet inválido ou APK alterado: {reason}"),
    )
}

/// The manifest of the container of `name`, which must name that package.
pub(super) fn receipt(dir: &File, name: &str) -> io::Result<Manifest> {
    versioned_receipt(dir, name).map(|(manifest, _)| manifest)
}

fn versioned_receipt(dir: &File, name: &str) -> io::Result<(Manifest, std::fs::Metadata)> {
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
fn apk_parent<'a>(dir: &File, manifest: &'a Manifest) -> io::Result<(File, &'a str)> {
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
fn map_apk(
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
fn base(dir: &File, manifest: &Manifest) -> io::Result<Vec<u8>> {
    base_with_digest(dir, manifest).map(|(bytes, _)| bytes)
}

/// Where the user keeps the container of `name`: the managed folder, or
/// wherever Finder moved it. APFS never reuses the number of a directory and
/// gives a copy another one, so the number tells the two apart and also finds
/// the directory. Its manifest and APK are still checked like any other.
pub(super) fn locate(parent: &File, name: &str) -> io::Result<File> {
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

fn index(name: &str) -> String {
    format!("{name}.place")
}

/// Lets a later session find this container after Finder moves it.
fn remember(parent: &File, name: &str, dir: &File) -> io::Result<()> {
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

/// The points where an installation can be interrupted, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Reserved,
    Apk,
    Manifest,
    Checked,
    Published,
}

pub(super) fn random() -> io::Result<u128> {
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    Ok(u128::from_ne_bytes(nonce))
}

/// Finishes what a dead installation or removal left behind. Its result
/// never decides the operation that asked for it.
pub(super) fn recover(parent: &File) {
    if let Err(e) = transaction::recover(parent) {
        eprintln!("Restos de uma operação interrompida não foram apagados ({e})");
    }
}

#[derive(Clone, Debug, Default)]
pub struct InstallOptions {
    pub confirmed: Option<String>,
    pub allow_update: bool,
    pub install_source: Option<ManifestInstallSource>,
}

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

#[cfg(test)]
fn publish(
    parent: &File,
    inventory: &package::Inventory,
    bytes: &[u8],
    identity: (Vec<String>, Lineage),
    step: impl FnMut(Step) -> io::Result<()>,
) -> io::Result<()> {
    let apks = Apks { inventory, bytes, splits: &[] };
    publish_with_options(parent, apks, identity, false, None, step)
}

/// Who signed what is installed, as its record keeps it.
fn installed_signers(details: &Details) -> Signers<'_> {
    Signers {
        current: &details.signers,
        lineage: &details.lineage,
    }
}

/// What an installation stores.
#[derive(Clone, Copy)]
struct Apks<'a> {
    inventory: &'a package::Inventory,
    bytes: &'a [u8],
    splits: &'a [SplitApk<Vec<u8>>],
}

/// Both installation and launch compare the exact sequence. Only publication
/// needs an owned copy of the names and digests in the receipt.
fn matches_set<'a>(
    saved: &'a Manifest,
    digest: &str,
    parts: impl ExactSizeIterator<Item = (&'a String, &'a String)>,
) -> bool {
    let expected = saved.splits();
    saved.sha256 == digest
        && expected.len() == parts.len()
        && expected.iter().map(|(name, hash)| (name, hash)).eq(parts)
}

impl Apks<'_> {
    /// Whether these are the APKs that the record lists.
    fn are(&self, saved: &Manifest) -> bool {
        let parts = self.splits.iter().map(|p| (&p.split.name, &p.split.digest));
        matches_set(saved, &self.inventory.sha256, parts)
    }

    fn listed(&self) -> Vec<(String, String)> {
        (self.splits.iter())
            .map(|part| (part.split.name.clone(), part.split.digest.clone()))
            .collect()
    }

    fn abis(&self) -> Vec<String> {
        // Inventory already returns sorted, distinct names. A configuration
        // ABI can recur in many splits, so borrow it until the union is known.
        let mut abis = self.inventory.abis();
        if !self.splits.is_empty() {
            for part in self.splits {
                abis.extend(part.abis.iter().map(String::as_str));
            }
            abis.sort_unstable();
            abis.dedup();
        }
        abis.into_iter().map(str::to_owned).collect()
    }

    fn publish(&self, folder: &File, replace: bool) -> io::Result<()> {
        files::publish(folder, b"base.apk", self.bytes, replace)?;
        for part in self.splits {
            files::publish(folder, part.split.file().as_bytes(), &part.bytes, replace)?;
        }
        Ok(())
    }
}

/// Installation checks the base first. Drop its descriptor before checking
/// splits so the number of live files stays bounded even for large sets.
fn check_stored(dir: &File, manifest: &Manifest) -> io::Result<()> {
    let (place, file) = apk_parent(dir, manifest)?;
    drop(stream_base(&place, file, manifest)?);
    verify_splits(&place, manifest)
}

/// Opening retains the verified maps in receipt order. Verification alone
/// consumes them individually and stops on the first error.
fn others<'a>(
    place: &'a File,
    manifest: &'a Manifest,
) -> impl Iterator<Item = io::Result<(ReadOnlyMap, String)>> + 'a {
    manifest.splits().iter().map(move |(name, sha256)| {
        let file = crate::android::admission::split_file(name);
        map_apk(place, &file, sha256, Some(name))
    })
}

fn verify_splits(place: &File, manifest: &Manifest) -> io::Result<()> {
    others(place, manifest).try_for_each(|result| result.map(drop))
}

/// The splits of an admitted app, in the order of `AdmittedApp::splits`.
pub(super) fn admitted_splits(app: AdmittedApp) -> io::Result<Vec<ReadOnlyMap>> {
    read_admitted(app, |dir, saved| {
        if saved.splits().is_empty() {
            return Ok(Vec::new());
        }
        let (place, _) = apk_parent(dir, saved)?;
        others(&place, saved)
            .map(|result| result.map(|(map, _)| map))
            .collect()
    })
}

/// Makes the next preparation build `runtime` again, around the data. Where
/// the data is inside it, from before AET-076, there is nothing to build from.
fn forget_runtime(container: &File) -> io::Result<()> {
    use crate::core::contracts::profile_storage::{REPORT, REQUEST_NAME};
    let absent = |e: &io::Error| e.kind() == ErrorKind::NotFound;
    let runtime = match files::open_directory(container, b"runtime") {
        Err(e) if absent(&e) => return Ok(()),
        other => other?,
    };
    // The exclusive installation lock excludes consumers before manifest
    // publication. Even legacy layouts can hold an old diagnostic. Keep the
    // stable lock inode and leave their only launcher record intact.
    let split = match files::open_directory(container, b"data")
        .and_then(|data| files::open_directory(&data, b"volume"))
    {
        Err(e) if absent(&e) => false,
        Ok(_) => true,
        Err(error) => return Err(error),
    };
    let mut changed = false;
    let launcher = split.then_some(b"launcher-v1".as_slice());
    for name in [REQUEST_NAME.to_bytes(), REPORT].into_iter().chain(launcher) {
        match files::remove(&runtime, name) {
            Err(e) if absent(&e) => continue,
            other => other?,
        }
        changed = true;
    }
    if changed {
        runtime.sync_all()?;
    }
    Ok(())
}

/// Only the store path carries this precondition. Explicit installs may
/// name an installer too, but may also create a new installation.
struct SilentTarget {
    dir: File,
    saved: Manifest,
    version: Metadata,
}

fn validate_publication(parent: &File, apks: Apks<'_>) -> io::Result<()> {
    let name = apks.inventory.manifest.package.as_str();
    if !package_name(name) || name.len() > 230 || apks.inventory.sha256 != sha256_hex(apks.bytes) {
        return Err(ErrorKind::InvalidInput.into());
    }
    recover(parent);
    Ok(())
}

/// A missing or changed installation needs user action (false). Neither
/// case may enter the ordinary first-install branch, even for identical APKs.
fn publish_silent(
    parent: &File,
    target: SilentTarget,
    apks: Apks<'_>,
    identity: (Vec<String>, Lineage),
    new_source: Option<ManifestInstallSource>,
) -> io::Result<bool> {
    validate_publication(parent, apks)?;
    let name = apks.inventory.manifest.package.as_str();
    // Choose the lock once. A shared holder can only acknowledge an unchanged
    // set, and only after the live installation still matches the decision.
    let same = apks.are(&target.saved);
    let dir = if same {
        Held::shared(target.dir)
    } else {
        Held::exclusive(target.dir)
    }
    .map_err(busy)?;
    let current = match locate(parent, name) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        other => other?,
    };
    if !files::same_directory(&dir.0.metadata()?, &current.metadata()?) {
        return Ok(false);
    }
    let _volume = (!same)
        .then(|| environment::hold_app(&dir.0).map_err(busy))
        .transpose()?;
    // The version catches replacement even with identical fields. Comparing
    // the receipt binds owner, instance, generation and the complete APK set.
    let (saved, version) = versioned_receipt(&dir.0, name)?;
    if files::same_version(&target.version, &version).is_err() || saved != target.saved {
        return Ok(false);
    }
    if same {
        check_stored(&dir.0, &saved)?;
        remember(parent, name, &dir.0)?;
    } else {
        write_update(parent, &dir, apks, saved, identity, new_source)?;
    }
    Ok(true)
}

fn update_in_place(
    parent: &File,
    existing: File,
    apks: Apks<'_>,
    (signers, lineage): (Vec<String>, Lineage),
    new_source: Option<ManifestInstallSource>,
) -> io::Result<()> {
    let name = apks.inventory.manifest.package.as_str();
    let dir = Held::exclusive(existing).map_err(busy)?;
    let _volume = environment::hold_app(&dir.0).map_err(busy)?;
    let saved = receipt(&dir.0, name)?;
    if apks.are(&saved) {
        check_stored(&dir.0, &saved)?;
        return remember(parent, name, &dir.0);
    }
    write_update(parent, &dir, apks, saved, (signers, lineage), new_source)
}

/// Both updating callers retain exclusive container and volume guards
/// through publication and sync. Recheck compatibility on the locked receipt.
fn write_update(
    parent: &File,
    dir: &Held,
    apks: Apks<'_>,
    saved: Manifest,
    (signers, lineage): (Vec<String>, Lineage),
    new_source: Option<ManifestInstallSource>,
) -> io::Result<()> {
    let inventory = apks.inventory;
    let (name, digest) = (inventory.manifest.package.as_str(), &inventory.sha256);
    let old = saved.details.ok_or_else(|| {
        io::Error::new(
            ErrorKind::InvalidData,
            format!("{name}: container schema 1.0 sem signatários registrados não pode ser atualizado in-place"),
        )
    })?;
    let new = Signers {
        current: &signers,
        lineage: &lineage,
    };
    if !new.may_update(installed_signers(&old)) {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            format!("{name}: assinatura incompatível com a versão instalada; atualização recusada"),
        ));
    }
    let new_version = inventory.manifest.version_code.unwrap_or_default();
    if new_version < old.version_code {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            format!(
                "{name}: downgrade recusado (instalado {}, recebido {new_version})",
                old.version_code
            ),
        ));
    }
    let next_gen = old
        .generation
        .checked_add(1)
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "limite de gerações atingido"))?;
    let gen_dir_name = next_gen.to_string();
    let new_base = format!("package/{gen_dir_name}/base.apk");
    let pkg_dir = files::open_directory(&dir.0, b"package")?;
    match files::make_directory(&pkg_dir, gen_dir_name.as_bytes()) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    let gen_dir = files::open_directory(&pkg_dir, gen_dir_name.as_bytes())?;
    apks.publish(&gen_dir, true)?;
    let merged_source = match (new_source, old.install_source) {
        (Some(mut incoming), Some(previous)) => {
            if incoming.update_owner.is_none()
                && incoming.installing.is_some()
                && incoming.installing == previous.update_owner
            {
                incoming.update_owner = previous.update_owner;
            }
            Some(incoming)
        }
        (Some(incoming), None) => Some(incoming),
        (None, previous) => previous,
    };
    let (_, record) = Manifest::installed(
        name,
        &new_base,
        digest,
        Details {
            instance: old.instance,
            generation: next_gen,
            version_code: new_version,
            version_name: inventory.manifest.version_name.clone(),
            signers,
            lineage,
            abis: apks.abis(),
            installed_at: old.installed_at,
            install_source: merged_source,
            splits: apks.listed(),
        },
    )
    .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))?;
    forget_runtime(&dir.0)?;
    files::publish(&dir.0, MANIFEST_NAME.as_bytes(), record.as_bytes(), true)?;
    check_stored(&dir.0, &receipt(&dir.0, name)?)?;
    dir.0.sync_all()?;
    remember(parent, name, &dir.0)?;
    parent.sync_all()
}

fn publish_with_options(
    parent: &File,
    apks: Apks<'_>,
    (signers, lineage): (Vec<String>, Lineage),
    allow_update: bool,
    install_source: Option<ManifestInstallSource>,
    mut step: impl FnMut(Step) -> io::Result<()>,
) -> io::Result<()> {
    let inventory = apks.inventory;
    let (name, digest) = (inventory.manifest.package.as_str(), &inventory.sha256);
    validate_publication(parent, apks)?;
    match locate(parent, name) {
        Ok(existing) => {
            let saved = receipt(&existing, name)?;
            if !apks.are(&saved) {
                if allow_update {
                    return update_in_place(
                        parent,
                        existing,
                        apks,
                        (signers, lineage),
                        install_source,
                    );
                }
                return Err(io::Error::new(
                    ErrorKind::AlreadyExists,
                    format!(
                        "{name} já está instalado com outro APK. Use `aether install --update` para atualização preservando os dados, ou `aether uninstall {name}` para remover"
                    ),
                ));
            }
            check_stored(&existing, &saved)?;
            return remember(parent, name, &existing);
        }
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    let installed_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    let (_, record) = Manifest::installed(
        name,
        FIRST_BASE,
        digest,
        Details {
            instance: format!("{:032x}", random()?),
            generation: 1,
            version_code: inventory.manifest.version_code.unwrap_or_default(),
            version_name: inventory.manifest.version_name.clone(),
            signers,
            lineage,
            abis: apks.abis(),
            installed_at,
            install_source,
            splits: apks.listed(),
        },
    )
    .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))?;
    let stage = format!("{INSTALLING}{:032x}", random()?);
    let pinned = transaction::install(parent, &stage, &folder(name), |dir| {
        step(Step::Reserved)?;
        files::make_directory(dir, b"package")?;
        let code = files::open_directory(dir, b"package")?;
        apks.publish(&code, false)?;
        step(Step::Apk)?;
        files::publish(
            dir,
            MANIFEST_NAME.as_bytes(),
            record.as_bytes(),
            false,
        )?;
        step(Step::Manifest)?;
        // What becomes visible is what a session will read.
        check_stored(dir, &receipt(dir, name)?)?;
        dir.sync_all()?;
        step(Step::Checked)
    })?;
    remember(parent, name, &pinned.0)?;
    parent.sync_all()?;
    step(Step::Published)
}

/// The shared lease of a session or preparation. Removing the container
/// needs the exclusive one.
pub(super) fn share(app: AdmittedApp) -> io::Result<Held> {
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
pub(super) fn profile_target(name: &str) -> io::Result<(AdmittedApp, Held)> {
    let held = hold_current(&root(&home()?, false)?, name)?;
    Ok((installed_app(&held.0, name)?, held))
}

pub(super) fn busy(error: io::Error) -> io::Error {
    if error.kind() == ErrorKind::WouldBlock {
        return io::Error::new(
            error.kind(),
            "aplicativo aberto ou em preparação. Feche-o e tente de novo",
        );
    }
    error
}

/// Takes the container out of sight in one step and then deletes it. The
/// launcher goes first: an interruption leaves an app that still opens by
/// the CLI, or nothing, and never a launcher without an app.
fn remove(
    parent: &File,
    applications: &Path,
    name: &str,
    mut step: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    if !package_name(name) || name.len() > 230 {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "informe o nome do pacote instalado",
        ));
    }
    recover(parent);
    let dir = Held::exclusive(locate(parent, name)?).map_err(busy)?;
    let place = PathBuf::from(std::ffi::OsString::from_vec(files::path_of(&dir.0)?));
    let (Some(holder), Some(leaf)) = (place.parent(), place.file_name()) else {
        return Err(ErrorKind::InvalidData.into());
    };
    let holder = File::open(holder)?;
    let _volume = environment::hold_app(&dir.0).map_err(busy)?;
    step("held")?;
    app_launcher::remove(applications, name)?;
    step("launcher")?;
    let gone = format!("{REMOVING}{:032x}", random()?);
    transaction::hide(&holder, leaf.as_encoded_bytes(), parent, &gone, &dir)?;
    parent.sync_all()?;
    step("hidden")?;
    match files::remove(parent, index(name).as_bytes()) {
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        other => other?,
    }
    transaction::discard(parent, &gone, &dir)?;
    parent.sync_all()
}

/// Removes an installed app with everything it stored.
pub fn uninstall(name: &str) -> io::Result<bool> {
    let home = home()?;
    let parent = root(&home, false).map_err(|e| {
        if e.kind() == ErrorKind::NotFound {
            return io::Error::new(e.kind(), "nenhum aplicativo instalado");
        }
        e
    })?;
    super::end_background(&path_of(super::administration::checked(name)?)?.join("runtime"))?;
    remove(&parent, &home.join("Applications"), name, |_| Ok(()))?;
    if let Err(e) = forget_storage(&home, name) {
        eprintln!("As pastas de {name} no armazenamento compartilhado ficaram: {e}");
    }
    if let Err(e) = crate::android::facades::accounts::remove_by_owner(&home, name) {
        eprintln!("As contas de {name} não foram removidas: {e}");
    }
    println!("{name} removido");
    // ADR 093: a volume from before the container is never deleted here.
    let legacy = laboratory().join(format!("installed-{name}"));
    if legacy.symlink_metadata().is_ok() {
        println!(
            "Dados anteriores à pasta .aet preservados em {}",
            legacy.display()
        );
    }
    Ok(true)
}

pub(in crate::core::app::activity) fn launcher_name(app: AdmittedApp) -> Option<String> {
    let dir = checked_directory(app).ok()?;
    let (bytes, _) = files::read_object(&dir, b"launcher-name", 255).ok()?;
    let name = String::from_utf8(bytes).ok()?;
    (name.ends_with(".app") && !name.starts_with('.') && !name.contains('/')).then_some(name)
}

/// Summary of an already-installed container for the same package, shown by
/// `aether install --preview` and **Aether Installer** so the user can review
/// an in-place update before consenting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExistingInstall {
    pub version_name: Option<String>,
    pub version_code: u64,
    pub same_signer: bool,
    pub downgrade: bool,
    pub installer: Option<String>,
}

pub struct InstallPreview {
    pub inventory: package::Inventory,
    pub label: Option<String>,
    pub icon: Option<Vec<u8>>,
    pub signature: Option<package::signature::VerifiedSignature>,
    pub permissions: Vec<String>,
    /// This exact APK was reviewed by the maintainer.
    pub registered: bool,
    /// Known reasons why it cannot open. Empty is not a promise that it does.
    pub incompatibilities: Vec<String>,
    /// Of all the APKs, which the confirmation repeats.
    pub digest: String,
    /// The names of the other APKs, for an app that comes in several.
    pub splits: Vec<String>,
    /// Present when this package is already installed on the host.
    pub existing: Option<ExistingInstall>,
}

/// The APKs at `path`, checked against each other: the base, its inventory and
/// signature, and the rest.
struct Received {
    bytes: Vec<u8>,
    inventory: package::Inventory,
    signature: Option<package::signature::VerifiedSignature>,
    splits: Vec<SplitApk<Vec<u8>>>,
}

impl Received {
    fn read(path: &Path) -> io::Result<Self> {
        let (bytes, others) = splits::read(path)?;
        let inventory = package::inspect(&bytes).map_err(io::Error::other)?;
        if let Some(name) = &inventory.manifest.split {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                format!("este arquivo é só uma parte do app ({name}). Instale a pasta com todos os APKs"),
            ));
        }
        let signature = package::signature::verify_for_storage(&bytes).map_err(io::Error::other)?;
        let signers = signature.as_ref().map_or(&[][..], |s| &s.signers);
        let others = (others.into_iter())
            .map(|bytes| {
                let digest = sha256_hex(&bytes);
                (bytes, digest)
            })
            .collect();
        let splits = splits::authenticate(&inventory.manifest, signers, others)?;
        Ok(Self { bytes, inventory, signature, splits })
    }

    fn digest(&self) -> String {
        let splits = self.splits.iter().map(|part| (part.split.name.as_str(), part.split.digest.as_str()));
        set_digest(&self.inventory.sha256, splits)
    }

    /// Only an installation asks for this: an app installed before the rule
    /// still opens.
    fn complete(&self) -> io::Result<()> {
        let manifests = (self.splits.iter())
            .map(|part| package::outline(&part.bytes, &part.split.digest).map(|apk| apk.manifest))
            .collect::<Result<Vec<_>, _>>()
            .map_err(io::Error::other)?;
        splits::complete(&self.inventory.manifest, &manifests)
    }
}

pub fn preview_install(path: &Path) -> io::Result<InstallPreview> {
    let received = Received::read(path)?;
    let digest = received.digest();
    let missing = received.complete().err();
    let Received { bytes, inventory, signature, splits } = received;
    let (label, icon) = package::launcher_metadata(&bytes)
        .map(|(label, icon)| (label, icon.ok()))
        .unwrap_or_default();
    let permissions = inventory.manifest.declared_permission_names();
    let (registered, mut incompatibilities) = match signature.clone() {
        None => (
            false,
            vec!["somente assinatura v1: fica guardado, sem abrir".to_owned()],
        ),
        Some(signature) => match admission_check::verified_profile(&bytes, signature) {
            Ok(report) => (report.registered, report.incompatibilities),
            Err((_, reason)) => (false, vec![reason]),
        },
    };
    incompatibilities.extend(missing.map(|e| e.to_string()));
    let existing = existing_for_preview(&inventory, signature.as_ref());
    Ok(InstallPreview {
        digest,
        splits: splits.into_iter().map(|part| part.split.name).collect(),
        inventory,
        label,
        icon,
        signature,
        permissions,
        registered,
        incompatibilities,
        existing,
    })
}

fn existing_for_preview(
    inventory: &package::Inventory,
    signature: Option<&package::signature::VerifiedSignature>,
) -> Option<ExistingInstall> {
    let name = inventory.manifest.package.as_str();
    let dir = located(name).ok()?;
    let saved = receipt(&dir, name).ok()?;
    let details = saved.details?;
    let same_signer =
        signature.is_some_and(|new| new.who().may_update(installed_signers(&details)));
    let new_code = inventory.manifest.version_code.unwrap_or_default();
    Some(ExistingInstall {
        version_name: details.version_name,
        version_code: details.version_code as u64,
        same_signer,
        downgrade: new_code < details.version_code,
        installer: details
            .install_source
            .and_then(|s| s.installing.or(s.update_owner)),
    })
}

/// Checks Android 15 `UPDATE_PACKAGES_WITHOUT_USER_ACTION` container invariants
/// (already installed, same installer or update owner, compatible signature, no
/// downgrade) and executes an in-place update when all hold. First installs
/// always return `NeedsUserAction`.
pub(super) fn silent_update_from_store(
    apk_path: &Path,
    installer_package: &str,
    package_source: i32,
) -> io::Result<crate::android::activity::authority::SilentUpdateOutcome> {
    use crate::android::activity::authority::SilentUpdateOutcome;
    let received = Received::read(apk_path)?;
    let name = received.inventory.manifest.package.as_str();
    let Ok(dir) = located(name) else {
        // First installation is never silent.
        return Ok(SilentUpdateOutcome::NeedsUserAction);
    };
    let (saved, version) = versioned_receipt(&dir, name)?;
    let Some(old) = &saved.details else {
        return Ok(SilentUpdateOutcome::NeedsUserAction);
    };
    let same_owner = old.install_source.as_ref().is_some_and(|src| {
        src.update_owner.as_deref() == Some(installer_package)
            || src.installing.as_deref() == Some(installer_package)
    });
    if !same_owner {
        return Ok(SilentUpdateOutcome::NeedsUserAction);
    }
    let Some(sig) = &received.signature else {
        return Ok(SilentUpdateOutcome::Incompatible(
            "APK sem assinatura v2/v3 verificada".into(),
        ));
    };
    if !sig.who().may_update(installed_signers(old)) {
        return Ok(SilentUpdateOutcome::Incompatible(
            "Assinatura incompatível com a versão instalada".into(),
        ));
    }
    let new_code = received.inventory.manifest.version_code.unwrap_or_default();
    if new_code < old.version_code {
        return Ok(SilentUpdateOutcome::Incompatible(format!(
            "Downgrade recusado (instalado {}, recebido {new_code})",
            old.version_code
        )));
    }
    let package = name.to_owned();
    let source = ManifestInstallSource {
        initiating: Some(installer_package.to_owned()),
        originating: None,
        installing: Some(installer_package.to_owned()),
        update_owner: Some(installer_package.to_owned()),
        package_source: package_source.clamp(0, 5),
    };
    if !install_received(
        received,
        InstallOptions {
            confirmed: None,
            allow_update: true,
            install_source: Some(source),
        },
        Some(SilentTarget { dir, saved, version }),
    )? {
        return Ok(SilentUpdateOutcome::NeedsUserAction);
    }
    Ok(SilentUpdateOutcome::Updated { package })
}

pub fn install_confirmed(path: &Path, digest: &str) -> io::Result<bool> {
    install_with_options(
        path,
        InstallOptions {
            confirmed: Some(digest.to_owned()),
            ..Default::default()
        },
    )
}

pub fn install_with_options(path: &Path, options: InstallOptions) -> io::Result<bool> {
    install_received(Received::read(path)?, options, None)
}

/// Keep the bytes and authenticated split order from the original read.
/// Only a stale silent target returns false, before any launcher work.
fn install_received(
    received: Received,
    options: InstallOptions,
    silent: Option<SilentTarget>,
) -> io::Result<bool> {
    if options
        .confirmed
        .as_deref()
        .is_some_and(|expected| expected != received.digest())
    {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "O APK mudou após a análise. Abra o arquivo novamente.",
        ));
    }
    received.complete()?;
    let Received { bytes, inventory, signature, splits } = received;
    let admitted = AdmittedApp::from_digest(&inventory.sha256).filter(|_| splits.is_empty());
    let mut verified = None;
    let name = inventory.manifest.package.clone();
    policy::decide(&policy::Request {
        mode: Mode::Consumer,
        origin: admitted.map_or(Origin::Unadmitted, |app| origin(Some(&app))),
        // Every branch below refuses a signature that does not match.
        signature: Signature::Verified,
        debuggable: package::app_info::debuggable(&inventory.manifest)?,
        operation: Operation::Install,
        place: Place::Container,
        declared: false,
    })?;
    let identity = if let Some(app) = admitted {
        if name != app.package() {
            return Err(ErrorKind::PermissionDenied.into());
        }
        (vec![app.signer().to_owned()], Vec::new())
    } else {
        verified = signature;
        let single_signer = verified
            .as_ref()
            .filter(|s| s.signers.len() == 1 && s.lineage.is_empty())
            .map(|s| s.signers[0].as_str());
        if admission_check::reserved_install_package_for(&name, single_signer) {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                format!("{name} é um nome reservado"),
            ));
        }
        if verified.is_none() {
            eprintln!("Assinatura v1 verificada somente para armazenamento");
        }
        verified
            .as_ref()
            .map(|s| (s.signers.clone(), s.lineage.clone()))
            .unwrap_or_default()
    };
    let home = home()?;
    let undone = |e: io::Error| match e.kind() {
        ErrorKind::StorageFull => io::Error::new(e.kind(), "disco cheio. Nada foi instalado"),
        ErrorKind::PermissionDenied => io::Error::new(
            e.kind(),
            format!("sem permissão ou assinatura incompatível em ~/{PLACE} ({e}). Nada foi alterado"),
        ),
        _ => e,
    };
    let parent = match root(&home, silent.is_none()) {
        Err(e) if silent.is_some() && e.kind() == ErrorKind::NotFound => return Ok(false),
        other => other.map_err(undone)?,
    };
    let apks = Apks { inventory: &inventory, bytes: &bytes, splits: &splits };
    if let Some(target) = silent {
        if !publish_silent(&parent, target, apks, identity, options.install_source)
            .map_err(undone)?
        {
            return Ok(false);
        }
    } else {
        publish_with_options(
            &parent,
            apks,
            identity,
            options.allow_update,
            options.install_source,
            |_| Ok(()),
        )
        .map_err(undone)?;
    }
    println!(
        "Pasta instalada · {}",
        Path::new(&std::ffi::OsString::from_vec(files::path_of(&locate(
            &parent, &name
        )?)?))
        .display()
    );
    if inventory.manifest.launcher_activity.is_none() {
        // Android shows no icon for a package that opens no screen, as one
        // that only serves other apps. An older version may have had one.
        app_launcher::remove(&home.join("Applications"), &name)?;
        println!("{name} instalado · sem tela inicial, atende outros apps");
        return Ok(true);
    }
    let (label, icon) = package::launcher_metadata(&bytes).unwrap_or_else(|e| (None, Err(e)));
    let artwork = icon
        .map_err(|error| {
            eprintln!("Ícone do APK indisponível ({error}), usando o padrão do macOS");
        })
        .ok();
    let launcher = app_launcher::publish(
        &home.join("Applications"),
        &name,
        &std::env::current_exe()?,
        artwork.as_deref(),
        label.as_deref(),
    )
    .map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("{name} instalado, sem o launcher ({e}). Repita aether install para criá-lo"),
        )
    })?;
    // A cosmetic hint only. Never use it to find executable code or authorize a session.
    let dir = locate(&parent, &name)?;
    let filename = launcher
        .file_name()
        .ok_or(ErrorKind::InvalidData)?
        .as_encoded_bytes();
    if let Err(e) = files::publish(&dir, b"launcher-name", filename, true) {
        eprintln!("Nome do launcher indisponível para o Dock da CLI ({e})");
    }
    println!("Launcher · {}", launcher.display());
    let app = match (admitted, verified) {
        (Some(app), _) => Some(app),
        (None, Some(signature)) => {
            let result = admission_check::verified_profile(&bytes, signature)
                .map_err(|(_, message)| io::Error::other(message))
                .and_then(|report| {
                    let splits = splits.into_iter().map(|part| part.split).collect();
                    external::from_profile(&bytes, &report, splits)
                });
            match result {
                Ok(app) => Some(app),
                Err(e) => {
                    eprintln!("{name} instalado · preparação pendente ({e})");
                    None
                }
            }
        }
        (None, None) => None,
    };
    if let Some(app) = app {
        drop(bytes);
        let result = (|| -> io::Result<&str> {
            let _shared = share(app)?;
            let state = installation_of(app, &installed(app)?)?;
            let kept = kept(&self::path(app)?)?;
            match state {
                Installation::Installed => {
                    admitted_bytes(app)?;
                    resolve_installed(app)?;
                    Ok("volume de execução existente conferido")
                }
                state if state == Installation::Absent || kept => {
                    if prepare_installed(
                        app,
                        admitted_bytes(app)?,
                        LaunchLogs::Off,
                        Regime::QuickCore,
                    )? {
                        Ok("volume de execução preparado")
                    } else {
                        Err(io::Error::other("preparação incompleta"))
                    }
                }
                _ => Err(io::Error::other("volume existente incompleto, preservado")),
            }
        })();
        match result {
            Ok(status) => println!("{name} instalado · {status}"),
            Err(error) => eprintln!(
                "{name} instalado · preparação pendente ({error}) · nova tentativa na abertura"
            ),
        }
    } else {
        println!("{name} instalado em .aet · nova tentativa de preparação na abertura");
    }
    Ok(true)
}

// The registry decides which exact digest can enter the runtime. Never
// take a digest supplied by a container as a launch grant.
pub(super) fn path(app: AdmittedApp) -> io::Result<PathBuf> {
    path_of(app.package())
}

pub(super) fn path_of(package: &str) -> io::Result<PathBuf> {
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
pub(super) fn from_path(request: &Path) -> io::Result<AdmittedApp> {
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
pub(super) fn stored_mapped_with_digest(
    name: &str,
) -> io::Result<(File, crate::platforms::memory::file::ReadOnlyMap, String)> {
    stored_checked(name, base_mapped_with_digest)
}

/// Return one checked snapshot and its verified digest together. Callers
/// inspecting the same bytes need not hash them again. This check alone
/// never authorizes package execution.
pub(super) fn stored_with_digest(name: &str) -> io::Result<(File, Vec<u8>, String)> {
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
fn with_receipt<T>(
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
pub(super) fn located(name: &str) -> io::Result<File> {
    if !package_name(name) || name.len() > 230 {
        return Err(ErrorKind::InvalidInput.into());
    }
    locate(&root(&home()?, false)?, name)
}

/// The APK of an installed app, open and not checked.
pub(super) fn base_file(name: &str) -> io::Result<File> {
    if !package_name(name) || name.len() > 230 {
        return Err(ErrorKind::InvalidInput.into());
    }
    let dir = locate(&root(&home()?, false)?, name)?;
    let manifest = receipt(&dir, name)?;
    let (folders, file) = (manifest.base.rsplit_once('/')).unwrap_or(("", &manifest.base));
    let mut place = dir;
    for folder in folders.split('/').filter(|folder| !folder.is_empty()) {
        place = files::open_directory(&place, folder.as_bytes())?;
    }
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
    let ((map, digest), others) = crate::platforms::stages::timed("select.hash", || {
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

pub(super) fn has_external_by_name(name: &str) -> io::Result<bool> {
    if !package_name(name) || name.len() > 230 {
        return Ok(false);
    }
    match root(&home()?, false).and_then(|parent| locate(&parent, name)) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub(super) fn external_by_name_with_data(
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

pub(super) fn checked_directory(app: AdmittedApp) -> io::Result<File> {
    let parent = root(&home()?, false)?;
    let dir = locate(&parent, app.package())?;
    checked_receipt(&dir, app)?;
    Ok(dir)
}

/// The installation and the profiled opening must agree on the whole set,
/// including split order. The caller decides when a new check is required.
#[cfg(feature = "keystore")]
pub(super) fn checked_receipt(dir: &File, app: AdmittedApp) -> io::Result<Manifest> {
    let saved = receipt(dir, app.package())?;
    validate_admitted(&saved, app)?;
    Ok(saved)
}

fn validate_admitted(saved: &Manifest, app: AdmittedApp) -> io::Result<()> {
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
pub(super) fn stored_file_and_digest(name: &str) -> io::Result<(File, File, String)> {
    stored_checked(name, |dir, saved| {
        let (parent, filename) = apk_parent(dir, saved)?;
        let (file, digest, _) = stream_base(&parent, filename, saved)?;
        Ok((file, digest))
    })
}

/// Keep the receipt and APK version checks around the entire inspection.
/// Neighbors must not publish a manifest read after the hashed file changed.
pub(super) fn inspect_stored_base<T>(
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

fn stream_base(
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

/// Verifies the stored APK digest of an admitted app via streaming 64 KiB
/// SHA-256 without allocating a `Vec<u8>`.
pub(super) fn verify_admitted(app: AdmittedApp) -> io::Result<()> {
    read_admitted(app, |dir, manifest| {
        // Preserve the launch diagnostic order when both a split and the
        // base are invalid. Installation checks in the opposite order.
        let (place, file) = apk_parent(dir, manifest)?;
        verify_splits(&place, manifest)?;
        stream_base(&place, file, manifest).map(drop)
    })
}

/// Validate names, order and digests against the exact receipt used by
/// this reader. The directory by itself never authorizes a later read.
fn read_admitted<T>(
    app: AdmittedApp,
    read: impl FnOnce(&File, &Manifest) -> io::Result<T>,
) -> io::Result<T> {
    with_receipt(app.package(), |dir, manifest| {
        validate_admitted(manifest, app)?;
        read(dir, manifest)
    })
    .map(|(_, value)| value)
}

pub(super) fn admitted_bytes(app: AdmittedApp) -> io::Result<Vec<u8>> {
    read_admitted(app, base)
}

pub fn list_containers() -> io::Result<Vec<String>> {
    Ok(container_states()?
        .into_iter()
        .filter_map(|(name, state)| (state == Installation::Container).then_some(name))
        .collect())
}

fn candidate_name(entry: &[u8], directory: bool) -> Option<&str> {
    std::str::from_utf8(entry)
        .ok()?
        .strip_suffix(if directory { ".aet" } else { ".place" })
        .filter(|name| package_name(name))
}

/// Install the watch *before* taking each snapshot. A package published
/// after enumeration, or a receipt replaced after reading, must leave a
/// signal for the next comparison. Keep the exact descriptors registered.
pub(super) fn installed_now(
    mut follow: impl FnMut(&File) -> io::Result<()>,
) -> io::Result<(std::collections::BTreeMap<String, String>, Vec<File>)> {
    use std::collections::BTreeMap;
    let parent = root(&home()?, false)?;
    follow(&parent)?;
    let entries = files::entries(&parent)?;
    let mut candidates = BTreeMap::new();
    for (entry, is_dir) in &entries {
        if let Some(name) = candidate_name(entry, *is_dir) {
            // An index may survive beside its canonical container. Group
            // by package so directory order never chooses the authority.
            let canonical = candidates.entry(name).or_insert(None);
            if *is_dir {
                *canonical = Some(entry.as_slice());
            }
        }
    }
    let mut apps = BTreeMap::new();
    let mut folders = Vec::with_capacity(candidates.len() + 1);
    for (name, canonical) in candidates {
        let dir = if let Some(entry) = canonical {
            files::open_directory(&parent, entry)?
        } else {
            match locate(&parent, name) {
                // A stale or malformed Finder note cannot publish an app.
                Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => continue,
                other => other?,
            }
        };
        follow(&dir)?;
        match receipt(&dir, name) {
            Ok(saved) => {
                let splits = saved.splits().iter().map(|(n, d)| (n.as_str(), d.as_str()));
                apps.insert(name.to_owned(), set_digest(&saved.sha256, splits));
            }
            // Installing a receipt inside an existing folder need not
            // touch the parent. Keep watching even an incomplete folder.
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => {}
            Err(e) => return Err(e),
        }
        folders.push(dir);
    }
    folders.push(parent);
    Ok((apps, folders))
}

/// Read receipts only. A missing or malformed receipt is local to that
/// directory. Permissions and other filesystem errors still reach the caller.
pub fn container_states() -> io::Result<Vec<(String, Installation)>> {
    let parent = match root(&home()?, false) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut names = Vec::new();
    for (entry, is_dir) in files::entries(&parent)? {
        let Some(name) = candidate_name(&entry, is_dir) else {
            continue;
        };
        if !is_dir {
            // A container that Finder moved is still installed.
            if files::open_directory(&parent, folder(name).as_bytes()).is_err()
                && let Ok(dir) = locate(&parent, name)
            {
                let state = receipt(&dir, name)
                    .map_or(Installation::Incomplete, |_| Installation::Container);
                names.push((name.to_owned(), state));
            }
            continue;
        }
        let dir = files::open_directory(&parent, &entry)?;
        let state = match receipt(&dir, name) {
            Ok(_) => Installation::Container,
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => {
                Installation::Incomplete
            }
            Err(e) => return Err(e),
        };
        names.push((name.to_owned(), state));
    }
    names.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary() -> io::Result<PathBuf> {
        let temp = std::env::temp_dir().join(format!("aet-{:x}", random()?));
        fs::DirBuilder::new().mode(0o700).create(&temp)?;
        Ok(temp)
    }

    fn inventory(name: &str, bytes: &[u8]) -> package::Inventory {
        let mut manifest = package::Manifest::default();
        manifest.package = name.into();
        manifest.version_code = Some(1);
        package::Inventory {
            size: bytes.len() as u64,
            sha256: sha256_hex(bytes),
            entries: 0,
            manifest,
            dex: Vec::new(),
            native: Vec::new(),
        }
    }

    fn put(
        parent: &File,
        name: &str,
        bytes: &[u8],
        step: impl FnMut(Step) -> io::Result<()>,
    ) -> io::Result<()> {
        publish(
            parent,
            &inventory(name, bytes),
            bytes,
            (vec!["a".repeat(64)], Vec::new()),
            step,
        )
    }

    fn names(folder: &Path) -> io::Result<Vec<String>> {
        let mut names = fs::read_dir(folder)?
            .map(|e| Ok(e?.file_name().into_string().unwrap()))
            .collect::<io::Result<Vec<_>>>()?;
        names.sort();
        Ok(names)
    }

    /// Everything but the index, which each published app has.
    fn shown(folder: &Path) -> io::Result<Vec<String>> {
        let mut names = names(folder)?;
        names.retain(|name| !name.ends_with(".place"));
        Ok(names)
    }

    #[test]
    fn atomic_directory_install_rejects_substitution_and_never_grants_launch() -> io::Result<()> {
        let temp = temporary()?;
        let parent = root(&temp, true)?;
        let data = b"fixture";
        assert!(put(&parent, "../escape", data, |_| Ok(())).is_err());
        for _ in 0..2 {
            put(&parent, "org.example", data, |_| Ok(()))?;
        }
        let path = temp.join(PLACE).join("org.example.aet");
        assert!(path.is_dir() && !path.join("launcher-v1").exists());
        let file = path.join("package/base.apk");
        assert_eq!(fs::read(&file)?, data);
        let manifest = receipt(&File::open(&path)?, "org.example")?;
        assert_eq!(manifest.generation(), 1);
        assert_eq!(manifest.details.unwrap().signers, ["a".repeat(64)]);
        let error = put(&parent, "org.example", b"new", |_| Ok(())).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::AlreadyExists);
        assert!(error.to_string().contains("atualização"), "{error}");
        fs::write(&file, b"changed")?;
        assert!(put(&parent, "org.example", data, |_| Ok(())).is_err());
        std::os::unix::fs::symlink(&path, path.with_file_name("com.other.aet"))?;
        assert!(put(&parent, "com.other", data, |_| Ok(())).is_err());
        fs::remove_dir_all(temp)
    }

    #[test]
    fn the_shared_storage_outlives_the_app_that_wrote_to_it() -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let temp = temporary()?;
        forget_storage(&temp, "org.example")?;
        let place = storage_of(&temp, "org.example")?;
        assert_eq!(fs::metadata(&place)?.permissions().mode() & 0o777, 0o700);
        let user = place.join("0");
        fs::write(user.join("Documents/kept.txt"), b"kept")?;
        fs::write(user.join("Android/data/org.example/gone"), b"gone")?;
        fs::create_dir(user.join("Android/media/org.example"))?;
        // A standard directory that the user deleted is not made again.
        fs::remove_dir(user.join("Alarms"))?;
        storage_of(&temp, "org.other")?;
        assert!(!user.join("Alarms").exists() && user.join("DCIM").is_dir());
        forget_storage(&temp, "org.example")?;
        for base in ["data", "obb", "media"] {
            assert!(!user.join("Android").join(base).join("org.example").exists());
        }
        assert!(user.join("Android/data/org.other").is_dir());
        assert_eq!(fs::read(user.join("Documents/kept.txt"))?, b"kept");
        // Nobody else may write where the apps read.
        fs::set_permissions(&place, fs::Permissions::from_mode(0o770))?;
        assert!(storage_of(&temp, "org.other").is_err());
        fs::remove_dir_all(temp)
    }

    /// Containers of schema 1.0 stay installed and readable.
    #[test]
    fn the_first_manifest_is_still_an_installed_container() -> io::Result<()> {
        let temp = temporary()?;
        let parent = root(&temp, true)?;
        put(&parent, "org.example", b"apk", |_| Ok(()))?;
        let record = temp.join(PLACE).join("org.example.aet/manifest.json");
        fs::write(
            &record,
            format!(
                "{{\"schema\":\"1.0\",\"package\":\"org.example\",\"sha256\":\"{}\",\"base\":\"package/base.apk\"}}\n",
                sha256_hex(b"apk")
            ),
        )?;
        put(&parent, "org.example", b"apk", |_| Ok(()))?;
        let dir = files::open_directory(&parent, b"org.example.aet")?;
        assert_eq!(base(&dir, &receipt(&dir, "org.example")?)?, b"apk");
        assert!(receipt(&dir, "org.other").is_err());
        fs::remove_dir_all(temp)
    }

    const STEPS: [Step; 5] = [
        Step::Reserved,
        Step::Apk,
        Step::Manifest,
        Step::Checked,
        Step::Published,
    ];

    #[test]
    fn a_failure_at_any_step_leaves_nothing_visible() -> io::Result<()> {
        for failing in STEPS {
            let temp = temporary()?;
            let folder = temp.join(PLACE);
            let parent = root(&temp, true)?;
            let result = put(&parent, "org.example", b"apk", |step| {
                if step == failing {
                    return Err(ErrorKind::StorageFull.into());
                }
                Ok(())
            });
            assert_eq!(result.unwrap_err().kind(), ErrorKind::StorageFull);
            // Once published it is installed, whatever happens later.
            let expected: &[&str] = match failing {
                Step::Published => &["org.example.aet", "org.example.place"],
                _ => &[],
            };
            assert_eq!(names(&folder)?, expected, "{failing:?}");
            fs::remove_dir_all(temp)?;
        }
        Ok(())
    }

    const KILL: &str = "AETHER_TEST_KILL";

    fn die() -> io::Result<()> {
        // SAFETY: a signal to this very process, which runs only this test.
        unsafe { libc::kill(libc::getpid(), libc::SIGKILL) };
        unreachable!("SIGKILL returned")
    }

    /// Runs this test again as a child that dies at `point`.
    fn killed(test: &str, home: &Path, point: &str) -> io::Result<()> {
        use std::os::unix::process::ExitStatusExt;
        let status = crate::platforms::process::sealed(std::env::current_exe()?)
            .args([
                "--exact",
                &format!("{}::{test}", module_path!()["aether::".len()..].to_owned()),
            ])
            .env(KILL, point)
            .env("AETHER_TEST_HOME", home)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        assert_eq!(status.signal(), Some(libc::SIGKILL), "{point}: {status}");
        Ok(())
    }

    fn victim() -> Option<(PathBuf, String)> {
        Some((
            std::env::var_os("AETHER_TEST_HOME")?.into(),
            std::env::var(KILL).ok()?,
        ))
    }

    #[test]
    fn a_killed_installation_is_cleaned_by_the_next_one() -> io::Result<()> {
        if let Some((home, point)) = victim() {
            return put(&root(&home, true)?, "org.example", b"apk", |step| {
                if format!("{step:?}") == point {
                    return die();
                }
                Ok(())
            });
        }
        for step in STEPS {
            let temp = temporary()?;
            let folder = temp.join(PLACE);
            killed(
                "a_killed_installation_is_cleaned_by_the_next_one",
                &temp,
                &format!("{step:?}"),
            )?;
            let left = shown(&folder)?;
            assert_eq!(left.len(), 1, "{left:?}");
            assert_eq!(left[0] == "org.example.aet", step == Step::Published);
            // Another live installation is never taken for a dead one.
            let parent = root(&temp, true)?;
            let live = format!("{INSTALLING}{:032x}", 1);
            files::make_directory(&parent, live.as_bytes())?;
            let owner = Held::exclusive(files::open_directory(&parent, live.as_bytes())?)?;
            put(&parent, "org.other", b"apk", |_| Ok(()))?;
            let mut expected = vec![live, "org.other.aet".to_owned()];
            if step == Step::Published {
                expected.insert(1, "org.example.aet".into());
            }
            assert_eq!(shown(&folder)?, expected, "{step:?}");
            drop(owner);
            fs::remove_dir_all(temp)?;
        }
        Ok(())
    }

    #[test]
    fn a_killed_removal_never_shows_half_an_app() -> io::Result<()> {
        if let Some((home, point)) = victim() {
            let parent = root(&home, false)?;
            return remove(&parent, &home.join("Applications"), "org.example", |step| {
                if step == point {
                    return die();
                }
                Ok(())
            });
        }
        for step in ["held", "launcher", "hidden"] {
            let temp = temporary()?;
            let folder = temp.join(PLACE);
            let parent = root(&temp, true)?;
            put(&parent, "org.example", b"apk", |_| Ok(()))?;
            killed("a_killed_removal_never_shows_half_an_app", &temp, step)?;
            let visible = folder.join("org.example.aet");
            assert_eq!(visible.exists(), step != "hidden", "{step}");
            if visible.exists() {
                let dir = files::open_directory(&parent, b"org.example.aet")?;
                base(&dir, &receipt(&dir, "org.example")?)?;
                remove(&parent, &temp.join("Applications"), "org.example", |_| {
                    Ok(())
                })?;
            } else {
                put(&parent, "org.example", b"apk", |_| Ok(()))?;
                assert_eq!(shown(&folder)?, ["org.example.aet"]);
                remove(&parent, &temp.join("Applications"), "org.example", |_| {
                    Ok(())
                })?;
            }
            assert!(names(&folder)?.is_empty(), "{step}");
            fs::remove_dir_all(temp)?;
        }
        Ok(())
    }

    #[test]
    fn a_moved_container_is_found_and_a_copy_is_not() -> io::Result<()> {
        let temp = temporary()?;
        let parent = root(&temp, true)?;
        let managed = temp.join(PLACE).join("org.example.aet");
        put(&parent, "org.example", b"apk", |_| Ok(()))?;
        let inode = |file: &File| io::Result::Ok(file.metadata()?.ino());
        let original = inode(&locate(&parent, "org.example")?)?;
        let desk = temp.join("Desk top");
        fs::create_dir(&desk)?;
        let moved = desk.join("My app.aet");
        fs::rename(&managed, &moved)?;
        assert_eq!(inode(&locate(&parent, "org.example")?)?, original);
        // The same APK is still installed, and another one is still refused.
        put(&parent, "org.example", b"apk", |_| Ok(()))?;
        assert!(put(&parent, "org.example", b"other", |_| Ok(())).is_err());
        assert!(!managed.exists());
        // In the trash it is no longer installed.
        let trash = temp.join(".Trash");
        fs::create_dir(&trash)?;
        fs::rename(&moved, trash.join("My app.aet"))?;
        let absent = || locate(&parent, "org.example").unwrap_err().kind();
        assert_eq!(absent(), ErrorKind::NotFound);
        fs::rename(trash.join("My app.aet"), &moved)?;
        assert!(locate(&parent, "org.example").is_ok());
        // Another user could change a container others may write to.
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&moved, fs::Permissions::from_mode(0o777))?;
        assert_eq!(absent(), ErrorKind::PermissionDenied);
        fs::set_permissions(&moved, fs::Permissions::from_mode(0o700))?;
        volume::released(|| {
            remove(&parent, &temp.join("Applications"), "org.example", |_| {
                Ok(())
            })
        })?;
        assert!(!moved.exists() && desk.exists());
        assert!(names(&temp.join(PLACE))?.is_empty());
        assert_eq!(absent(), ErrorKind::NotFound);
        // A forged record reaches nothing that is not the directory it names.
        for forged in ["AETI1 0", "AETI1 1/../..", "/", "AETI1 1"] {
            files::create_note(&parent, b"org.example.place", forged)?;
            assert!(locate(&parent, "org.example").is_err(), "{forged:?}");
            files::remove(&parent, b"org.example.place")?;
        }
        fs::remove_dir_all(temp)
    }

    #[test]
    fn removal_waits_for_every_lease_and_reaches_closed_directories() -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let temp = temporary()?;
        let parent = root(&temp, true)?;
        let applications = temp.join("Applications");
        let gone = |name: &str| remove(&parent, &applications, name, |_| Ok(()));
        for name in ["../org.example", "org", ""] {
            assert_eq!(gone(name).unwrap_err().kind(), ErrorKind::InvalidInput);
        }
        assert_eq!(gone("org.example").unwrap_err().kind(), ErrorKind::NotFound);
        put(&parent, "org.example", b"apk", |_| Ok(()))?;
        let path = temp.join(PLACE).join("org.example.aet");
        let data = path.join("runtime/volume/data");
        for dir in [
            "runtime",
            "runtime/volume",
            "runtime/volume/data",
            "data",
            "data/volume",
        ] {
            fs::DirBuilder::new().mode(0o700).create(path.join(dir))?;
        }
        fs::write(data.join("kept"), b"x")?;
        fs::set_permissions(&data, fs::Permissions::from_mode(0o500))?;
        // A session shares the container. Its supervisor keeps the volume.
        for (place, exclusive) in [
            ("", false),
            ("runtime", true),
            ("runtime/volume", true),
            ("data/volume", true),
        ] {
            let file = File::open(path.join(place))?;
            let lease = if exclusive {
                Held::exclusive(file)?
            } else {
                Held::shared(file)?
            };
            assert_eq!(
                gone("org.example").unwrap_err().kind(),
                ErrorKind::WouldBlock,
                "{place}"
            );
            assert!(data.join("kept").exists());
            drop(lease);
        }
        volume::released(|| gone("org.example"))?;
        assert!(names(&temp.join(PLACE))?.is_empty());
        // A broken container can still be removed.
        put(&parent, "org.example", b"apk", |_| Ok(()))?;
        fs::write(path.join(MANIFEST_NAME), b"{}")?;
        volume::released(|| gone("org.example"))?;
        assert!(names(&temp.join(PLACE))?.is_empty());
        fs::remove_dir_all(temp)
    }

    #[test]
    fn in_place_update_preserves_data_and_refuses_signer_mismatch_and_downgrade() -> io::Result<()>
    {
        let temp = temporary()?;
        let parent = root(&temp, true)?;
        let signer_a = vec!["a".repeat(64)];
        let signer_b = vec!["b".repeat(64)];
        let source = ManifestInstallSource {
            initiating: Some("org.example.store".into()),
            originating: None,
            installing: Some("org.example.store".into()),
            update_owner: Some("org.example.store".into()),
            package_source: 2,
        };
        let mut v1 = inventory("org.example", b"apk-v1");
        v1.manifest.version_code = Some(10);
        publish_with_options(
            &parent,
            Apks { inventory: &v1, bytes: b"apk-v1", splits: &[] },
            (signer_a.clone(), Vec::new()),
            false,
            Some(source.clone()),
            |_| Ok(()),
        )?;
        let path = temp.join(PLACE).join("org.example.aet");
        fs::create_dir_all(path.join("data"))?;
        fs::write(path.join("data/user-file"), b"keep-me")?;
        fs::write(path.join("permissions-v1"), b"keep-perms")?;

        let first = receipt(&File::open(&path)?, "org.example")?;
        assert_eq!(first.schema, (1, 2));
        assert_eq!(first.generation(), 1);
        let first_details = first.details.clone().unwrap();
        assert_eq!(first_details.install_source.as_ref(), Some(&source));

        // Negative control 1: different signer is refused, leaving gen 1 & data intact.
        let mut bad_sig = inventory("org.example", b"apk-v2-forged");
        bad_sig.manifest.version_code = Some(11);
        let err = publish_with_options(
            &parent,
            Apks { inventory: &bad_sig, bytes: b"apk-v2-forged", splits: &[] },
            (signer_b, Vec::new()),
            true,
            Some(source.clone()),
            |_| Ok(()),
        )
        .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::PermissionDenied);
        assert_eq!(receipt(&File::open(&path)?, "org.example")?.generation(), 1);

        // Negative control 2: downgrade is refused, leaving gen 1 intact.
        let mut downgrade = inventory("org.example", b"apk-v0");
        downgrade.manifest.version_code = Some(9);
        let err = publish_with_options(
            &parent,
            Apks { inventory: &downgrade, bytes: b"apk-v0", splits: &[] },
            (signer_a.clone(), Vec::new()),
            true,
            Some(source.clone()),
            |_| Ok(()),
        )
        .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(receipt(&File::open(&path)?, "org.example")?.generation(), 1);

        // Positive: same signer and higher versionCode updates in-place, preserving data & permissions.
        let mut v2 = inventory("org.example", b"apk-v2");
        v2.manifest.version_code = Some(12);
        publish_with_options(
            &parent,
            Apks { inventory: &v2, bytes: b"apk-v2", splits: &[] },
            (signer_a, Vec::new()),
            true,
            Some(source.clone()),
            |_| Ok(()),
        )?;
        let updated = receipt(&File::open(&path)?, "org.example")?;
        assert_eq!(updated.generation(), 2);
        assert_eq!(updated.base, "package/2/base.apk");
        assert_eq!(base(&File::open(&path)?, &updated)?, b"apk-v2");
        let updated_details = updated.details.unwrap();
        assert_eq!(updated_details.instance, first_details.instance);
        assert_eq!(updated_details.installed_at, first_details.installed_at);
        assert_eq!(updated_details.version_code, 12);
        assert_eq!(updated_details.install_source.as_ref(), Some(&source));
        assert_eq!(fs::read(path.join("data/user-file"))?, b"keep-me");
        assert_eq!(fs::read(path.join("permissions-v1"))?, b"keep-perms");

        fs::remove_dir_all(temp)
    }
}
