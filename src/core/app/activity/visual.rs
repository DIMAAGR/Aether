//! A private PackageManager volume per installation or disposable launch.
//! Never discover an environment by scanning unrelated differential runs.
use super::*;
use std::os::fd::AsFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;

mod binding_check;
mod external;
pub use external::bind_installed_worker;
mod container;
pub(super) use container::launcher_name;
pub use container::{
    InstallPreview, container_states, install_confirmed, list_containers, preview_install,
};
mod installation_identity;
mod pending;
mod permission_choices;
pub(super) use installation_identity::NativeFreshSettingsProof;
pub use installation_identity::PendingApp;
pub use pending::{list_pending_apps, verify_pending_app};
pub use permission_choices::{AppPermissions, decide_permissions, list_permissions};

fn named(target: &str) -> Option<AdmittedApp> {
    AdmittedApp::all()
        .find(|app| target == app.package() || target.eq_ignore_ascii_case(app.stem()))
}

fn has_container(app: AdmittedApp) -> io::Result<bool> {
    match container::path(app)?.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

fn selection(target: &str) -> io::Result<Option<AdmittedApp>> {
    if let Some(app) = named(target) {
        return Ok(Some(app));
    }
    let path = Path::new(target);
    if !path.try_exists()? {
        if let Some(app) = container::external_by_name(target)? {
            return Ok(Some(app));
        }
    }
    if path.extension().is_some_and(|ext| ext == "aet") {
        return container::from_path(path).map(Some);
    }
    Ok(None)
}

pub(in crate::core::app) const SOURCE_LIMIT: u64 = crate::android::package::MAX_APK_SIZE;

pub(in crate::core::app) fn read_source(path: &Path) -> io::Result<Vec<u8>> {
    read_bounded(path, SOURCE_LIMIT)
}

fn read_bounded(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !file.metadata()?.is_file() || file.metadata()?.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("esperado arquivo regular até {} MiB", limit / (1024 * 1024)),
        ));
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

fn source(path: &Path) -> io::Result<(AdmittedApp, Vec<u8>)> {
    let bytes = read_source(path)?;
    let app = match AdmittedApp::from_digest(&sha256_hex(&bytes)) {
        Some(app) => app,
        None => external::authenticate(&bytes)?,
    };
    Ok((app, bytes))
}

fn installed(root: &Path, app: AdmittedApp) -> io::Result<PathBuf> {
    let legacy = root.join(format!("installed-{}", app.package()));
    let runtime = container::path(app)?.join("runtime");
    if app.external() || installation(&runtime)? != Installation::Absent {
        container::checked_directory(app)?;
        return Ok(runtime);
    }
    // A test under another HOME never opens the volume of this checkout.
    #[cfg(feature = "counter-audit")]
    if std::env::var_os("AETHER_AUDIT_OWN_VOLUME").is_some() {
        return Ok(runtime);
    }
    if installation(&legacy)? != Installation::Absent {
        return Ok(legacy);
    }
    Ok(runtime)
}

/// Installation state of one admitted app, as `aether list apps` reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installation {
    Container,
    Absent,
    /// A directory without the launcher record: an install never committed.
    Incomplete,
    /// The launcher record is published last, after a committed install.
    Installed,
}

/// Every admitted app, in registry order, with its installation state.
/// Read only: no lock (an open app stays open), no Android, no user data.
pub fn list_apps() -> io::Result<Vec<(AdmittedApp, Installation)>> {
    let root = workspace()?;
    AdmittedApp::all()
        .map(|app| Ok((app, installation(&installed(&root, app)?)?)))
        .collect()
}

fn installation(dir: &Path) -> io::Result<Installation> {
    let absent = |e: &io::Error| e.kind() == io::ErrorKind::NotFound;
    match dir.symlink_metadata() {
        Err(e) if absent(&e) => return Ok(Installation::Absent),
        Err(e) => return Err(e),
        Ok(m) if !m.is_dir() => return Ok(Installation::Incomplete),
        Ok(_) => {}
    }
    match dir.join("launcher-v1").symlink_metadata() {
        Ok(m) if m.is_file() => Ok(Installation::Installed),
        Ok(_) => Ok(Installation::Incomplete),
        Err(e) if absent(&e) => Ok(Installation::Incomplete),
        Err(e) => Err(e),
    }
}

#[test]
fn installation_requires_the_launcher_record_published_last() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("aether-list-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir(&root)?;
    let dir = root.join("installed-x");
    assert_eq!(installation(&dir)?, Installation::Absent);
    fs::create_dir(&dir)?;
    assert_eq!(installation(&dir)?, Installation::Incomplete);
    fs::create_dir(dir.join("launcher-v1"))?;
    assert_eq!(installation(&dir)?, Installation::Incomplete);
    fs::remove_dir(dir.join("launcher-v1"))?;
    std::os::unix::fs::symlink("identity", dir.join("launcher-v1"))?;
    assert_eq!(installation(&dir)?, Installation::Incomplete);
    fs::remove_file(dir.join("launcher-v1"))?;
    fs::write(dir.join("launcher-v1"), b"record")?;
    assert_eq!(installation(&dir)?, Installation::Installed);
    let file = root.join("installed-y");
    fs::write(&file, b"")?;
    assert_eq!(installation(&file)?, Installation::Incomplete);
    fs::remove_dir_all(&root)
}

#[derive(Debug)]
struct Reservation(File);

impl Drop for Reservation {
    fn drop(&mut self) {
        // A transient duplicate (e.g. across process creation) must not
        // extend this CLI lease. The supervisor has its own volume lock.
        crate::platforms::memory::file::unlock(self.0.as_fd());
    }
}

fn reserve(dir: &Path) -> io::Result<Reservation> {
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(dir)?;
    crate::platforms::memory::file::lock_exclusive(file.as_fd()).map_err(|err| {
        if err.kind() == io::ErrorKind::WouldBlock {
            io::Error::new(err.kind(), "aplicativo já aberto neste ambiente")
        } else {
            err
        }
    })?;
    Ok(Reservation(file))
}

fn resolve_locked(
    reservation: &Reservation,
    lease: &volume::Lease,
    app: AdmittedApp,
) -> io::Result<(catalog::Entry, Vec<u8>)> {
    pending::reject_pending(&reservation.0)?;
    let name = format!("{}.apk", app.stem());
    let (bytes, _) =
        private_files::read_object(&reservation.0, name.as_bytes(), SOURCE_LIMIT as usize)?;
    let entry = catalog::Entry::resolve(&reservation.0, &lease.root, app, &bytes)?;
    Ok((entry, bytes))
}

/// Resolve an installed, approved launcher without starting Android or opening CE.
/// No authority to launch, access user data or infer current enabled state.
pub fn resolve_visual(target: &str) -> io::Result<String> {
    let app = selection(target)?.ok_or(io::ErrorKind::InvalidInput)?;
    if has_container(app)? || named(target).is_none() {
        container::admitted_bytes(app)?;
    }
    resolve_installed(app)
}

fn resolve_installed(app: AdmittedApp) -> io::Result<String> {
    let dir = installed(&workspace()?, app)?;
    let reservation = reserve(&dir)?;
    let store = dir.join("volume");
    let lease = volume::Lease::acquire(&reservation.0, false)?;
    lease.binding.checked(&store)?;
    visual_request::verified_code(&lease.root, app)?;
    let (entry, _) = resolve_locked(&reservation, &lease, app)?;
    Ok(format!("{}/{}", app.package(), entry.component))
}

/// What the caller asked of one opening of an installed app.
struct Opening<'a> {
    fresh: Option<volume::SettingsTables>,
    hold: Window<'a>,
    logs: LaunchLogs,
    start: Option<i64>,
    regime: super::Regime,
    /// A disposable opening of an APK file never borrows the choices made for
    /// an installation of the same app.
    disposable: bool,
}

fn open(
    dir: &Path,
    reservation: &Reservation,
    lease: &volume::Lease,
    app: AdmittedApp,
    opening: Opening,
) -> io::Result<bool> {
    let Opening {
        fresh,
        hold,
        logs,
        start,
        regime,
        disposable,
    } = opening;
    let store = dir.join("volume");
    lease.binding.checked(&store)?;
    let client = dir.join(format!("{}.apk", app.stem()));
    let (entry, bytes) = resolve_locked(reservation, lease, app)?;
    if !regime.uses_system_server() {
        let fresh = match fresh {
            Some(tables) => Some(tables),
            None => NativeFreshSettingsProof::reopen(&reservation.0, &lease.root, entry)?
                .map(|proof| lease.native_fresh_settings(&store, &proof))
                .transpose()?,
        };
        return regime::quickcore(
            app,
            &bytes,
            logs,
            regime::Installed {
                fresh,
                lease,
                owner: entry.owner,
                store: &store,
                hold,
                choices: if disposable {
                    Default::default()
                } else {
                    permission_choices::session_choices(app)
                },
            },
        );
    }
    drop(bytes);
    let marks = match start {
        Some(start) => Some((start, uptime_ns()?)),
        None => None,
    };
    session(
        &workspace()?,
        &store,
        &client,
        app.digest(),
        Phase::Preview(
            Some(hold),
            Some(Launch {
                entry,
                marks,
                regime,
            }),
        ),
        logs,
        Some(lease),
    )
}

/// Retention is separate from lifecycle supervision and admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchLogs {
    Off,
    Terminal,
    TerminalOnly { err: bool, warn: bool, policy: bool },
    Only { err: bool, warn: bool, policy: bool },
    Full,
}

pub fn launch_visual(target: &str, hold: u16) -> io::Result<bool> {
    launch_visual_with_logs(target, hold, LaunchLogs::Off, super::Regime::default())
}
pub fn launch_visual_with_logs(
    target: &str,
    hold: u16,
    logs: LaunchLogs,
    regime: super::Regime,
) -> io::Result<bool> {
    launch(target, Window::Interactive(hold), logs, regime)
}

pub(super) fn launch(
    target: &str,
    hold: Window<'_>,
    logs: LaunchLogs,
    regime: super::Regime,
) -> io::Result<bool> {
    match regime {
        Regime::SystemServer => {}
        Regime::Hybrid => eprintln!(
            "hybrid experimental · núcleo SystemServer, relógio do macOS, sem novas transferências G11"
        ),
        Regime::QuickCore => {
            eprintln!("quickcore experimental · sem SystemServer, inicialização parcial")
        }
    }
    let start = (logs == LaunchLogs::Full).then(uptime_ns).transpose()?;
    if matches!(hold, Window::Interactive(301..)) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if let Some(app) = selection(target)? {
        external::check_regime(app, regime)?;
        let root = workspace()?;
        let dir = installed(&root, app)?;
        if installation(&dir)? == Installation::Absent {
            let bytes = container::admitted_bytes(app).map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => io::Error::new(
                    e.kind(),
                    format!(
                        "{} não instalado. Use aether install <caminho.apk>",
                        app.package()
                    ),
                ),
                _ => e,
            })?;
            if !prepare_runtime(app, bytes, logs, regime)? {
                return Ok(false);
            }
        } else if named(target).is_none() || has_container(app)? {
            container::admitted_bytes(app)?;
        }
        let reservation = reserve(&dir)?;
        let lease = volume::Lease::acquire(&reservation.0, false)?;
        let opening = Opening {
            fresh: None,
            hold,
            logs,
            start,
            regime,
            disposable: false,
        };
        return open(&dir, &reservation, &lease, app, opening);
    }
    create(Path::new(target), Some(hold), logs, regime)
}

/// Registry lookup only. Absence is not a rejection by the stopped installer.
pub fn check_visual_source(path: &Path) -> io::Result<&'static str> {
    let bytes = read_source(path)?;
    AdmittedApp::from_digest(&sha256_hex(&bytes))
        .map(AdmittedApp::package)
        .ok_or_else(|| io::Error::new(
            io::ErrorKind::InvalidInput,
            "APK sem linha revisada no registro de admissão (AET-062). --check consulta apenas o registro de execução. Use aether install --preflight <apk> para autenticar o perfil e aether install <apk> para tentar a instalação inativa, sem concessão de execução.",
        ))
}

pub fn install_visual(path: &Path) -> io::Result<bool> {
    container::install(path, None)
}

/// Explicit laboratory operation for the stopped Android volume controls.
/// This lab path is independent of the desktop launcher.
pub fn prepare_stopped(path: &Path) -> io::Result<bool> {
    let bytes = read_source(path)?;
    pending::install(&bytes)
}

/// Prepare native package state for either a disposable launch or a new
/// permanent QuickCore volume. Only the latter records the Settings origin.
fn provision_quickcore(
    root: &Path,
    store: &Path,
    lease: &volume::Lease,
    app: AdmittedApp,
    bytes: &[u8],
    logs: LaunchLogs,
) -> io::Result<volume::SettingsTables> {
    use crate::android::package;
    let inventory = package::inspect(bytes).map_err(io::Error::other)?;
    // The same pinned image proves the absent libraries and seals the state.
    let system = system_profile::installation_image()?;
    let libraries = system_profile::resolve_optional_libraries(&inventory.manifest, &system)?;
    let staged = package_cache::stage_code(lease, store, app, &inventory, bytes, libraries)?;
    provision_native(root, store, lease, app.into(), staged, logs, &system)
}

fn provision_native(
    root: &Path,
    store: &Path,
    lease: &volume::Lease,
    app: package_cache::PackageIdentity<'_>,
    staged: (
        crate::android::package::settings::initial::Application<'_>,
        i64,
    ),
    logs: LaunchLogs,
    system: &[crate::android::package::settings::ImageApk],
) -> io::Result<volume::SettingsTables> {
    use crate::android::package::settings::initial::Product;
    let (application, modified) = staged;
    if system
        .iter()
        .any(|p| p.name().eq_ignore_ascii_case(app.package))
    {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "pacote da imagem de plataforma",
        ));
    }
    let product = Product {
        system,
        profile: system_profile::packages().ok_or(io::ErrorKind::InvalidData)?,
        rules: system_profile::platform_rules(false)?,
    };
    let (dest, _) = session_path(root)?;
    let scratch = if logs == LaunchLogs::Full {
        println!("evidência de instalação {}", dest.display());
        None
    } else {
        Some(diagnostics::Scratch::new(&dest)?)
    };
    let work = scratch
        .as_ref()
        .map_or(dest.as_path(), |(s, _)| s.work.as_path());
    let result = (|| {
        snapshot::create(work, snapshot::Role::System)?;
        if application
            .inventory()
            .manifest
            .has_requested_java_libraries()
        {
            let session = package_cache::directory(&work.join("session"))?;
            system_profile::check_library_config(&session)?;
        }
        let properties = boot_files::install_properties(work)?;
        let (s, ns) = process::clock_time(process::Clock::Realtime)?;
        let files = product.files(
            application,
            modified,
            regime::clock_millis(s, ns)?,
            role_apex::active_names(),
            |name| properties.checked_value(name),
            |requests| lease.initial_data(store, work, requests),
        )?;
        diagnostics::check_installation(work)?;
        package_cache::publish_checked(lease, store, app, &files)?;
        Ok::<_, io::Error>(volume::SettingsTables::fresh())
    })();
    if let Some((scratch, mut host)) = scratch {
        if let Err(e) = &result {
            writeln!(host, "quickcore · instalação: {e}")?;
        }
        scratch.finish(&dest, logs, result.is_ok())?;
    }
    result.map_err(|e| io::Error::new(e.kind(), format!("quickcore · instalação: {e}")))
}

fn create(
    path: &Path,
    temporary: Option<Window<'_>>,
    logs: LaunchLogs,
    regime: super::Regime,
) -> io::Result<bool> {
    let (app, bytes) = source(path)?;
    external::check_regime(app, regime)?;
    let root = workspace()?;
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    let dir = root.join(format!("temporary-{:032x}", u128::from_ne_bytes(nonce)));
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let reservation = reserve(&dir)?;
    let result = create_admitted(app, bytes, temporary, logs, regime, &dir, &reservation);
    pending::remove_staging(
        &package_cache::directory(&root)?,
        dir.file_name().unwrap().as_encoded_bytes(),
        &reservation.0,
    )?;
    result
}

// New durable volumes only become visible once all receipts are sealed.
// Concurrent creators cannot replace a volume or expose half-built state.
fn prepare_runtime(
    app: AdmittedApp,
    bytes: Vec<u8>,
    logs: LaunchLogs,
    regime: Regime,
) -> io::Result<bool> {
    let parent = container::checked_directory(app)?;
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    let name = format!(".prepare-{:032x}", u128::from_ne_bytes(nonce));
    let dir = container::path(app)?.join(&name);
    private_files::make_directory(&parent, name.as_bytes())?;
    let reservation = reserve(&dir)?;
    let pinned = &reservation.0;
    let result = (|| {
        if !create_admitted(app, bytes, None, logs, regime, &dir, &reservation)? {
            return Ok(false);
        }
        let current = private_files::open_directory(&parent, name.as_bytes())?;
        if !pending::same_directory(&pinned.metadata()?, &current.metadata()?) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        pinned.sync_all()?;
        private_files::rename(&parent, name.as_bytes(), &parent, b"runtime", false)?;
        Ok(true)
    })();
    if !matches!(result, Ok(true)) {
        pending::remove_staging(&parent, name.as_bytes(), pinned)?;
    } else {
        parent.sync_all()?;
    }
    result
}

fn create_admitted(
    app: AdmittedApp,
    bytes: Vec<u8>,
    temporary: Option<Window<'_>>,
    logs: LaunchLogs,
    regime: super::Regime,
    dir: &Path,
    reservation: &Reservation,
) -> io::Result<bool> {
    let root = workspace()?;
    let pinned = &reservation.0;
    let filename = format!("{}.apk", app.stem());
    private_files::publish(pinned, filename.as_bytes(), &bytes, false)?;
    let store = dir.join("volume");
    let lease = volume::Lease::acquire(pinned, true)?;
    let fresh = if regime.uses_system_server() {
        if !provision(
            &root,
            &store,
            &dir.join(filename),
            app.digest(),
            logs,
            Some(&lease),
        )? {
            return Ok(false);
        }
        None
    } else {
        Some(provision_quickcore(
            &root, &store, &lease, app, &bytes, logs,
        )?)
    };
    let volume = lease.binding.checked(&store)?;
    visual_request::verified_code(&volume, app)?;
    let owner = identity(&volume)?;
    private_files::publish(pinned, b"identity", &owner, false)?;
    let entry = catalog::Entry::resolve(pinned, &volume, app, &bytes)?;
    if temporary.is_none() && fresh.is_some() {
        NativeFreshSettingsProof::publish(pinned, &volume, entry)?;
    }
    if let Some(hold) = temporary {
        let opening = Opening {
            fresh,
            hold,
            logs,
            start: None,
            regime,
            disposable: true,
        };
        open(dir, reservation, &lease, app, opening)
    } else {
        if logs == LaunchLogs::Full {
            println!("{} · volume de execução preparado", app.package());
        }
        Ok(true)
    }
}

#[test]
fn aliases_are_explicit_and_paths_are_never_aliases() {
    for app in AdmittedApp::all() {
        assert_eq!(named(app.package()), Some(app));
        assert_eq!(named(&app.stem().to_uppercase()), Some(app));
        assert_eq!(named(&format!("./{}", app.stem())), None);
        assert_eq!(named(&format!("{}.apk", app.stem())), None);
    }
}

#[test]
fn reservation_is_released_on_drop() -> io::Result<()> {
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    let dir = std::env::temp_dir().join(format!("aether-lock-{:032x}", u128::from_ne_bytes(nonce)));
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let first = reserve(&dir)?;
    assert_eq!(reserve(&dir).unwrap_err().kind(), io::ErrorKind::WouldBlock);
    let duplicate = first.0.try_clone()?;
    drop(first);
    drop(reserve(&dir)?);
    drop(duplicate);
    fs::remove_dir(dir)
}

#[test]
#[ignore = "requires local admitted visual installations and exclusive leases"]
fn sealed_app_data_matches_the_installed_directories() -> io::Result<()> {
    let root = workspace()?;
    let mut count = 0;
    for (app, state) in list_apps()? {
        if !matches!(state, Installation::Installed) {
            continue;
        }
        let dir = installed(&root, app)?;
        let reservation = reserve(&dir)?;
        let lease = volume::Lease::acquire(&reservation.0, false)?;
        lease.binding.checked(&dir.join("volume"))?;
        let (entry, _) = resolve_locked(&reservation, &lease, app)?;
        let code = visual_request::InstalledCode::acquire(&lease.root, app)?;
        let sealed = package_cache::installed_state(&lease.root, entry.owner, app)?;
        code.check_path(&lease.root, &sealed.package.code_path)?;
        let (ce, de) = code.direct_roots(&lease.root)?;
        assert_eq!(sealed.data, Some([ce, de]), "{}", app.package());
        count += 1;
    }
    assert!(count > 0);
    eprintln!("checked {count} installations");
    Ok(())
}
