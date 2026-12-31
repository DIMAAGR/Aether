//! Development checkout only. The public command owns the profile and the
//! one-shot environment admission. Existing Android workers still run in
//! the differential backend until their transports move into the runtime.
use crate::core::app::apk_input::diagnostic_digest;
use crate::core::constants::environment as env_keys;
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
const PROFILE: &str = include_str!("../activity.args");
use crate::core::services::configuration::activity::ActivityPaths;
static PROFILE_PATHS: std::sync::LazyLock<ActivityPaths> =
    std::sync::LazyLock::new(|| ActivityPaths::parse(PROFILE.lines()));

fn valid_name(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

// The next byte belongs to the caller's protocol. Do not buffer past this one.
fn expect_control_byte(mut input: impl Read, expected: u8) -> io::Result<()> {
    let mut byte = [0];
    input.read_exact(&mut byte)?;
    if byte != [expected] {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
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

fn visual_environment(name: &str, app: AdmittedApp) -> bool {
    name.strip_prefix("m06-")
        .and_then(|tail| tail.strip_prefix(app.stem()))
        .and_then(|tail| tail.strip_prefix('-'))
        .is_some_and(|key| key.len() == 10 && key.bytes().all(|b| b.is_ascii_hexdigit()))
}

mod app_components;
mod app_documents;
mod app_languages;
mod app_snapshot;
mod app_worker;
mod binder_domain;
#[doc(hidden)]
pub use binder_domain::session_broker;
mod binder_policy;
mod boot_files;
mod bootstrap;
#[cfg(feature = "keystore")]
#[doc(hidden)]
pub use bootstrap::launch_client;
pub use bootstrap::{confine_worker, preview, run, window};

/// Hosted ART retains snapshot files, mutable properties and Binder endpoints
/// concurrently. SystemServer alone exceeded 1,200 descriptors in G11.18.
/// A GUI parent can supply a soft limit of just 256 on macOS.
#[doc(hidden)]
pub fn prepare_art_descriptors() -> io::Result<()> {
    let (inherited, effective) = process::ensure_descriptor_capacity(2048)?;
    if std::env::var_os(env_keys::TEST_ACTIVATION_TRACE).as_deref() == Some("1".as_ref()) {
        eprintln!("art-descriptors inherited={inherited} effective={effective}");
    }
    Ok(())
}
pub(super) mod catalog;

mod diagnostics;
mod gate_trace;
#[doc(hidden)]
pub use gate_trace::traced_health;
mod install_receipt;
mod package_cache;
mod package_list;
mod profile_inputs;
mod provision;
mod user_settings;
#[cfg(test)]
use provision::settings_snapshot;
use provision::provision;
use user_settings::user_directory;
mod quickcore;
mod readiness;
mod regime;
mod reuse;
mod session;
use session::{Launch, Phase, assets, session};
#[cfg(feature = "counter-audit")]
use assets::counter_load;
#[cfg(all(test, feature = "counter-audit"))]
use assets::counter_schedule;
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
pub use crate::core::constants::android::permission::POST_NOTIFICATIONS;
pub use regime::Regime;
pub use crate::subsystems::environment::ManifestInstallSource;
#[cfg(feature = "telemetry")]
pub use visual::profiling::{ProfileMode, launch_profiled};
#[cfg(feature = "telemetry")]
pub use visual::next_profile::{NextProfile, profile_next};
pub use visual::{
    AppPermissions, Environment, InstallOptions, InstallPreview, Installation, InstalledApp,
    LaunchLogs, PendingApp, Usage, bind_installed_worker, check_visual_source, container_states,
    decide_permissions, environment_usage, environments, has_app, install_confirmed,
    install_visual, install_with_options, installed_app, installed_apps, launch_in, launch_visual,
    launch_visual_with_logs, list_apps, list_containers, list_pending_apps, list_permissions,
    list_permissions_for, open_in_background, open_or_show, prepare_stopped, preview_install,
    reset_app,
    reset_environment, reset_window_size, resolve_visual, review, stop, uninstall,
    verify_pending_app, window_size,
};

fn session_path(root: &Path) -> io::Result<(std::path::PathBuf, [u8; 16])> {
    let mut generation = [0; 16];
    process::entropy(&mut generation)?;
    Ok(session_destination(root, generation))
}

// A profiled opening already owns its generation. The worker handshake and
// the directory must refer to that same session, without a second draw.
fn session_destination(root: &Path, generation: [u8; 16]) -> (std::path::PathBuf, [u8; 16]) {
    (
        root.join(format!("activity-{:032x}", u128::from_ne_bytes(generation))),
        generation,
    )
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
    let session::Diagnostic {
        workspace,
        store,
        client,
        digest,
        fixture,
    } = session::execute(name, apk, visual)?;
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

// Darwin uptime matches Python mach_absolute_time
// and Metal presentedTime, including their exclusion of system sleep.
fn uptime_ns() -> io::Result<i64> {
    process::clock_ns(process::Clock::UptimeRaw)
}

#[cfg(feature = "counter-audit")]
fn counter_request(app: AdmittedApp, hold: Window<'_>, full_logs: bool, requested: bool) -> bool {
    full_logs && app == VisualFixture::Counter.app() && hold == Window::Interactive(25) && requested
}

/// Only a missing record is optional. Its owner interprets empty or malformed bytes.
fn read_optional_record(dir: &File, name: &[u8], limit: usize) -> io::Result<Option<Vec<u8>>> {
    match private_files::read_object(dir, name, limit) {
        Ok((bytes, _)) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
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
