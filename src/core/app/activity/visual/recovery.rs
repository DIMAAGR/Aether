//! Stage or restore the runtime without replacing the user's durable volume.
use super::*;
use crate::core::constants::session as session_files;

pub(super) fn create(app: AdmittedApp, bytes: Vec<u8>, opening: Opening<'_>) -> io::Result<bool> {
    let root = workspace()?;
    let dir = root.join(format!("temporary-{:032x}", container::random()?));
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let reservation = Rc::new(reserve(&dir)?);
    let result = create_admitted(app, bytes, opening, Some(&root), &dir, &reservation);
    private_files::remove_tree(
        &private_files::open_directory_nofollow(&root)?,
        dir.file_name().unwrap().as_encoded_bytes(),
        &reservation.0,
    )?;
    result
}

pub(super) fn prepare_installed(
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
pub(super) fn prepare(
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
    let name = format!(".prepare-{:032x}", container::random()?);
    private_files::make_directory(parent, name.as_bytes())?;
    Ok(name)
}

/// Only a successful rename transfers the staged directory to runtime.
/// Once published, a parent sync failure must never trigger stage removal.
fn finish_runtime(
    parent: &File,
    name: &str,
    pinned: &File,
    prepared: io::Result<bool>,
) -> io::Result<bool> {
    let result = prepared.and_then(|ready| {
        if ready {
            private_files::rename(parent, name.as_bytes(), parent, b"runtime", false)?;
        }
        Ok(ready)
    });
    if matches!(result, Ok(true)) {
        parent.sync_all()?;
    } else {
        private_files::remove_tree(parent, name.as_bytes(), pinned)?;
    }
    result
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
        let store = path.join(session_files::VOLUME_DIR);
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
        Ok(true)
    })();
    finish_runtime(parent, &name, &held.0, result).map(|_| ())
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
        if !create_admitted(app, bytes, opening, None, &dir, &reservation)? {
            return Ok(false);
        }
        let current = private_files::open_directory(parent, name.as_bytes())?;
        if !private_files::same_directory(&pinned.metadata()?, &current.metadata()?) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        // The volume is the commit. Before it, an orphan proof binds nothing.
        // After it, a lost runtime is rebuilt around the volume.
        let data = private_files::ensure_directory(parent, b"data")?;
        NativeFreshSettingsProof::keep(pinned, &data)?;
        private_files::rename(pinned, b"volume", &data, b"volume", false)?;
        data.sync_all()?;
        pinned.sync_all()?;
        Ok(true)
    })();
    finish_runtime(parent, &name, pinned, result)
}

fn create_admitted(
    app: AdmittedApp,
    bytes: Vec<u8>,
    opening: Opening<'_>,
    temporary_root: Option<&Path>,
    dir: &Path,
    reservation: &Rc<Reservation>,
) -> io::Result<bool> {
    let temporary = temporary_root.is_some();
    let root = match temporary_root {
        Some(root) => std::borrow::Cow::Borrowed(root),
        None => std::borrow::Cow::Owned(workspace()?),
    };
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
