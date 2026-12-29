//! One-shot observation of an already admitted interactive opening.
//! A request grants no permission to launch or debug an application.

use super::*;
use crate::core::app::profile;
use crate::core::contracts::profile_storage::{REPORT, REQUEST_NAME};
use crate::core::services::telemetry::activation::Target;
use profiling::ProfileMode;

pub(super) enum Request<'a> {
    Direct(&'a profiling::Ticket, &'a File),
    Next(&'a File),
}

#[derive(Clone, Copy)]
pub enum NextProfile {
    Arm(ProfileMode),
    Status,
    Cancel,
}

/// The caller supplies no path, owner, generation, clock or volume. Resolve the
/// installed package under the same leases as an opening, but never prepare it,
/// stop a running session or synthesize a missing launcher record.
pub fn profile_next(package: &str, command: NextProfile) -> io::Result<Option<ProfileMode>> {
    if matches!(command, NextProfile::Arm(ProfileMode::Trace)) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let name = administration::checked(package)?;
    let (app, held) = container::profile_target(name)?;
    let path = std::ffi::OsString::from_vec(private_files::path_of(&held.0)?);
    let room = Room::open(&Path::new(&path).join("runtime"))?;
    let root = &room.reservation.0;
    pending::reject_pending(root)?;
    let entry = catalog::Entry::recorded(root, &room.lease.root, app)?;
    let authorize = || profiling::installation(&room, entry, &held.0);
    if !matches!(command, NextProfile::Arm(_)) && !requested(root)? {
        authorize()?;
        return Ok(None);
    }
    let store = profile::reservations(root, &authorize);
    match command {
        NextProfile::Arm(mode) => {
            store.arm(Target::Next, mode)?;
            Ok(Some(mode))
        }
        NextProfile::Status => store.pending(),
        NextProfile::Cancel => store.cancel().map(|()| None),
    }
}

/// Discovery is a hint, never authority. It must not create profile.lock
/// or start a collector on every ordinary opening.
fn requested(root: &File) -> io::Result<bool> {
    match private_files::status_of_component(root, REQUEST_NAME) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub(super) fn open(
    room: &Room,
    entry: catalog::Entry,
    container: &File,
    dispatch: impl FnOnce(Option<[u8; 16]>) -> io::Result<bool>,
) -> io::Result<bool> {
    let root = &room.reservation.0;
    let prepare = || {
        if !requested(root)? {
            return Ok(None);
        }
        let (generation, correlation) = profiling::session()?;
        let authorize = || {
            let mut binding = profiling::installation(room, entry, container)?;
            binding.session = Some(generation);
            Ok(binding)
        };
        let store = profile::reservations(root, &authorize);
        let context = |binding| profiling::context(binding, correlation);
        profile::begin(&store, Target::Next, context)
            .map(|capture| capture.map(|capture| (capture, generation)))
    };
    let (capture, generation) = match prepare() {
        Ok(None) => return dispatch(None),
        Ok(Some(scope)) => scope,
        Err(_) => {
            eprintln!("profile: next capture unavailable");
            return dispatch(None);
        }
    };
    let (result, report) = profiling::measure(capture, || dispatch(Some(generation)));
    if report.and_then(|json| private_files::publish(root, REPORT, &json, true)).is_err() {
        eprintln!("profile: report unavailable");
    }
    result
}
