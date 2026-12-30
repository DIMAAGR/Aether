//! Keep the room reserved across resolution, verification and opening.
use crate::core::constants::android::storage as storage_paths;
use super::*;

pub(super) fn reserve(dir: &Path) -> io::Result<Reservation> {
    hold(package_cache::directory(dir)?)
}

/// Reserves a directory that the caller already opened and identified.
pub(super) fn hold(directory: File) -> io::Result<Reservation> {
    Reservation::exclusive(directory).map_err(|err| {
        if err.kind() == io::ErrorKind::WouldBlock {
            io::Error::new(err.kind(), "aplicativo já aberto neste ambiente")
        } else {
            err
        }
    })
}

pub(super) fn resolve_locked(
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
    let (app, verified) = selection_with_data(target)?.ok_or(io::ErrorKind::InvalidInput)?;
    // A selection with data has just authenticated the whole stored set.
    if verified.is_none() && (named(target).is_none() || has_container(app)?) {
        container::admitted_bytes(app)?;
    }
    resolve_installed(app)
}

pub(super) fn resolve_installed(app: AdmittedApp) -> io::Result<String> {
    let dir = installed(app)?;
    let room = Room::open(&dir)?;
    visual_request::verified_code(&room.lease.root, app)?;
    let (entry, _) = resolve_locked(&room.reservation, &room.lease, app)?;
    Ok(format!("{}/{}", app.package(), entry.component))
}

pub(super) fn open(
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

pub(super) fn open_with_preverified(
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
        timed_result("launch.resolve", 0, || {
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
pub(super) fn android_state(user: &File) -> io::Result<()> {
    match private_files::read_object(
        user,
        storage_paths::SYSTEM_SETTINGS.as_bytes(),
        storage_paths::MAX_SETTINGS_XML,
    ) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "os dados deste app foram preparados pelo QuickCore. Abra com --regime quickcore, ou use --ephemeral para testar outro regime",
        )),
        other => other.map(drop),
    }
}
