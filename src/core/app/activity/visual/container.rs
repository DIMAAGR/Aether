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

mod approval;
mod inventory;
mod location;
mod publication;
mod removal;
mod transaction;

pub use approval::preview_install;
pub(super) use approval::silent_update_from_store;
pub(super) use inventory::{admitted_bytes, admitted_splits, installed_now, verify_admitted};
use inventory::{check_stored, others};
pub use inventory::{container_states, list_containers};
#[cfg(feature = "keystore")]
pub(super) use location::checked_receipt;
pub use location::has_app;
#[cfg(feature = "telemetry")]
pub(super) use location::profile_target;
#[cfg(feature = "bundled-runtime")]
pub(in crate::core::app::activity) use location::sessions;
use location::{
    apk_parent, base, folder, index, managed, map_apk, remember, stream_base, validate_admitted,
    versioned_receipt, with_receipt,
};
pub(super) use location::{
    base_file, busy, checked_directory, external_by_name_with_data, from_path,
    has_external_by_name, home, inspect_stored_base, locate, located, path, path_of, receipt, root,
    share, stored_file_and_digest, stored_mapped_with_digest, stored_with_digest,
};
use publication::{Apks, SilentTarget, matches_set, publish_silent, publish_with_options};
pub(crate) use removal::shared_storage;
pub use removal::uninstall;
pub(super) use removal::{forget_storage, storage_root};
#[cfg(test)]
use removal::{remove, storage_of};

const PLACE: &str = "Library/Application Support/Aether/Applications";
/// Work in progress inside the managed folder, never listed as an app.
const INSTALLING: &str = ".install-";
pub(super) const REMOVING: &str = ".remove-";

fn invalid(reason: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        ErrorKind::InvalidData,
        format!("manifesto .aet inválido ou APK alterado: {reason}"),
    )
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
