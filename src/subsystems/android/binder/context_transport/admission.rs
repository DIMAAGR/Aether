//! Authority for the hosted activity and its visual client in one supervision attempt.
use super::FixturePrincipal;
use crate::android::admission::AdmittedApp;
use std::io;

/// A missing preview client matters only when the compositor takes a
/// preview stream. Reference sessions without a stream may have any count.
pub(super) struct Selected {
    pub(super) hosted: Option<AdmittedApp>,
    pub(super) preview: Option<AdmittedApp>,
}

// The supervisor owns this immutable roster. The grant is not part of it:
// validation of the live display must still run for every selection.
fn classify(
    roles: impl Iterator<Item = FixturePrincipal>,
    display_index: Option<usize>,
) -> io::Result<Selected> {
    use FixturePrincipal::*;
    let mut owner = None;
    let mut client = None;
    let mut multiple = false;
    let mut reference = false;
    for (index, role) in roles.enumerate() {
        match role {
            HostedActivity(app) => {
                if owner.replace(app).is_some()
                    || display_index.is_some_and(|target| target != index)
                {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
            }
            VisualProbe(app) => multiple |= client.replace(app).is_some(),
            SystemServer | ActivityProbe | HomeProbe | SystemUi | SurfaceFlinger => {
                reference = true
            }
            _ => {}
        }
    }
    let preview = if multiple { None } else { client };
    if owner.is_some() && (reference || preview != owner) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(Selected {
        hosted: owner,
        preview,
    })
}

// Keep the role-only contract independently observable without a live grant.
#[cfg(test)]
pub(super) fn validate_activity_roles(
    roles: impl Iterator<Item = FixturePrincipal>,
) -> io::Result<Option<AdmittedApp>> {
    Ok(classify(roles, None)?.hosted)
}

/// Select the visual product before any property mutation. Check again
/// when consuming the display, since revocation can race preparation.
pub(crate) fn hosted_visual_app(
    roles: impl Iterator<Item = FixturePrincipal>,
    property_roles: impl Iterator<Item = FixturePrincipal>,
    display: Option<&(usize, crate::android::display::PrivateDisplay)>,
    managed_launch: bool,
) -> io::Result<Option<AdmittedApp>> {
    Ok(select_visual(roles, property_roles, display, managed_launch)?.hosted)
}

pub(super) fn select_visual(
    roles: impl Iterator<Item = FixturePrincipal>,
    mut property_roles: impl Iterator<Item = FixturePrincipal>,
    display: Option<&(usize, crate::android::display::PrivateDisplay)>,
    managed_launch: bool,
) -> io::Result<Selected> {
    use FixturePrincipal::{HostedActivity, SystemServer};
    let selection = classify(roles, display.map(|(index, _)| *index))?;
    let Some(app) = selection.hosted else {
        return Ok(selection);
    };
    let (_, grant) = display.ok_or(io::ErrorKind::PermissionDenied)?;
    if managed_launch
        || grant.windows.as_ref().map(|plan| plan.app) != Some(app)
        || property_roles.any(|role| matches!(role, SystemServer | HostedActivity(_)))
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if !grant.active() {
        return Err(io::ErrorKind::NotConnected.into());
    }
    Ok(selection)
}

#[cfg(test)]
mod reconstrucao_papeis {
    use super::{FixturePrincipal::*, hosted_visual_app, validate_activity_roles};
    use crate::android::{
        activity::authority::captured_start, display::DisplayConfiguration,
        visual_fixture::VisualFixture,
    };
    use std::{cell::Cell, io};

    #[test]
    fn one_pass_preserves_display_ownership_and_revocation() -> io::Result<()> {
        let app = VisualFixture::Counter.app();
        let other = crate::android::admission::AdmittedApp::all()
            .find(|p| *p != app)
            .unwrap();
        let host = HostedActivity(app);
        let client = VisualProbe(app);
        let denied = io::ErrorKind::PermissionDenied;
        for conflict in [
            SystemServer,
            ActivityProbe,
            HomeProbe,
            SystemUi,
            SurfaceFlinger,
        ] {
            for roles in [[conflict, client, host], [host, client, conflict]] {
                assert_eq!(
                    validate_activity_roles(roles.into_iter())
                        .unwrap_err()
                        .kind(),
                    denied
                );
            }
        }
        for roles in [
            [client, client, host],
            [client, host, host],
            [host, VisualProbe(other), ServiceManager],
            [ServiceManager, host, Shell],
        ] {
            assert_eq!(
                validate_activity_roles(roles.into_iter())
                    .unwrap_err()
                    .kind(),
                denied
            );
        }
        // A reference session does not have a hosted owner.
        assert_eq!(
            validate_activity_roles([SystemServer, client, client].into_iter())?,
            None
        );

        let mut start = captured_start();
        start.bind.services.clear();
        let screen = DisplayConfiguration::new(1080, 2400, 420)?;
        let mut grant = (2, crate::display::private_display(screen)?);
        start.prepare_windows(app, &mut grant.1, false)?;
        let roles = [ServiceManager, client, host, Shell];
        let visits = Cell::new(0);
        let properties = Cell::new(0);
        let choose =
            |grant: &(usize, crate::android::display::PrivateDisplay), property, managed| {
                visits.set(0);
                properties.set(0);
                hosted_visual_app(
                    roles.into_iter().inspect(|_| visits.set(visits.get() + 1)),
                    [property]
                        .into_iter()
                        .inspect(|_| properties.set(properties.get() + 1)),
                    Some(grant),
                    managed,
                )
            };
        let result = choose(&grant, ServiceManager, false)?;
        assert_eq!(result, Some(app));
        let count = visits.get();
        assert_eq!(properties.get(), 1);
        assert_eq!(
            choose(&grant, SystemServer, false).unwrap_err().kind(),
            denied
        );
        assert_eq!(
            choose(&grant, ServiceManager, true).unwrap_err().kind(),
            denied
        );
        assert_eq!(properties.get(), 0);
        grant.0 = 1;
        assert_eq!(
            choose(&grant, ServiceManager, false).unwrap_err().kind(),
            denied
        );
        assert_eq!(properties.get(), 0);
        grant.0 = 2;
        grant.1.revocation().revoke();
        assert_eq!(
            choose(&grant, ServiceManager, false).unwrap_err().kind(),
            io::ErrorKind::NotConnected
        );
        println!(
            "roles={} visited={} revoked={}",
            roles.len(),
            count,
            visits.get()
        );
        assert_eq!((count, visits.get()), (roles.len(), roles.len()));
        Ok(())
    }
}

#[cfg(test)]
mod reconstrucao_preview {
    use super::{FixturePrincipal::*, select_visual};
    use crate::android::visual_fixture::VisualFixture;
    use std::{cell::Cell, io};

    #[test]
    fn preview_uses_the_initial_roster_without_rescanning() -> io::Result<()> {
        let app = VisualFixture::Counter.app();
        let client = VisualProbe(app);
        let visits = Cell::new(0);
        for (roles, expected) in [
            ([ServiceManager, SystemServer, client, Shell], Some(app)),
            ([SystemServer, client, ServiceManager, client], None),
            ([ServiceManager, SystemServer, Shell, HomeProbe], None),
        ] {
            let selected = select_visual(
                roles.into_iter().inspect(|_| visits.set(visits.get() + 1)),
                std::iter::empty(),
                None,
                false,
            )?;
            assert_eq!(selected.hosted, None);
            assert_eq!(selected.preview, expected);
        }
        println!(
            "three reference sessions of four participants: {} visits",
            visits.get()
        );
        assert_eq!(visits.get(), 12);
        Ok(())
    }
}
