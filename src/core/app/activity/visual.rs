//! A private PackageManager volume per installation or disposable launch.
//! Never discover an environment by scanning unrelated differential runs.
use super::*;
use crate::android::package::settings::initial::{Application, ImageApk, Product, SplitCode};
use crate::android::package::{self, signature};
use crate::core::app::policy::{self, Mode, Operation, Origin, Place, Signature};
use crate::platforms::session_control::{self, Request, SessionControl};
use crate::platforms::stages::{self, timed};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;
use std::rc::Rc;

#[cfg(feature = "telemetry")]
pub(super) mod profiling;
#[cfg(feature = "telemetry")]
pub(super) mod next_profile;
mod administration;
pub use administration::{
    InstalledApp, Usage, environment_usage, installed_app, installed_apps, reset_app,
};
mod binding_check;
mod external;
pub use external::bind_installed_worker;
mod container;
#[cfg(feature = "bundled-runtime")]
pub(super) use container::sessions;
pub use container::{
    InstallOptions, InstallPreview, container_states, has_app, install_confirmed,
    install_with_options, list_containers, preview_install, uninstall,
};
pub(super) use container::{install_source, launcher_name, shared_storage};
mod environment;
pub use environment::{Environment, environments, reset_environment};
mod installation_identity;
pub(super) mod neighbors;
mod pending;
mod permission_choices;
mod splits;
mod update;
mod window_size;
pub(super) use window_size::{keep as keep_window_size, kept as kept_window_size};
pub use window_size::{reset_window_size, window_size};
pub(super) use installation_identity::NativeFreshSettingsProof;
pub use installation_identity::PendingApp;
pub use neighbors::open_in_background;
pub use pending::{list_pending_apps, verify_pending_app};
pub use permission_choices::{
    AppPermissions, decide_permissions, list_permissions, list_permissions_for,
};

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

fn has_selection(target: &str) -> io::Result<bool> {
    if named(target).is_some() {
        return Ok(true);
    }
    let path = Path::new(target);
    if !path.try_exists()? && container::has_external_by_name(target)? {
        return Ok(true);
    }
    Ok(path.extension().is_some_and(|ext| ext == "aet"))
}

enum ApkBytes {
    Owned(Vec<u8>),
    Mapped(crate::platforms::memory::file::ReadOnlyMap),
}

impl std::ops::Deref for ApkBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Self::Owned(bytes) => bytes,
            Self::Mapped(map) => map,
        }
    }
}

fn selection_with_data(
    target: &str,
) -> io::Result<Option<(AdmittedApp, Option<(ApkBytes, package::Outline)>)>> {
    if let Some(app) = named(target) {
        return Ok(Some((app, None)));
    }
    let path = Path::new(target);
    if !path.try_exists()? {
        if let Some((app, map, inventory)) = container::external_by_name_with_data(target)? {
            return Ok(Some((app, Some((ApkBytes::Mapped(map), inventory)))));
        }
    }
    if path.extension().is_some_and(|ext| ext == "aet") {
        return container::from_path(path).map(|app| Some((app, None)));
    }
    Ok(None)
}

fn selection(target: &str) -> io::Result<Option<AdmittedApp>> {
    selection_with_data(target).map(|opt| opt.map(|(app, _)| app))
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
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > limit {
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

fn admitted(bytes: &[u8]) -> io::Result<AdmittedApp> {
    let digest = sha256_hex(bytes);
    match AdmittedApp::from_digest(&digest) {
        Some(app) => Ok(app),
        None => external::authenticate_with_digest(bytes, &digest),
    }
}

fn installed(app: AdmittedApp) -> io::Result<PathBuf> {
    // Resolve the bundle root at entry, but name a laboratory installation
    // only when the container and the audit guard allow that fallback.
    let legacy_root = laboratory();
    let place = container::path(app)?;
    let runtime = place.join("runtime");
    if app.external() || installation(&runtime)? != Installation::Absent || kept(&place)? {
        container::checked_directory(app)?;
        return Ok(runtime);
    }
    // A test under another HOME never opens the volume of this checkout.
    #[cfg(feature = "counter-audit")]
    if std::env::var_os("AETHER_AUDIT_OWN_VOLUME").is_some() {
        return Ok(runtime);
    }
    let legacy = legacy_root.join(format!("installed-{}", app.package()));
    if installation(&legacy)? != Installation::Absent {
        return Ok(legacy);
    }
    Ok(runtime)
}

/// The data of the app outlives `runtime`, which is rebuilt from the APK.
/// Containers prepared before AET-076 keep both in `runtime`.
fn kept(place: &Path) -> io::Result<bool> {
    match place.join("data/volume").symlink_metadata() {
        Ok(m) => Ok(m.is_dir()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// The exclusive use of one prepared app: the directory of its receipts and
/// the one that keeps the volume, which are the same outside a container.
struct Room {
    lease: volume::Lease,
    // Only split installations keep settings under a different parent.
    // Otherwise reservation already pins the directory for the whole room.
    separate_parent: Option<File>,
    store: PathBuf,
    dir: PathBuf,
    // Shared with the caller that deletes a disposable room afterwards.
    reservation: Rc<Reservation>,
}

impl Room {
    fn open(dir: &Path) -> io::Result<Self> {
        let reservation = reserve(dir)?;
        let (lease, separate_parent, store) =
            match private_files::open_directory(&reservation.0, b"volume") {
                Ok(root) => (volume::Lease::existing(root)?, None, dir.join("volume")),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    let path = dir
                        .parent()
                        .ok_or(io::ErrorKind::InvalidInput)?
                        .join("data");
                    let parent = package_cache::directory(&path)?;
                    let lease = volume::Lease::acquire(&parent, false)?;
                    (lease, Some(parent), path.join("volume"))
                }
                Err(error) => return Err(error),
            };
        lease.binding.checked(&store)?;
        Ok(Self {
            lease,
            separate_parent,
            store,
            dir: dir.to_owned(),
            reservation: Rc::new(reservation),
        })
    }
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
    AdmittedApp::all()
        .map(|app| Ok((app, installation(&installed(app)?)?)))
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

/// Like `installation`, where the record of another version is not one.
fn installation_of(app: AdmittedApp, dir: &Path) -> io::Result<Installation> {
    let state = installation(dir)?;
    if state == Installation::Installed && app.external() && !catalog::names(dir, app)? {
        return Ok(Installation::Incomplete);
    }
    Ok(state)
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

/// The lease of this CLI on a volume. The supervisor has its own lock.
use private_files::Held as Reservation;

/// Whether a WebView is installed. The session checks its code before use.
pub(super) fn web_installed() -> bool {
    container::base_file(crate::android::web::provider::PACKAGE).is_ok()
}

fn reserve(dir: &Path) -> io::Result<Reservation> {
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(dir)?;
    Reservation::exclusive(file).map_err(|err| {
        if err.kind() == io::ErrorKind::WouldBlock {
            io::Error::new(err.kind(), "aplicativo já aberto neste ambiente")
        } else {
            err
        }
    })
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

/// Resolves `runtime/<stem>.apk` while avoiding a second full heap allocation
/// when the caller already holds verified bytes matching `app.digest()`.
fn resolve_locked_with_preverified(
    reservation: &Reservation,
    lease: &volume::Lease,
    app: AdmittedApp,
    preverified: Option<(ApkBytes, package::Outline)>,
) -> io::Result<(catalog::Entry, ApkBytes, Option<package::Outline>)> {
    if let Some((bytes, inventory)) = preverified {
        pending::reject_pending(&reservation.0)?;
        let name = format!("{}.apk", app.stem());
        let file = private_files::open(&reservation.0, name.as_bytes(), true, false, false)?;
        let before = file.metadata()?;
        if !before.is_file() || before.mode() & 0o7777 != 0o600 || before.nlink() != 1 || before.len() > SOURCE_LIMIT {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let digest =
            crate::shared::algorithms::digest::sha256_stream_hex(&file, SOURCE_LIMIT)?;
        private_files::same_version(&before, &file.metadata()?)?;
        // The borrowed bytes cost no copy. The catalog inspects them only
        // during migration. Retrying on NotFound repeated the owner checks
        // and could switch to a different view between the two reads.
        let entry = catalog::Entry::resolve_with_digest(
            &reservation.0, &lease.root, app, &digest, &bytes,
        )?;
        return Ok((entry, bytes, Some(inventory)));
    }
    let (entry, bytes) = resolve_locked(reservation, lease, app)?;
    Ok((entry, ApkBytes::Owned(bytes), None))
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
    let dir = installed(app)?;
    let room = Room::open(&dir)?;
    visual_request::verified_code(&room.lease.root, app)?;
    let (entry, _) = resolve_locked(&room.reservation, &room.lease, app)?;
    Ok(format!("{}/{}", app.package(), entry.component))
}

/// What the caller asked of one opening of an installed app.
#[derive(Clone, Copy)]
struct Opening<'a> {
    hold: Window<'a>,
    logs: LaunchLogs,
    start: Option<i64>,
    regime: super::Regime,
    /// The volume of the installed app, not of an environment.
    container: bool,
}

fn open(
    room: &Room,
    app: AdmittedApp,
    fresh: Option<volume::SettingsTables>,
    opening: Opening,
) -> io::Result<bool> {
    open_with_preverified(
        room, app, fresh, None, opening,
        #[cfg(feature = "telemetry")]
        None,
    )
}

fn open_with_preverified(
    room: &Room,
    app: AdmittedApp,
    fresh: Option<volume::SettingsTables>,
    preverified: Option<(ApkBytes, package::Outline)>,
    opening: Opening,
    #[cfg(feature = "telemetry")] request: Option<next_profile::Request<'_>>,
) -> io::Result<bool> {
    let Opening {
        hold,
        logs,
        start,
        regime,
        container,
    } = opening;
    let Room {
        lease,
        separate_parent,
        store,
        dir,
        reservation,
    } = room;
    let keep = separate_parent.as_ref().unwrap_or(&reservation.0);
    lease.binding.checked(store)?;
    let client = dir.join(format!("{}.apk", app.stem()));
    let (entry, bytes, inventory) =
        timed("launch.resolve", || {
            resolve_locked_with_preverified(reservation, lease, app, preverified)
        })?;
    let dispatch = |#[cfg(feature = "telemetry")] generation: Option<[u8; 16]>| {
        if !regime.uses_system_server() {
            let fresh = match fresh {
                Some(tables) => Some(tables),
                None => NativeFreshSettingsProof::reopen(keep, &lease.root, entry)?
                    .map(|proof| lease.native_fresh_settings(store, &proof))
                    .transpose()?,
            };
            return regime::quickcore(
                app,
                bytes,
                inventory,
                logs,
                regime::Installed {
                    #[cfg(feature = "telemetry")]
                    generation,
                    fresh,
                    lease,
                    owner: entry.owner,
                    store,
                    hold,
                    choices: if container {
                        permission_choices::session_choices(app)
                    } else {
                        Default::default()
                    },
                    control: match hold {
                        Window::Background => SessionControl::open_background(&reservation.0)?,
                        _ => SessionControl::open(&reservation.0)?,
                    },
                    directory: &reservation.0,
                    container,
                },
            );
        }
        drop(bytes);
        android_state(&user_directory(&lease.root)?)?;
        let marks = match start {
            Some(start) => Some((start, uptime_ns()?)),
            None => None,
        };
        session(
            &workspace()?,
            store,
            &client,
            app.digest(),
            Phase::Preview(
                Some(hold),
                Some(Launch {
                    #[cfg(feature = "telemetry")]
                    generation,
                    entry,
                    marks,
                    regime,
                }),
            ),
            logs,
            Some(lease),
        )
    };
    #[cfg(feature = "telemetry")]
    match request {
        Some(next_profile::Request::Direct(ticket, directory)) => {
            return ticket.admitted(room, entry, directory, |id| dispatch(Some(id)));
        }
        Some(next_profile::Request::Next(directory)) => {
            return next_profile::open(room, entry, directory, dispatch);
        }
        None => {}
    }
    dispatch(
        #[cfg(feature = "telemetry")]
        None,
    )
}

/// QuickCore prepares a volume without the settings only SystemServer writes.
/// Refuse it here, before any process, and leave the data as it is.
fn android_state(user: &File) -> io::Result<()> {
    match private_files::read_object(user, b"settings_system.xml", 1 << 20) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "os dados deste app foram preparados pelo QuickCore. Abra com --regime quickcore, ou use --ephemeral para testar outro regime",
        )),
        other => other.map(drop),
    }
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
    let environment = Environment::implied(target)?;
    launch_in(target, environment, false, hold, logs, regime)
}

/// `automation`: a script asks, under the declaration of this user.
pub fn launch_in(
    target: &str,
    environment: Environment<'_>,
    automation: bool,
    hold: u16,
    logs: LaunchLogs,
    regime: super::Regime,
) -> io::Result<bool> {
    let mode = environment.mode(automation);
    let hold = Window::Interactive(hold);
    launch(target, environment, mode, hold, logs, regime)
}

pub(super) fn launch(
    target: &str,
    environment: Environment<'_>,
    mode: Mode,
    hold: Window<'_>,
    logs: LaunchLogs,
    regime: super::Regime,
) -> io::Result<bool> {
    launch_request(
        target, environment, mode, hold, logs, regime,
        #[cfg(feature = "telemetry")]
        None,
    )
}

fn launch_request(
    target: &str,
    environment: Environment<'_>,
    mode: Mode,
    hold: Window<'_>,
    logs: LaunchLogs,
    regime: super::Regime,
    #[cfg(feature = "telemetry")] profile: Option<&profiling::Ticket>,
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
    if logs == LaunchLogs::Full {
        stages::enable();
    }
    if matches!(hold, Window::Interactive(301..)) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let opening = Opening {
        hold,
        logs,
        start,
        regime,
        container: environment == Environment::Installed,
    };
    let result = if opening.container {
        // The volume check repeats this with the facts of the APK.
        policy::decide(&policy::Request {
            mode,
            origin: Origin::Registered,
            signature: Signature::Verified,
            debuggable: false,
            operation: Operation::Run,
            place: Place::Container,
            declared: false,
        })?;
        launch_installed(
            target, opening,
            #[cfg(feature = "telemetry")]
            profile,
        )
    } else {
        environment::recover(&workspace()?);
        let (app, bytes) = subject(target, environment, mode)?;
        external::check_regime(app, regime)?;
        return match environment {
            Environment::Named(name) => launch_named(app, bytes, name, opening),
            _ => create(app, bytes, opening),
        };
    };
    environment::recover(&workspace()?);
    result
}

/// The app and the bytes to open outside the installation, an APK file or
/// what is already installed, once the policy has allowed it.
fn subject(
    target: &str,
    environment: Environment<'_>,
    mode: Mode,
) -> io::Result<(AdmittedApp, Vec<u8>)> {
    let (app, bytes) = match selection(target)? {
        Some(app) => (Ok(app), container::admitted_bytes(app)?),
        None => {
            let bytes = read_source(Path::new(target))?;
            (admitted(&bytes), bytes)
        }
    };
    authorize(&app, &bytes, Operation::Run, environment, mode)?;
    Ok((app?, bytes))
}

/// Gathers the facts about these bytes and asks the policy. The reason they
/// did not enter the profile goes along with the refusal.
fn authorize(
    app: &io::Result<AdmittedApp>,
    bytes: &[u8],
    operation: Operation,
    environment: Environment<'_>,
    mode: Mode,
) -> io::Result<()> {
    let signature = match app {
        Ok(_) => Signature::Verified,
        Err(_) => match signature::verify_for_storage(bytes) {
            Ok(Some(_)) => Signature::Verified,
            Ok(None) => Signature::Legacy,
            Err(signature::SignatureError::Rejected(_)) => Signature::Invalid,
            Err(error) => return Err(io::Error::other(error)),
        },
    };
    let (name, place) = match environment {
        Environment::Installed => (None, Place::Container),
        Environment::Named(name) => (Some(name), Place::Named),
        Environment::Disposable => (None, Place::Disposable),
    };
    let declared = match app {
        Ok(app) if mode == Mode::Automation => {
            environment::declaration()?.automation(name, app.signer())
        }
        _ => false,
    };
    // Bytes nobody signed say nothing about the build.
    let debuggable = signature != Signature::Invalid && {
        let inventory = package::inspect(bytes).map_err(io::Error::other)?;
        package::app_info::debuggable(&inventory.manifest)?
    };
    let decision = policy::decide(&policy::Request {
        mode,
        origin: origin(app.as_ref().ok()),
        signature,
        debuggable,
        operation,
        place,
        declared,
    });
    decision.map_err(|denial| match app {
        Err(cause) if operation != Operation::Install => io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{denial} ({cause})"),
        ),
        _ => denial.into(),
    })
}

/// The answer of the policy for an APK file. Nothing is written or started.
/// `tool` is the SHA-256 of the key a debugging tool presents.
pub fn review(
    path: &Path,
    operation: &str,
    environment: Environment<'_>,
    automation: bool,
    tool: Option<&str>,
) -> io::Result<()> {
    let operation = match operation {
        "install" => Operation::Install,
        "run" => Operation::Run,
        "debug" => Operation::Debug {
            authorized: match (environment, tool) {
                (Environment::Named(name), Some(key)) => {
                    environment::declaration()?.tool(name, key)
                }
                _ => false,
            },
        },
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let bytes = read_source(path)?;
    let app = admitted(&bytes);
    authorize(
        &app,
        &bytes,
        operation,
        environment,
        environment.mode(automation),
    )
}

fn origin(app: Option<&AdmittedApp>) -> Origin {
    match app {
        None => Origin::Unadmitted,
        Some(app) if app.external() => Origin::External,
        Some(_) => Origin::Registered,
    }
}

/// Every opening of the installed app decides again, from its own bytes.
pub(super) fn authorize_installed(
    app: AdmittedApp,
    manifest: &package::Manifest,
) -> io::Result<()> {
    policy::decide(&policy::Request {
        mode: Mode::Consumer,
        origin: origin(Some(&app)),
        signature: Signature::Verified,
        debuggable: package::app_info::debuggable(manifest)?,
        operation: Operation::Run,
        place: Place::Container,
        declared: false,
    })?;
    Ok(())
}

fn launch_named(
    app: AdmittedApp,
    bytes: Vec<u8>,
    name: &str,
    opening: Opening<'_>,
) -> io::Result<bool> {
    let place = environment::Area::open(name, app, true)?;
    let dir = place.path.join("runtime");
    let Opening { logs, regime, .. } = opening;
    if installation(&dir)? == Installation::Installed {
        // The runtime owns its installed copy. Only prepare needs the
        // caller's bytes, which can be as large as the admitted APK limit.
        drop(bytes);
        place.check(app)?;
    } else if !prepare(app, bytes, logs, regime, &place.parent, &place.path)? {
        return Ok(false);
    }
    open(&Room::open(&dir)?, app, None, opening)
}

/// Opens an installed app, or brings forward the window it already has.
pub fn open_or_show(
    target: &str,
    hold: u16,
    logs: LaunchLogs,
    regime: super::Regime,
) -> io::Result<bool> {
    let app = selection(target)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "aplicativo não instalado"))?;
    let shown = || -> io::Result<bool> {
        let dir = installed(app)?;
        match package_cache::directory(&dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            other => session_control::ask(&other?, Request::Show),
        }
    };
    if shown()? {
        return Ok(true);
    }
    match launch_in(target, Environment::Installed, false, hold, logs, regime) {
        // Another opening won. It listens once its own checks are over.
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
            let limit = std::time::Instant::now() + Duration::from_secs(10);
            while std::time::Instant::now() < limit {
                if shown()? {
                    return Ok(true);
                }
                // Or it was opening without a window, for another app.
                if end_background(&installed(app)?)? {
                    return launch_in(target, Environment::Installed, false, hold, logs, regime);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e)
        }
        other => other,
    }
}

/// Asks the open session of an app to close and waits until it has given its
/// data back. The user of the app sees an ordinary close.
pub fn stop(target: &str, environment: Option<&str>) -> io::Result<()> {
    let app = selection(target)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "informe um aplicativo instalado"));
    let (dir, _place) = match environment {
        None => (installed(app?)?, None),
        Some(name) => {
            let app = match app {
                Ok(app) => app,
                Err(_) => admitted(&read_source(Path::new(target))?)?,
            };
            let place = environment::Area::open(name, app, false)?;
            (place.path.join("runtime"), Some(place))
        }
    };
    let closed = || io::Error::new(io::ErrorKind::NotConnected, "o aplicativo não está aberto");
    let directory = package_cache::directory(&dir).map_err(|_| closed())?;
    if !session_control::ask(&directory, Request::Close)?
        && !session_control::end_background(&directory)?
    {
        return Err(closed());
    }
    wait_closed(&dir)
}

/// Ends the session that another app opened without a window. The one that
/// takes its place serves the same apps.
fn end_background(dir: &Path) -> io::Result<bool> {
    let directory = match package_cache::directory(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        other => other?,
    };
    let ending = session_control::end_background(&directory)?;
    if ending {
        wait_closed(dir)?;
    }
    Ok(ending)
}

fn wait_closed(dir: &Path) -> io::Result<()> {
    // The window and the app have 10 and 12 seconds to leave.
    let limit = std::time::Instant::now() + Duration::from_secs(40);
    loop {
        match Room::open(dir).map(drop) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if std::time::Instant::now() > limit {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "o aplicativo não encerrou a tempo",
                    ));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            other => return other,
        }
    }
}

/// A direct request owns this call. Existing-window Show, measurements,
/// background services and logged launches leave a one-shot request alone.
#[cfg(feature = "telemetry")]
fn profile_request<'a>(
    opening: &Opening<'_>,
    shared: Option<&'a private_files::Held>,
    direct: Option<&'a profiling::Ticket>,
) -> io::Result<Option<next_profile::Request<'a>>> {
    use next_profile::Request;
    if let Some(ticket) = direct {
        let held = shared.ok_or(io::ErrorKind::NotFound)?;
        return Ok(Some(Request::Direct(ticket, &held.0)));
    }
    if opening.container
        && matches!(opening.hold, Window::Interactive(_))
        && matches!(opening.logs, LaunchLogs::Off)
    {
        return Ok(shared.map(|held| Request::Next(&held.0)));
    }
    Ok(None)
}

fn launch_installed(
    target: &str,
    opening: Opening<'_>,
    #[cfg(feature = "telemetry")] profile: Option<&profiling::Ticket>,
) -> io::Result<bool> {
    let Opening {
        hold, logs, regime, ..
    } = opening;
    let (app, preverified) = timed("launch.select", || selection_with_data(target))?.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "aplicativo não instalado e nenhum APK com esse nome",
        )
    })?;
    external::check_regime(app, regime)?;
    let shared = has_container(app)?
        .then(|| container::share(app))
        .transpose()?;
    #[cfg(feature = "telemetry")]
    let request = profile_request(&opening, shared.as_ref(), profile)?;
    let dir = installed(app)?;
    if hold != Window::Background {
        end_background(&dir)?;
    }
    let state = installation_of(app, &dir)?;
    let rebuild = state != Installation::Installed && kept(&container::path(app)?)?;
    let preverified = if state == Installation::Absent || rebuild {
        let bytes = match preverified {
            Some((bytes, _)) => bytes.to_vec(),
            None => container::admitted_bytes(app).map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => io::Error::new(
                    e.kind(),
                    format!(
                        "{} não instalado. Use aether install <caminho.apk>",
                        app.package()
                    ),
                ),
                _ => e,
            })?,
        };
        if !prepare_installed(app, bytes, logs, regime)? {
            return Ok(false);
        }
        None
    } else {
        if preverified.is_none() && (named(target).is_none() || has_container(app)?) {
            timed("launch.verify_admitted", || container::verify_admitted(app))?;
        }
        preverified
    };
    if let Some(container) = &shared {
        administration::opened(&container.0);
    }
    let room = timed("launch.room", || Room::open(&dir))?;
    open_with_preverified(
        &room, app, None, preverified, opening,
        #[cfg(feature = "telemetry")]
        request,
    )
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
    container::install_with_options(path, container::InstallOptions::default())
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
    with_code(app, bytes, |application, system| {
        // Only an environment gets here with a debug build: see the policy.
        let identity = package_cache::PackageIdentity {
            debuggable: package::app_info::debuggable(&application.inventory().manifest)?,
            ..app.into()
        };
        let staged = package_cache::stage_code(lease, store, app, application)?;
        provision_native(root, store, lease, identity, staged, logs, system)
    })
}

/// The code of an app, all its APKs together, with the image it is for.
fn with_code<T>(
    app: AdmittedApp,
    bytes: &[u8],
    use_it: impl FnOnce(Application<'_>, &[ImageApk]) -> io::Result<T>,
) -> io::Result<T> {
    let inventory = package::inspect(bytes).map_err(io::Error::other)?;
    // The same pinned image proves the absent libraries and seals the state.
    let system = system_profile::installation_image()?;
    let libraries = system_profile::resolve_optional_libraries(&inventory.manifest, &system)?;
    let parts = splits::of(app)?;
    let parts: Vec<_> = (parts.iter())
        .map(|part| SplitCode {
            split: part.split,
            bytes: &part.bytes,
            native: &part.native,
        })
        .collect();
    let application = Application::new(&inventory, bytes, libraries)?.with_splits(&parts)?;
    use_it(application, &system)
}

/// What the writer of the package records needs.
struct Ready<'a> {
    product: Product<'a>,
    now_ms: i64,
    properties: &'a crate::android::properties::PropertyReader,
    work: &'a Path,
}

fn provision_native(
    root: &Path,
    store: &Path,
    lease: &volume::Lease,
    app: package_cache::PackageIdentity<'_>,
    (application, modified): (Application<'_>, i64),
    logs: LaunchLogs,
    system: &[ImageApk],
) -> io::Result<volume::SettingsTables> {
    let manifest = &application.inventory().manifest;
    with_product(root, manifest, logs, system, |ready| {
        let files = ready.product.files(
            application,
            modified,
            ready.now_ms,
            role_apex::active_names(),
            |name| ready.properties.checked_value(name),
            |requests| lease.initial_data(store, ready.work, requests),
        )?;
        diagnostics::check_installation(ready.work)?;
        package_cache::publish_checked(lease, store, app, &files)?;
        Ok(volume::SettingsTables::fresh())
    })
}

fn with_product<T>(
    root: &Path,
    manifest: &package::Manifest,
    logs: LaunchLogs,
    system: &[ImageApk],
    write: impl FnOnce(Ready<'_>) -> io::Result<T>,
) -> io::Result<T> {
    if (system.iter()).any(|p| p.name().eq_ignore_ascii_case(&manifest.package)) {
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
    let _rotation = diagnostics::Rotation(logs == LaunchLogs::Full);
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
        if manifest.has_requested_java_libraries() {
            let session = package_cache::directory(&work.join("session"))?;
            system_profile::check_library_config(&session)?;
        }
        let properties = boot_files::install_properties(work)?;
        let (s, ns) = process::clock_time(process::Clock::Realtime)?;
        write(Ready {
            product,
            now_ms: regime::clock_millis(s, ns)?,
            properties: &properties,
            work,
        })
    })();
    if let Some((scratch, mut host)) = scratch {
        if let Err(e) = &result {
            writeln!(host, "quickcore · instalação: {e}")?;
        }
        scratch.finish(&dest, logs, result.is_ok())?;
    }
    result.map_err(|e| io::Error::new(e.kind(), format!("quickcore · instalação: {e}")))
}

fn create(app: AdmittedApp, bytes: Vec<u8>, opening: Opening<'_>) -> io::Result<bool> {
    let root = workspace()?;
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    let dir = root.join(format!("temporary-{:032x}", u128::from_ne_bytes(nonce)));
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let reservation = Rc::new(reserve(&dir)?);
    let result = create_admitted(app, bytes, opening, true, &dir, &reservation);
    private_files::remove_tree(
        &package_cache::directory(&root)?,
        dir.file_name().unwrap().as_encoded_bytes(),
        &reservation.0,
    )?;
    result
}

fn prepare_installed(
    app: AdmittedApp,
    bytes: Vec<u8>,
    logs: LaunchLogs,
    regime: Regime,
) -> io::Result<bool> {
    let parent = container::checked_directory(app)?;
    prepare(app, bytes, logs, regime, &parent, &container::path(app)?)
}

/// Makes `runtime` ready to open: around the data that already exists, or
/// with new data.
fn prepare(
    app: AdmittedApp,
    bytes: Vec<u8>,
    logs: LaunchLogs,
    regime: Regime,
    parent: &File,
    path: &Path,
) -> io::Result<bool> {
    private_files::reclaim(parent, |name| private_files::staged(name, ".prepare-", ""))?;
    administration::collect(parent)?;
    if kept(path)? {
        return restore_runtime(app, &bytes, parent, path, logs).map(|()| true);
    }
    prepare_runtime(app, bytes, logs, regime, parent, path)
}

fn stage(parent: &File) -> io::Result<String> {
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    let name = format!(".prepare-{:032x}", u128::from_ne_bytes(nonce));
    private_files::make_directory(parent, name.as_bytes())?;
    Ok(name)
}

/// Every file of `runtime` derives from the APK and from the volume that
/// `data` keeps. The volume decides which APK it belongs to.
/// It moves to the next version of the app when `app` is one.
fn restore_runtime(
    app: AdmittedApp,
    bytes: &[u8],
    parent: &File,
    path: &Path,
    logs: LaunchLogs,
) -> io::Result<()> {
    let data = private_files::open_directory(parent, b"data")?;
    let lease = volume::Lease::acquire(&data, false)?;
    let owner = identity(&lease.root)?;
    let known = || {
        visual_request::verified_code(&lease.root, app)
            .and_then(|_| package_cache::installed_state(&lease.root, owner, app))
    };
    let foreign = |e: io::Error| {
        io::Error::new(
            e.kind(),
            format!("os dados guardados não pertencem a este APK ({e})"),
        )
    };
    update::settle(&lease.root, owner, app.package()).map_err(foreign)?;
    if known().is_err() {
        let store = path.join("data/volume");
        update::replace_code(app, bytes, &lease, &store, owner, logs).map_err(foreign)?;
        known().map_err(foreign)?;
    }
    let name = stage(parent)?;
    let held = Reservation::exclusive(private_files::open_directory(parent, name.as_bytes())?)?;
    let result = (|| {
        let filename = format!("{}.apk", app.stem());
        private_files::publish(&held.0, filename.as_bytes(), bytes, false)?;
        private_files::publish(&held.0, b"identity", &owner, false)?;
        let entry = catalog::Entry::resolve(&held.0, &lease.root, app, bytes)?;
        NativeFreshSettingsProof::rebind(&data, &lease.root, entry)?;
        held.0.sync_all()?;
        match private_files::open_directory(parent, b"runtime") {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            other => {
                let old = Reservation::exclusive(other?)?;
                private_files::remove_tree(parent, b"runtime", &old.0)?;
            }
        }
        private_files::rename(parent, name.as_bytes(), parent, b"runtime", false)
    })();
    if result.is_err() {
        private_files::remove_tree(parent, name.as_bytes(), &held.0)?;
    }
    result?;
    parent.sync_all()
}

// New durable volumes only become visible once all receipts are sealed.
// Concurrent creators cannot replace a volume or expose half-built state.
fn prepare_runtime(
    app: AdmittedApp,
    bytes: Vec<u8>,
    logs: LaunchLogs,
    regime: Regime,
    parent: &File,
    path: &Path,
) -> io::Result<bool> {
    // Preparing opens no window. Only the logs and the regime are used.
    let opening = Opening {
        hold: Window::Interactive(0),
        logs,
        start: None,
        regime,
        container: false,
    };
    let name = stage(parent)?;
    let dir = path.join(&name);
    let reservation = Rc::new(reserve(&dir)?);
    let pinned = &reservation.0;
    let result = (|| {
        if !create_admitted(app, bytes, opening, false, &dir, &reservation)? {
            return Ok(false);
        }
        let current = private_files::open_directory(parent, name.as_bytes())?;
        if !private_files::same_directory(&pinned.metadata()?, &current.metadata()?) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        // The volume is the commit. Before it, an orphan proof binds nothing.
        // After it, a lost runtime is rebuilt around the volume.
        match private_files::make_directory(parent, b"data") {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            other => other?,
        }
        let data = private_files::open_directory(parent, b"data")?;
        NativeFreshSettingsProof::keep(pinned, &data)?;
        private_files::rename(pinned, b"volume", &data, b"volume", false)?;
        data.sync_all()?;
        pinned.sync_all()?;
        private_files::rename(parent, name.as_bytes(), parent, b"runtime", false)?;
        Ok(true)
    })();
    if !matches!(result, Ok(true)) {
        private_files::remove_tree(parent, name.as_bytes(), pinned)?;
    } else {
        parent.sync_all()?;
    }
    result
}

fn create_admitted(
    app: AdmittedApp,
    bytes: Vec<u8>,
    opening: Opening<'_>,
    temporary: bool,
    dir: &Path,
    reservation: &Rc<Reservation>,
) -> io::Result<bool> {
    let root = workspace()?;
    let Opening { logs, regime, .. } = opening;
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
    // A disposable session reopens the published APK under the reservation.
    // Release its source before that read and the wait for the window to close.
    drop(bytes);
    if !temporary && fresh.is_some() {
        NativeFreshSettingsProof::publish(pinned, &volume, entry)?;
    }
    if temporary {
        let room = Room {
            separate_parent: None,
            lease,
            store,
            dir: dir.to_owned(),
            reservation: Rc::clone(reservation),
        };
        open(&room, app, fresh, opening)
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
    let mut count = 0;
    for (app, state) in list_apps()? {
        if !matches!(state, Installation::Installed) {
            continue;
        }
        let dir = installed(app)?;
        let Room {
            lease, reservation, ..
        } = Room::open(&dir)?;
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

#[test]
fn only_a_volume_with_android_settings_reaches_system_server() -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::temp_dir().join(format!("aether-regime-{}", std::process::id()));
    fs::create_dir(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    let user = File::open(&path)?;
    let refused = android_state(&user).unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::Unsupported);
    private_files::publish(&user, b"settings_system.xml", b"<settings/>", false)?;
    android_state(&user)?;
    fs::remove_file(path.join("settings_system.xml"))?;
    std::os::unix::fs::symlink("/etc/hosts", path.join("settings_system.xml"))?;
    assert_ne!(
        android_state(&user).unwrap_err().kind(),
        io::ErrorKind::Unsupported
    );
    fs::remove_dir_all(path)
}
