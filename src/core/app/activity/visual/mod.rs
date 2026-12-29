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

mod control;
mod launch;
#[cfg(feature = "telemetry")]
pub(super) mod next_profile;
#[cfg(feature = "telemetry")]
pub(super) mod profiling;
mod provision;
mod recovery;
mod reservation;
mod selection;

use control::end_background;
pub use control::{open_or_show, stop};
#[cfg(feature = "telemetry")]
use launch::launch_request;
use launch::origin;
pub(super) use launch::{authorize_installed, launch};
pub use launch::{launch_in, launch_visual, launch_visual_with_logs, review};
pub use provision::{install_visual, prepare_stopped};
use provision::{provision_native, provision_quickcore, with_code, with_product};
use recovery::{create, prepare, prepare_installed};
#[cfg(test)]
use reservation::{android_state, resolve_locked};
pub use reservation::resolve_visual;
use reservation::{hold, open, open_with_preverified, reserve, resolve_installed};
pub use selection::check_visual_source;
pub(super) use selection::web_installed;
pub(in crate::core::app) use selection::{SOURCE_LIMIT, read_source};
use selection::{
    Selected, admitted, has_container, has_selection, installation, installation_of, installed, kept, named,
    selection, selection_with_data,
};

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
        Self::reserved(dir, reserve(dir)?)
    }

    /// Adds the volume to the reservation of `dir` that the caller holds.
    fn reserved(dir: &Path, reservation: Reservation) -> io::Result<Self> {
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

/// Retention is separate from lifecycle supervision and admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchLogs {
    /// No logs requested. An eligible interactive launch can claim Next.
    Off,
    Terminal,
    /// No persistent output. An empty selection also vetoes Next and leaves
    /// only the supervisor's mandatory failure diagnostic.
    TerminalOnly { err: bool, warn: bool, policy: bool },
    Only { err: bool, warn: bool, policy: bool },
    Full,
}

/// What the writer of the package records needs.
struct Ready<'a> {
    product: Product<'a>,
    now_ms: i64,
    properties: &'a crate::android::properties::PropertyReader,
    work: &'a Path,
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
