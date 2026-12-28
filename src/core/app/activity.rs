//! Development checkout only. The public command owns the profile and the
//! one-shot environment admission. Existing Android workers still run in
//! the differential backend until their transports move into the runtime.
#[doc(hidden)]
pub use crate::platforms::runtime::root as runtime_root;
use crate::platforms::{private_files, process};
use crate::shared::algorithms::digest::sha256_hex;
use reuse::sha256_matches;
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::{fs::MetadataExt, net::UnixStream},
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

use crate::android::{admission::AdmittedApp, visual_fixture::VisualFixture};
const APK: &str = "6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826";
const PROFILE: &str = include_str!("activity.args");

fn valid_name(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn identity(directory: &File) -> io::Result<[u8; 16]> {
    private_files::read_object(directory, b"identity", 16)?
        .0
        .try_into()
        .map_err(|_| io::ErrorKind::InvalidData.into())
}

// No authority is inferred from a PID, boot notification or a matching
// appId. The original directory is pinned across the worker's admission.
fn admit(
    channel: &mut UnixStream,
    root: &Path,
    directory: &File,
    expected: &[u8; 16],
) -> io::Result<()> {
    let mut observed = [0; 16];
    channel.read_exact(&mut observed)?;
    if &observed != expected {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    verify_owner(root, directory, expected)?;
    channel.write_all(&[1])
}

fn verify_owner(root: &Path, directory: &File, expected: &[u8; 16]) -> io::Result<()> {
    let current = root.symlink_metadata()?;
    let pinned = directory.metadata()?;
    if !current.is_dir()
        || (current.dev(), current.ino()) != (pinned.dev(), pinned.ino())
        || identity(directory)? != *expected
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

/// The visual diagnostic uses only a previously provisioned visual volume.
/// The Activity Probe installation and admission profile remain independent.
/// A failed install leaves evidence and is never silently retried or replaced.
pub fn run(name: &str, apk: &Path, install: bool) -> io::Result<bool> {
    execute(name, apk, install, false, None)
}

/// Observe one submitted buffer only, without claiming interactive presentation.
pub fn preview(name: &str, apk: &Path) -> io::Result<bool> {
    execute(name, apk, false, true, None)
}

/// Run the signed visual fixture until close, optionally bounded in the lab.
pub fn window(name: &str, apk: &Path, seconds: u16) -> io::Result<bool> {
    if seconds > 300 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    execute(name, apk, false, true, Some(seconds))
}

fn visual_environment(name: &str, app: AdmittedApp) -> bool {
    name.strip_prefix(&format!("m06-{}-", app.stem()))
        .is_some_and(|key| key.len() == 10 && key.bytes().all(|b| b.is_ascii_hexdigit()))
}

mod app_components;
mod app_documents;
mod app_languages;
mod app_snapshot;
mod app_worker;
mod binder_domain;
mod binder_policy;
mod boot_files;

/// Hosted ART retains snapshot files, mutable properties and Binder endpoints
/// concurrently. SystemServer alone exceeded 1,200 descriptors in G11.18.
/// A GUI parent can supply a soft limit of just 256 on macOS.
#[doc(hidden)]
pub fn prepare_art_descriptors() -> io::Result<()> {
    let (inherited, effective) = process::ensure_descriptor_capacity(2048)?;
    if std::env::var_os("AETHER_TEST_ACTIVATION_TRACE").as_deref() == Some("1".as_ref()) {
        eprintln!("art-descriptors inherited={inherited} effective={effective}");
    }
    Ok(())
}
pub(super) mod catalog;

/// Called by a hosted worker before it loads the linker. When the Core
/// composed a confinement profile for this worker, apply it or fail closed.
/// Returns the time spent, or None when this worker has no profile.
pub fn confine_worker() -> io::Result<Option<Duration>> {
    let wait = match std::env::var_os(app_worker::WAIT_FOR_ACTIVITY) {
        None => false,
        Some(value) if value == "1" => true,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    match std::env::var(app_worker::CONFINEMENT) {
        Ok(profile) => {
            // Resolved before confinement, which denies confstr's lookup.
            crate::platforms::memory::file::temporary_directory()?;
            let spent = crate::platforms::confinement::apply(&profile)?;
            if wait {
                use std::os::fd::AsFd;
                let input = File::from(io::stdin().as_fd().try_clone_to_owned()?);
                app_worker::wait_for_activity(input)?;
            }
            Ok(Some(spent))
        }
        Err(std::env::VarError::NotPresent) if !wait => Ok(None),
        Err(_) => Err(io::ErrorKind::InvalidData.into()),
    }
}

#[cfg(feature = "keystore")]
#[doc(hidden)]
pub fn launch_client(channel: UnixStream, digest: &str) -> io::Result<()> {
    let app = AdmittedApp::from_digest(digest).ok_or(io::ErrorKind::InvalidInput)?;
    let (signer, component) = catalog::Entry::pins(app)?;
    let mut cert = [0; 32];
    for (i, byte) in cert.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&signer[2 * i..2 * i + 2], 16)
            .map_err(|_| io::ErrorKind::InvalidData)?;
    }
    crate::android::binder::host_service::launch::run(
        channel,
        app.package(),
        app.version(),
        component,
        &cert,
    )
}

mod diagnostics;
mod install_receipt;
mod package_cache;
mod package_list;
mod readiness;
mod regime;
mod reuse;
mod role_apex;
mod snapshot;
pub mod startup;
mod system_fonts;
mod system_profile;
mod trace_match;
use startup::{Record, Window};
pub(super) mod visual;
mod visual_request;
mod volume;
pub use crate::android::permissions::decisions::Decision;
pub use regime::Regime;
pub use crate::subsystems::environment::ManifestInstallSource;
pub use visual::{
    AppPermissions, Environment, InstallOptions, InstallPreview, Installation, InstalledApp,
    LaunchLogs, PendingApp, Usage, bind_installed_worker, check_visual_source, container_states,
    decide_permissions, environment_usage, environments, has_app, install_confirmed,
    install_visual, install_with_options, installed_app, installed_apps, launch_in, launch_visual,
    launch_visual_with_logs, list_apps, list_containers, list_pending_apps, list_permissions,
    open_in_background, open_or_show, prepare_stopped, preview_install, reset_app,
    reset_environment, reset_window_size, resolve_visual, review, stop, uninstall,
    verify_pending_app, window_size,
};

fn session_path(root: &Path) -> io::Result<(std::path::PathBuf, [u8; 16])> {
    let mut generation = [0; 16];
    process::entropy(&mut generation)?;
    Ok((
        root.join(format!("activity-{:032x}", u128::from_ne_bytes(generation))),
        generation,
    ))
}

/// Inputs that no test batch rotates: the framework, the ART and own probes.
fn essentials() -> std::path::PathBuf {
    crate::platforms::runtime::root().join("essentials")
}

/// Installations of the laboratory, from before the container. No worker reads
/// this directory (`app_worker::hosted_base`).
fn laboratory() -> std::path::PathBuf {
    essentials().join("apps")
}

#[cfg(feature = "bundled-runtime")]
fn workspace() -> io::Result<std::path::PathBuf> {
    visual::sessions()
}

#[cfg(not(feature = "bundled-runtime"))]
fn workspace() -> io::Result<std::path::PathBuf> {
    crate::platforms::runtime::root()
        .join("target/differential")
        .canonicalize()
}

fn execute(
    name: &str,
    apk: &Path,
    install: bool,
    visual: bool,
    hold: Option<u16>,
) -> io::Result<bool> {
    if !valid_name(name)
        || !apk.symlink_metadata()?.is_file()
        || apk.metadata()?.len() > 16 * 1024 * 1024
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let digest = sha256_hex(&fs::read(apk)?);
    let fixture = if visual {
        let app = AdmittedApp::from_digest(&digest).ok_or(io::ErrorKind::InvalidInput)?;
        let expected = format!("{}.apk", app.stem());
        if apk.file_name() != Some(expected.as_ref()) || !visual_environment(name, app) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Some(app)
    } else {
        if apk.file_name() != Some("activity-probe.apk".as_ref()) || digest != APK {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        None
    };
    let client = apk.canonicalize()?;
    let workspace = workspace()?;
    let store = if visual {
        workspace.join(name)
    } else {
        essentials().join(format!("volumes/m05-close-{name}"))
    };
    if !install {
        return session(
            &workspace,
            &store,
            &client,
            &digest,
            fixture.map_or(Phase::Open, |_| {
                Phase::Preview(hold.map(Window::Interactive), None)
            }),
            LaunchLogs::Full,
            None,
        );
    }
    provision(&workspace, &store, &client, &digest, LaunchLogs::Full, None)
}

fn user_directory(volume: &File) -> io::Result<File> {
    let mut dir = private_files::open_directory(volume, b"data")?;
    for part in [b"system".as_slice(), b"users", b"0"] {
        dir = private_files::open_directory(&dir, part)?;
    }
    Ok(dir)
}

fn settings_snapshot(
    store: &Path,
    volume: &File,
    owner: &[u8; 16],
    user: &File,
) -> io::Result<Vec<u8>> {
    verify_owner(store, volume, owner)?;
    let current = user_directory(volume)?.metadata()?;
    let pinned = user.metadata()?;
    if (current.dev(), current.ino()) != (pinned.dev(), pinned.ino()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(private_files::read_object(user, b"settings_secure.xml", 1 << 20)?.0)
}

fn provision(
    workspace: &Path,
    store: &Path,
    client: &Path,
    digest: &str,
    logging: LaunchLogs,
    lease: Option<&volume::Lease>,
) -> io::Result<bool> {
    if !session(
        workspace,
        store,
        client,
        digest,
        Phase::Install,
        logging,
        lease,
    )? {
        return Ok(false);
    }
    // Android publishes its input and trust defaults only upon first unlock.
    // Never start the app or repeat PackageInstaller to settle these writes.
    let directory = match lease {
        Some(lease) => lease.binding.checked(store)?,
        None => File::open(store)?,
    };
    let initial = identity(&directory)?;
    let user = user_directory(&directory)?;
    for _ in 0..3 {
        let previous = settings_snapshot(store, &directory, &initial, &user)?;
        if !session(
            workspace,
            store,
            client,
            digest,
            Phase::Prepare,
            logging,
            lease,
        )? {
            return Ok(false);
        }
        let current = settings_snapshot(store, &directory, &initial, &user)?;
        if current == previous {
            return Ok(true);
        }
    }
    Err(io::Error::other(
        "configuração do usuário ainda não estabilizada",
    ))
}

// Darwin uptime matches Python mach_absolute_time
// and Metal presentedTime, including their exclusion of system sleep.
fn uptime_ns() -> io::Result<i64> {
    let (seconds, nanos) = process::clock_time(process::Clock::UptimeRaw)?;
    Ok(seconds * 1_000_000_000 + nanos)
}

#[derive(Clone, Copy, PartialEq)]
struct Launch {
    entry: catalog::Entry,
    marks: Option<(i64, i64)>,
    regime: Regime,
}

#[derive(PartialEq)]
enum Phase<'a> {
    Install,
    Prepare,
    Open,
    Preview(Option<Window<'a>>, Option<Launch>),
}

#[cfg(feature = "counter-audit")]
fn counter_asset() -> (&'static Path, &'static [u8]) {
    (
        Path::new(concat!(env!("OUT_DIR"), "/counter-clicks")),
        include_bytes!(concat!(env!("OUT_DIR"), "/counter-clicks")).as_slice(),
    )
}

#[cfg(feature = "counter-audit")]
fn counter_request(app: AdmittedApp, hold: Window<'_>, full_logs: bool, requested: bool) -> bool {
    full_logs && app == VisualFixture::Counter.app() && hold == Window::Interactive(25) && requested
}

#[cfg(feature = "counter-audit")]
fn counter_schedule(value: &str, target: u16, low: u16, high: u16) -> io::Result<String> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid Counter delay schedule",
        )
    };
    let delays = value
        .split(',')
        .map(|delay| delay.parse::<u16>().map_err(|_| invalid()))
        .collect::<io::Result<Vec<_>>>()?;
    if delays.len() != usize::from(target)
        || delays.iter().any(|delay| !(low..=high).contains(delay))
    {
        return Err(invalid());
    }
    Ok(delays
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(","))
}

#[cfg(feature = "counter-audit")]
fn counter_load(command: &mut Command) -> io::Result<()> {
    let flag = |name: &str| std::env::var(name).as_deref() == Ok("1");
    let target = std::env::var("AETHER_COUNTER_TARGET")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .filter(|n| (2..=200).contains(n));
    let gap = std::env::var("AETHER_COUNTER_GAP_MS")
        .ok()
        .and_then(|value| {
            let (low, high) = value.split_once(',')?;
            let (low, high) = (low.parse::<u16>().ok()?, high.parse::<u16>().ok()?);
            (low <= high && high <= 2000).then_some((low, high))
        });
    let settle = flag("AETHER_COUNTER_SETTLE");
    if settle {
        command.env("AETHER_TEST_COUNTER_SETTLE", "1");
    }
    if flag("AETHER_COUNTER_PREPARE") {
        command.env("AETHER_TEST_PREPARE_HIDDEN", "1");
    }
    if flag("AETHER_COUNTER_DISPLAY_SYNC") {
        command.env("AETHER_TEST_DISPLAY_SYNC", "1");
    }
    if let Some(target) = target {
        command.env("AETHER_TEST_COUNTER_TARGET", target.to_string());
    }
    if let Some((low, high)) = gap {
        command.env("AETHER_TEST_COUNTER_GAP_MS", format!("{low},{high}"));
    }
    if let Some(schedule) = std::env::var_os("AETHER_COUNTER_DELAYS_MS") {
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid Counter delay schedule",
            )
        };
        let target = target.ok_or_else(invalid)?;
        let (low, high) = gap.ok_or_else(invalid)?;
        if settle {
            return Err(invalid());
        }
        let schedule = counter_schedule(schedule.to_str().ok_or_else(invalid)?, target, low, high)?;
        command.env("AETHER_TEST_COUNTER_DELAYS_MS", schedule);
    }
    Ok(())
}

#[cfg(feature = "counter-audit")]
fn script_asset() -> (&'static Path, &'static [u8]) {
    (
        Path::new(concat!(env!("OUT_DIR"), "/app-script")),
        include_bytes!(concat!(env!("OUT_DIR"), "/app-script")).as_slice(),
    )
}

/// What draws web pages in that window, opened with the first page.
fn web_asset() -> (&'static Path, &'static [u8]) {
    (
        {
            #[cfg(feature = "bundled-runtime")]
            {
                static LIBRARY: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
                LIBRARY.get_or_init(|| runtime_root().join("host/aether-web.dylib"))
            }
            #[cfg(not(feature = "bundled-runtime"))]
            Path::new(concat!(env!("OUT_DIR"), "/aether-web.dylib"))
        },
        include_bytes!(concat!(env!("OUT_DIR"), "/aether-web.dylib")).as_slice(),
    )
}

fn window_asset() -> (&'static Path, &'static [u8]) {
    (
        {
            #[cfg(feature = "bundled-runtime")]
            {
                static WINDOW: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
                WINDOW.get_or_init(|| runtime_root().join("host/aether-window"))
            }
            #[cfg(not(feature = "bundled-runtime"))]
            Path::new(concat!(env!("OUT_DIR"), "/aether-window"))
        },
        include_bytes!(concat!(env!("OUT_DIR"), "/aether-window")).as_slice(),
    )
}

fn session(
    workspace: &Path,
    store: &Path,
    client: &Path,
    digest: &str,
    phase: Phase,
    logging: LaunchLogs,
    lease: Option<&volume::Lease>,
) -> io::Result<bool> {
    let record = match phase {
        Phase::Preview(Some(Window::Measure(r)), _) => Some(r),
        _ => None,
    };
    let checkout = crate::platforms::runtime::root();
    let (logs, generation) = session_path(workspace)?;
    let _rotation = diagnostics::Rotation(logging == LaunchLogs::Full);
    // Only the public visual launch uses the prebuilt host. The diagnostic
    // activity command retains its own instrumentation and negative cohort.
    let hosted = digest != APK && !matches!(phase, Phase::Preview(_, None));
    if hosted != lease.is_some() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // AET-169 B4: the single regime decision of the session composition.
    let regime = match &phase {
        Phase::Preview(_, Some(launch)) => launch.regime,
        _ => Regime::default(),
    };
    if !regime.uses_system_server() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "QuickCore não usa o adaptador do SystemServer",
        ));
    }
    let mut command = crate::platforms::process::sealed("python3");
    #[cfg(feature = "counter-audit")]
    let audit = matches!(
        phase,
        Phase::Preview(Some(hold), Some(Launch { marks: Some(_), .. }))
            if AdmittedApp::from_digest(digest).is_some_and(|app| counter_request(
                app, hold, logging == LaunchLogs::Full,
                std::env::var_os("AETHER_COUNTER_CLICKS").as_deref() == Some("1".as_ref())))
    );
    #[cfg(not(feature = "counter-audit"))]
    let audit = false;
    // Build 42: a scripted functional battery for any admitted app. Only the
    // instrumented build carries it; the script is an absolute path read by
    // the presenter, never by the guest.
    #[cfg(feature = "counter-audit")]
    let script = std::env::var_os("AETHER_APP_SCRIPT").filter(|path| {
        !audit
            && hosted
            && logging == LaunchLogs::Full
            && record.is_none()
            && matches!(phase, Phase::Preview(Some(_), Some(_)))
            && Path::new(path).is_absolute()
    });
    #[cfg(not(feature = "counter-audit"))]
    let script: Option<std::ffi::OsString> = None;
    let mut observations = Vec::new();
    if hosted {
        let asset = window_asset();
        #[cfg(feature = "counter-audit")]
        let asset = if audit {
            counter_asset()
        } else if script.is_some() {
            script_asset()
        } else {
            asset
        };
        let (window, expected) = asset;
        if matches!(phase, Phase::Preview(..)) && fs::read(window)? != expected {
            return Err(io::ErrorKind::InvalidData.into());
        }
        command
            .arg("-I")
            .arg("tools/android_session/hosted.py")
            .arg(std::env::current_exe()?)
            .arg(window);
        // Independent channels for the main, UI and installer supervisors.
        for _ in 0..3 {
            let (supervisor, adapter) = UnixStream::pair()?;
            process::inherit_adapter_endpoint(&mut command, adapter);
            observations.push(supervisor);
        }
    } else {
        command.arg("tests/differential/binder-domain.py");
    }
    if let Some(lease) = lease {
        lease.binding.checked(store)?;
        lease.inherit(&mut command)?;
    }
    let scratch = if hosted && logging != LaunchLogs::Full {
        Some(diagnostics::Scratch::create(&logs, &mut command)?)
    } else {
        None
    };
    let session_logs = scratch.as_ref().map_or(logs.as_path(), |s| &s.work);
    command
        .current_dir(checkout)
        .args(PROFILE.split_ascii_whitespace())
        .arg("--logs")
        .arg(session_logs)
        .arg("--user-store")
        .arg(store)
        .stdin(Stdio::null());
    if !hosted || !matches!(phase, Phase::Preview(..)) {
        command.args([
            "--window-manager-boundary",
            "D SystemServerTiming: UpdateWatchdogTimeout",
        ]);
    }
    for (key, _) in std::env::vars_os() {
        if key.as_encoded_bytes().starts_with(b"AETHER_TEST_")
            || (hosted && key.as_encoded_bytes().starts_with(b"AETHER_LAB_"))
        {
            command.env_remove(key);
        }
    }
    for key in [
        "MEDIA_JNI",
        "NO_WALLPAPER",
        "PREPARE_AUDIO",
        "NO_MEDIA_METRICS",
        "LOCAL_CODECS",
    ] {
        command.env(format!("AETHER_TEST_{key}"), "1");
    }
    if logging == LaunchLogs::Full {
        command.env("AETHER_TEST_ACTIVATION_TRACE", "1");
        if hosted && matches!(phase, Phase::Preview(..)) {
            command.env("AETHER_TEST_FIRST_USE", "1");
            // AET-169 A8/G1: the on-demand Binder count, in any regime.
            if std::env::var("AETHER_BINDER_COUNT").as_deref() == Ok("1") {
                command.env("AETHER_TEST_BINDER_COUNT", "1");
            }
            // AET-169 G5: reference parcels for the chosen platform calls.
            // The authority validates the selection again before using it.
            if let Ok(spec) = std::env::var("AETHER_BINDER_CAPTURE")
                && spec.len() <= 1024
                && spec
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".:,;_$".contains(&b))
            {
                command.env("AETHER_TEST_BINDER_CAPTURE", spec);
            }
            if let Some(path) = &script {
                command.env("AETHER_TEST_APP_SCRIPT", path);
            }
            if audit {
                command.env("AETHER_TEST_COUNTER_CLICKS", "1");
                if std::env::var("AETHER_COUNTER_TEXT").as_deref() == Ok("1") {
                    command.env("AETHER_TEST_COUNTER_TEXT", "1");
                }
                #[cfg(feature = "counter-audit")]
                counter_load(&mut command)?;
            }
        }
    } else {
        command.stdout(Stdio::null());
    }
    if let Phase::Preview(Some(hold), _) = phase {
        command.arg("--visual-window").arg(hold.argument());
    }
    let mut decisions = visual_request::Decisions {
        trace: logging == LaunchLogs::Full,
        ..Default::default()
    };
    let admission = if phase == Phase::Install {
        if !hosted && store.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if !hosted {
            command.arg("--artd-verify");
        }
        command.args([
            "--launch-mode",
            "hosted",
            "--keystore",
            "create",
            "--install-activity",
        ]);
        if hosted {
            // Same catalog record as setup. The launcher catalog itself is
            // published only after the PackageInstaller commit is verified.
            let fd: std::os::fd::OwnedFd = catalog::Entry::installation(client, digest)?.into();
            command.stdin(Stdio::from(fd));
        }
        None
    } else {
        if !store.symlink_metadata()?.is_dir() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        command.args([
            "--launch-mode",
            "direct",
            "--reopen-users",
            "--keystore",
            "reopen",
        ]);
        if phase == Phase::Prepare {
            command.arg("--prepare-user");
            if hosted {
                let volume = package_cache::directory(store)?;
                let (record, setup) = catalog::Entry::preparation(&volume, digest)?;
                decisions.setup = Some(std::sync::Arc::new(setup));
                let fd: std::os::fd::OwnedFd = record.into();
                command.stdin(Stdio::from(fd));
            }
            None
        } else {
            let directory = File::open(store)?;
            let expected = identity(&directory)?;
            if let Phase::Preview(_, Some(owner)) = phase {
                if expected != owner.entry.owner || digest != owner.entry.app.digest() {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
            }
            let (local, remote) = UnixStream::pair()?;
            local.set_read_timeout(Some(Duration::from_secs(240)))?;
            let fd: std::os::fd::OwnedFd = remote.into();
            command.stdin(Stdio::from(fd)).arg("--core-admission");
            let visual = if let Phase::Preview(hold, _) = phase {
                Some(visual_request::VisualRequest::acquire(
                    &directory,
                    digest,
                    hold.is_some(),
                    generation,
                )?)
            } else {
                None
            };
            Some((local, directory, expected, visual))
        }
    };
    if phase != Phase::Install {
        command.arg("--launch-activity");
    }
    command
        .arg(client.parent().ok_or(io::ErrorKind::InvalidInput)?)
        .arg(digest);
    if logging == LaunchLogs::Full {
        println!("evidência {}", logs.display());
    }
    if let Phase::Preview(
        _,
        Some(Launch {
            marks: Some((start, resolved)),
            ..
        }),
    ) = phase
    {
        command.env(
            "AETHER_TEST_CORE_UPTIME",
            format!("{start},{resolved},{}", uptime_ns()?),
        );
    }
    let mut projection = None;
    let evaluator = if let Some(lease) = lease {
        snapshot::create(session_logs, snapshot::Role::System)?;
        let defer = matches!(phase, Phase::Prepare | Phase::Preview(_, Some(_)));
        let deferred = reuse::measure(decisions.trace, session_logs, "system", || {
            system_profile::stage(session_logs, defer)
        })?;
        projection = Some(reuse::measure(
            decisions.trace,
            session_logs,
            "apex",
            || role_apex::stage(session_logs),
        )?);
        let manifest = boot_files::stage(session_logs, &phase)?;
        if defer {
            decisions.bind_packages(package_cache::Pending::new(
                session_logs,
                deferred,
                manifest,
            )?)?;
        }
        Some((
            lease.binding,
            binder_policy::Evaluator::prepare(
                &phase,
                scratch.as_ref(),
                &command,
                client,
                digest,
                decisions.clone(),
            )?,
        ))
    } else {
        None
    };
    if let Some(lease) = lease {
        lease.binding.checked(store)?;
    }
    if let Some(r) = record {
        r.services()?;
    }
    let mut worker = command.spawn()?;
    drop(command);
    let mut observations = observations.into_iter();
    let mut monitors = Vec::new();
    if let Some((binding, evaluator)) = evaluator {
        let control = observations.next().expect("hosted observation channel");
        let logs = session_logs.to_owned();
        let store = store.to_owned();
        monitors.push(std::thread::spawn(move || {
            evaluator.supervise(control, &logs, &store, binding)
        }));
    }
    for channel in observations {
        monitors.push(std::thread::spawn(move || readiness::serve(channel)));
    }
    let authorized = if let Some((mut channel, dir, id, visual)) = admission {
        match visual {
            Some(request) => {
                let setup = match phase {
                    Phase::Preview(_, Some(launch)) => launch.entry.send(&mut channel),
                    _ => Ok(()),
                };
                setup.and_then(|()| {
                    request.authorize(
                        &mut channel,
                        store,
                        &dir,
                        &id,
                        projection
                            .as_ref()
                            .map(|projection| visual_request::Hosted {
                                record,
                                projection,
                                logs: session_logs,
                                decisions: &decisions,
                                counter_text: audit
                                    && std::env::var("AETHER_COUNTER_TEXT").as_deref() == Ok("1"),
                            }),
                    )
                })
            }
            None => admit(&mut channel, store, &dir, &id)
                .map(|()| visual_request::VisualOutcome::Complete),
        }
    } else {
        Ok(visual_request::VisualOutcome::Complete)
    };
    if hosted {
        let manifest = match phase {
            Phase::Preview(_, Some(launch)) => regime.visual_manifest(launch.entry.app),
            _ => regime.manifest(),
        };
        fs::write(session_logs.join("regime.json"), manifest)?;
    }
    let result = worker.wait()?;
    let mut observed = Ok(());
    for monitor in monitors {
        let outcome = monitor
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("session monitor failed")));
        observed = observed.and(outcome);
    }
    // A failed adapter leaves cleanup to the Core guards. Every monitor has
    // joined and reaped its children, so the Core states the terminal event.
    if hosted
        && logging == LaunchLogs::Full
        && !(result.success() && observed.is_ok() && authorized.is_ok())
        && session_logs.join("activation.jsonl").is_file()
    {
        binder_domain::child_sample::mark(session_logs, "session.core.collected")?;
    }
    // The Core's own proof of PackageManager's record of the admitted app,
    // after every writer exited and before the session logs are retired.
    let recorded = match AdmittedApp::from_digest(digest) {
        Some(app) if hosted && result.success() && observed.is_ok() => {
            package_list::verify(session_logs, app)
        }
        _ => Ok(()),
    };
    // A failed observation invalidates the sample but must still reach
    // terminal/filtered diagnostics before the transient directory is dropped.
    let recorded = recorded.and_then(|()| {
        if let Some(r) = record
            && result.success()
            && observed.is_ok()
        {
            diagnostics::check_managed(session_logs)?;
            r.collect(session_logs, "authority.stdout")?;
        }
        Ok(())
    });
    if let Some(scratch) = scratch {
        scratch.finish(
            &logs,
            logging,
            result.success() && observed.is_ok() && recorded.is_ok(),
        )?;
    }
    recorded?;
    observed?;
    if let Some(lease) = lease {
        lease.binding.checked(store)?;
    }
    Ok(authorized? == visual_request::VisualOutcome::Complete && result.success())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_environment_aliases() {
        assert!(valid_name("probe-1"));
        for bad in ["", ".", "..", "A", "a/b", "/tmp", "x.y", "a b"] {
            assert!(!valid_name(bad));
        }
    }

    #[test]
    fn settings_stability_is_bound_to_volume_and_user_directory() -> io::Result<()> {
        use std::os::unix::fs::{DirBuilderExt, symlink};
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let base = std::env::temp_dir().join(format!("user-{:032x}", u128::from_ne_bytes(nonce)));
        fs::DirBuilder::new().mode(0o700).create(&base)?;
        let dir = base.join("data/system/users/0");
        fs::create_dir_all(&dir)?;
        let volume = File::open(&base)?;
        let owner = [7; 16];
        private_files::publish(&volume, b"identity", &owner, false)?;
        let user = user_directory(&volume)?;
        let name = b"settings_secure.xml";
        let check = || settings_snapshot(&base, &volume, &owner, &user);
        private_files::publish(&user, name, b"initial", false)?;
        assert_eq!(check()?, b"initial");
        private_files::publish(&user, name, b"late write", true)?;
        assert_eq!(check()?, b"late write");
        private_files::publish(&user, name, &vec![0; (1 << 20) + 1], true)?;
        assert!(check().is_err());
        fs::remove_file(dir.join("settings_secure.xml"))?;
        symlink(base.join("identity"), dir.join("settings_secure.xml"))?;
        assert!(check().is_err());
        fs::remove_file(dir.join("settings_secure.xml"))?;
        private_files::publish(&user, name, b"same", false)?;
        fs::rename(&dir, dir.with_extension("old"))?;
        fs::create_dir(&dir)?;
        private_files::publish(&File::open(&dir)?, name, b"same", false)?;
        assert_eq!(check().unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        fs::remove_dir_all(base)
    }

    #[test]
    fn admission_binds_both_owner_and_open_directory() -> io::Result<()> {
        use std::os::unix::fs::DirBuilderExt;
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let base = std::env::temp_dir().join(format!("aether-{:032x}", u128::from_ne_bytes(nonce)));
        fs::DirBuilder::new().mode(0o700).create(&base)?;
        let store = base.join("active");
        fs::DirBuilder::new().mode(0o700).create(&store)?;
        let dir = File::open(&store)?;
        let owner = [1; 16];
        let other = [2; 16];
        private_files::publish(&dir, b"identity", &owner, false)?;
        let check = |presented: &[u8; 16], allowed: bool| -> io::Result<()> {
            let (mut core, mut worker) = UnixStream::pair()?;
            worker.write_all(presented)?;
            let result = admit(&mut core, &store, &dir, &owner);
            drop(core);
            let mut reply = Vec::new();
            worker.read_to_end(&mut reply)?;
            if allowed {
                result?;
                assert_eq!(reply, [1]);
            } else {
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
                assert!(reply.is_empty());
            }
            Ok(())
        };
        // A cancelled request and a foreign environment cannot consume or
        // reuse a separate admission even when both workers share a host UID.
        let (mut pending, client) = UnixStream::pair()?;
        drop(client);
        std::thread::scope(|scope| -> io::Result<()> {
            let live = scope.spawn(|| check(&owner, true));
            assert_eq!(
                admit(&mut pending, &store, &dir, &owner)
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::UnexpectedEof
            );
            check(&other, false)?;
            live.join().unwrap()
        })?;
        check(&owner, true)?;
        check(&other, false)?;
        private_files::publish(&dir, b"identity", &other, true)?;
        check(&owner, false)?;
        private_files::publish(&dir, b"identity", &owner, true)?;
        fs::rename(&store, base.join("old"))?;
        fs::DirBuilder::new().mode(0o700).create(&store)?;
        private_files::publish(&File::open(&store)?, b"identity", &owner, false)?;
        check(&owner, false)?;
        fs::remove_dir_all(base)
    }

    #[cfg(feature = "counter-audit")]
    #[test]
    fn counter_load_is_restricted_and_accepts_only_a_complete_delay_schedule() {
        let counter = VisualFixture::Counter.app();
        let hold = Window::Interactive(25);
        assert!(counter_request(counter, hold, true, true));
        assert!(!counter_request(counter, hold, true, false));
        assert!(!counter_request(counter, hold, false, true));
        assert!(!counter_request(
            counter,
            Window::Interactive(24),
            true,
            true
        ));
        assert!(!counter_request(
            counter,
            Window::Measure(&Record::default()),
            true,
            true
        ));
        assert!(!counter_request(
            VisualFixture::Hello.app(),
            hold,
            true,
            true
        ));
        assert_eq!(counter_schedule("0,400,12", 3, 0, 400).unwrap(), "0,400,12");
        for malformed in [
            "0,400",
            "0,400,12,0",
            "0,401,12",
            "0,-1,12",
            "0,,12",
            "0,12,",
            "0,1.5,12",
        ] {
            assert!(counter_schedule(malformed, 3, 0, 400).is_err());
        }
    }
}
