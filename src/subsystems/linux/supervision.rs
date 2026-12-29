//! Revalidate roles at endpoint transfer, before opening the private session areas.
use super::*;

#[doc(hidden)]
pub fn supervise_binder_context_fixture(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
) -> std::io::Result<()> {
    crate::subsystems::android::binder::supervise(
        policy,
        participants,
        None,
        Vec::new(),
        None,
        None,
        None,
    )
}

#[doc(hidden)]
pub fn supervise_private_display(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
    owner: usize,
    display: crate::android::display::PrivateDisplay,
) -> std::io::Result<()> {
    crate::android::binder::supervise(
        policy,
        participants,
        None,
        Vec::new(),
        Some((owner, display)),
        None,
        None,
    )
}

/// Runs a scoped property endpoint for the first, admitted Service Manager.
#[doc(hidden)]
/// # Safety
/// The property areas are private to the fixture, retain their exact size, and
/// are published read-only to guest workers. The supervisor is their sole writer.
pub unsafe fn supervise_binder_readiness_fixture(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
    endpoint: std::os::unix::net::UnixStream,
    context: std::fs::File,
    serial: std::fs::File,
) -> std::io::Result<()> {
    use crate::subsystems::android::properties::Readiness;
    // SAFETY: the fixture supervisor owns these backings and grants only read-only views.
    let property = unsafe { Readiness::new(context, serial)? };
    crate::subsystems::android::binder::supervise(
        policy,
        participants,
        Some((
            crate::android::binder::ManagerChannel::new(endpoint),
            property,
        )),
        Vec::new(),
        None,
        None,
        None,
    )
}

/// # Safety
/// The supervisor supplies private backings, immutable in size, and admits
/// only read-only guest mappings. Channels and identities come from the compositor.
#[doc(hidden)]
pub unsafe fn supervise_session_properties_fixture(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
    readiness: (std::os::unix::net::UnixStream, std::fs::File, std::fs::File),
    areas: std::path::PathBuf,
    private_userdata: Option<std::path::PathBuf>,
    property_participants: Vec<(std::os::unix::net::UnixStream, BinderFixturePrincipal)>,
) -> std::io::Result<()> {
    // SAFETY: this entry preserves the caller's property-area invariants.
    unsafe {
        supervise_session_with_display(
            policy,
            participants,
            readiness,
            (areas, private_userdata, None, false),
            property_participants,
            None,
            None,
        )
    }
}

// This product has no camera provider. It is scoped to a single reviewed
// SDK fixture, never inferred from a shared UID or a missing Binder lookup.
pub(super) fn visual_product(
    roles: impl Iterator<Item = BinderFixturePrincipal>,
) -> Option<crate::android::admission::AdmittedApp> {
    use BinderFixturePrincipal::*;
    let mut found = None;
    for role in roles {
        match role {
            // Every admitted app runs without a camera provider (AdmittedApp).
            VisualProbe(app) if found.is_none() => found = Some(app),
            VisualProbe(_) | ActivityProbe | HomeProbe | SystemUi => return None,
            _ => {}
        }
    }
    found
}

pub(super) fn provisioning_roles(roles: impl Iterator<Item = BinderFixturePrincipal>) -> bool {
    use BinderFixturePrincipal::*;
    let mut server = false;
    let mut shell = false;
    for role in roles {
        match role {
            SystemServer if !server => server = true,
            Shell if !shell => shell = true,
            SystemServer | Shell | ActivityProbe | VisualProbe(_) | HomeProbe | SystemUi
            | GraphicsAllocator => return false,
            _ => {}
        }
    }
    server && shell
}

/// # Safety
/// The caller owns the private fixed-size property areas for the entire session.
/// The optional display is moved exclusively to the compositor-selected participant.
#[doc(hidden)]
pub unsafe fn supervise_session_with_display(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
    readiness: (std::os::unix::net::UnixStream, std::fs::File, std::fs::File),
    storage: (
        std::path::PathBuf,
        Option<std::path::PathBuf>,
        Option<ActivityLaunch>,
        bool,
    ),
    property_participants: Vec<(std::os::unix::net::UnixStream, BinderFixturePrincipal)>,
    display: Option<(usize, crate::android::display::PrivateDisplay)>,
    artd: Option<std::os::unix::net::UnixStream>,
) -> std::io::Result<()> {
    // SAFETY: the caller owns the same fixed-size areas and exclusive display.
    unsafe {
        supervise_observed_session(
            policy,
            participants,
            readiness,
            storage,
            property_participants,
            display,
            artd,
            None,
        )
    }
}

/// # Safety
/// The caller owns the private fixed-size property areas for the entire session.
/// The optional display is moved exclusively to the compositor-selected participant.
/// The observer is borrowed only by scoped Binder workers.
pub(crate) unsafe fn supervise_observed_session(
    policy: std::os::unix::net::UnixStream,
    participants: Vec<(
        std::os::unix::net::UnixStream,
        BinderFixturePrincipal,
        Option<[std::os::fd::OwnedFd; 2]>,
    )>,
    readiness: (std::os::unix::net::UnixStream, std::fs::File, std::fs::File),
    storage: (
        std::path::PathBuf,
        Option<std::path::PathBuf>,
        Option<ActivityLaunch>,
        bool,
    ),
    property_participants: Vec<(std::os::unix::net::UnixStream, BinderFixturePrincipal)>,
    display: Option<(usize, crate::android::display::PrivateDisplay)>,
    artd: Option<std::os::unix::net::UnixStream>,
    observer: Option<
        &(dyn Fn(usize, u64, crate::subsystems::android::suspend_blocker::Observation) + Sync),
    >,
) -> std::io::Result<()> {
    use crate::subsystems::android::properties::{Readiness, SessionAreas, SessionProduct};
    let (areas, private_userdata, launch, no_metrics) = storage;
    let hosted = crate::android::binder::hosted_visual_app(
        participants.iter().map(|p| p.1),
        property_participants.iter().map(|p| p.1),
        display.as_ref(),
        launch.is_some(),
    )?;
    let (product, control) = match launch {
        None => (
            hosted.map_or(SessionProduct::Framework, SessionProduct::Visual),
            None,
        ),
        Some(ActivityLaunch::Provision(channel, offers)) => {
            if !provisioning_roles(participants.iter().map(|p| p.1)) {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            (SessionProduct::Provision, Some((channel, Some(offers))))
        }
        Some(ActivityLaunch::Visual(channel, offers)) => {
            let Some(app) =
                visual_product(participants.iter().map(|p| p.1)).filter(|_| display.is_some())
            else {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            };
            (SessionProduct::Visual(app), Some((channel, Some(offers))))
        }
        Some(ActivityLaunch::Direct(channel)) => (SessionProduct::Direct, Some((channel, None))),
        Some(ActivityLaunch::SystemHome(channel)) => {
            (SessionProduct::SystemHome, Some((channel, None)))
        }
    };
    let areas = SessionAreas::open(areas)?;
    let (endpoint, context, serial) = readiness;
    // SAFETY: the supervisor owns the fixed-size mappings.
    let properties = unsafe { Readiness::new(context, serial)? }.with_session(
        areas,
        private_userdata,
        product,
        no_metrics,
    )?;
    crate::subsystems::android::binder::supervise_observed(
        policy,
        participants,
        Some((
            crate::android::binder::ManagerChannel::new(endpoint),
            properties,
        )),
        property_participants,
        display,
        artd,
        control.map(|(launch, offers)| {
            crate::android::binder::SessionControl::Adapter(launch, offers)
        }),
        observer,
    )
}
