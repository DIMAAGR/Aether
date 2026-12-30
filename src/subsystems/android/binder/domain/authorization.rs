//! Keep capability checks directional and tied to the admitted participant.
use crate::core::constants::android::interfaces as descriptors;
use crate::core::constants::android::interfaces::APPLICATION_THREAD;
use super::*;

impl Authority {
    pub(in super::super) fn authorize_display(
        &mut self,
        principal: FixturePrincipal,
        plan: Option<AdmittedApp>,
    ) -> std::io::Result<()> {
        use std::io::ErrorKind;
        let expected = match principal {
            FixturePrincipal::SystemServer => None,
            FixturePrincipal::HostedActivity(app) => Some(app),
            _ => return Err(ErrorKind::PermissionDenied.into()),
        };
        if expected != plan
            || !self
                .policy
                .get_mut()
                .map_err(|_| ErrorKind::Other)?
                .manage_display(principal)?
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        self.hosted_windows = plan;
        Ok(())
    }

    pub(in super::super) fn require_verity_policy(&self, principal: FixturePrincipal) -> std::io::Result<()> {
        use std::io::ErrorKind;
        if self
            .policy
            .lock()
            .map_err(|_| ErrorKind::Other)?
            .enable_system_data_verity(principal)?
        {
            Ok(())
        } else {
            Err(ErrorKind::PermissionDenied.into())
        }
    }

    pub(in super::super) fn authorize_suspend_blocker(
        &self,
        principal: FixturePrincipal,
    ) -> std::io::Result<()> {
        let mut policy = self.policy.lock().map_err(|_| std::io::ErrorKind::Other)?;
        if policy.suspend_blocker(principal)? {
            Ok(())
        } else {
            Err(std::io::ErrorKind::PermissionDenied.into())
        }
    }

    /// The returned stream receives each client: its PID, then its connection.
    pub(in super::super) fn serve_lmkd(&self, principal: FixturePrincipal) -> std::io::Result<OwnedFd> {
        use std::io::ErrorKind;
        if !matches!(principal, FixturePrincipal::Lmkd) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let mut lmkd = self.lmkd.lock().map_err(|_| ErrorKind::Other)?;
        if lmkd.is_some() {
            return Err(ErrorKind::WouldBlock.into());
        }
        let (owner, service) = UnixStream::pair()?;
        owner.set_write_timeout(Some(Duration::from_secs(1)))?;
        *lmkd = Some(owner);
        Ok(service.into())
    }

    pub(in super::super) fn retire_lmkd(&self) {
        self.lmkd.lock().unwrap_or_else(|e| e.into_inner()).take();
    }

    pub(in super::super) fn authorize_zygote(&self, client: &Endpoint) -> std::io::Result<bool> {
        Ok(self.activity_launch.is_some()
            && matches!(client.principal, FixturePrincipal::SystemServer)
            && self
                .policy
                .lock()
                .map_err(|_| std::io::ErrorKind::Other)?
                .reach_zygote()?)
    }

    pub(in super::super) fn connect_lmkd(&self, client: &Endpoint) -> std::io::Result<OwnedFd> {
        use std::io::ErrorKind;
        if !self
            .policy
            .lock()
            .map_err(|_| ErrorKind::Other)?
            .reach_lmkd(client.principal)?
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let mut lmkd = self.lmkd.lock().map_err(|_| ErrorKind::Other)?;
        let service = lmkd.as_mut().ok_or(ErrorKind::NotConnected)?;
        let (served, connection) = UnixStream::pair()?;
        let served = File::from(OwnedFd::from(served));
        let sent = service
            .write_all(&client.pid.to_le_bytes())
            .and_then(|()| unix_rights::send_marked_file(service.as_fd(), &served));
        if sent.is_err() {
            // A partial message would be read as part of the next client.
            lmkd.take();
            return Err(ErrorKind::NotConnected.into());
        }
        Ok(connection.into())
    }

    pub(in super::super) fn admit_process(
        &self,
        principal: FixturePrincipal,
        pid: i32,
    ) -> std::io::Result<Member> {
        use std::io::ErrorKind;
        if !matches!(principal, FixturePrincipal::Lmkd) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let member = self.members.find(pid).ok_or(ErrorKind::NotConnected)?;
        let mut policy = self.policy.lock().map_err(|_| ErrorKind::Other)?;
        if member.principal.is_host_service() || !policy.end_process(member.principal)? {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Ok(member)
    }

    pub(in super::super) fn authorize_artd_start(&self) -> std::io::Result<bool> {
        use std::io::ErrorKind;
        if !self.manager_is_listening() {
            return Ok(false);
        }
        let session = self
            .readiness
            .as_ref()
            .ok_or(ErrorKind::PermissionDenied)?
            .lock()
            .map_err(|_| ErrorKind::Other)?;
        let target = session
            .artd_control_context()
            .ok_or(ErrorKind::PermissionDenied)?;
        self.policy
            .lock()
            .map_err(|_| ErrorKind::Other)?
            .set_property(FixturePrincipal::ServiceManager, target)
    }

    pub(in super::super) fn set_session_property(
        &self,
        identity: FixturePrincipal,
        name: &[u8],
        value: &[u8],
        durable: bool,
    ) -> u32 {
        use std::io::ErrorKind;
        self.readiness
            .as_ref()
            .and_then(|session| session.lock().ok())
            .map_or(0x0024, |mut session| {
                let authorize = |target: &str| {
                    self.policy
                        .lock()
                        .map_err(|_| ErrorKind::Other)?
                        .set_property(identity, target)
                };
                // Init's power command is accepted only from the SystemServer,
                // whose ShutdownThread writes it last. Other callers keep the
                // failure of a session without init actions.
                if name == crate::subsystems::android::properties::POWER_CONTROL.as_bytes() {
                    return if matches!(identity, FixturePrincipal::SystemServer) && durable {
                        session.request_power(value, authorize)
                    } else {
                        0x0024
                    };
                }
                session.set(name, value, durable, authorize)
            })
    }
}

/// Two processes of apps: of the same one, or of another behind its bridge.
pub(super) fn apps(one: FixturePrincipal, other: FixturePrincipal) -> bool {
    let app = |principal| {
        matches!(
            principal,
            FixturePrincipal::VisualProbe(_) | FixturePrincipal::OtherApp(_)
        )
    };
    app(one) && app(other)
}

/// Request-side admission for `parcel.shared`: app-to-app sharing, plus
/// synchronous `IPackageInstallerSession.write(fd)` into the hosted authority.
pub(super) fn allows_shared_request(
    sender: FixturePrincipal,
    recipient: FixturePrincipal,
    node: u64,
    code: u32,
    flags: u32,
) -> bool {
    apps(sender, recipient)
        || (flags & super::parcel::ONE_WAY == 0
            && matches!(recipient, FixturePrincipal::HostedActivity(_))
            && crate::android::activity::authority::is_session_write(node, code))
}

pub(super) fn font_binding(
    sender: FixturePrincipal,
    recipient: FixturePrincipal,
    code: u32,
    flags: u32,
    bytes: &[u8],
) -> bool {
    let mut input = super::wire::Reader::new(bytes);
    activity_region_peers(recipient, sender)
        && code == crate::android::activity::bind::BIND_APPLICATION
        && flags & super::parcel::ONE_WAY != 0
        && input.interface(APPLICATION_THREAD).is_ok()
        && input.string().is_ok_and(|process| match recipient {
            FixturePrincipal::VisualProbe(app) if app.has_declared_processes() => {
                // ADR 110: trust only the exact process names declared in the
                // signed manifest bound to this session, never a string prefix.
                process == app.package() || app.declares_process(&process)
            }
            FixturePrincipal::VisualProbe(app) => {
                // Fixed catalog rows without a dynamic manifest list admit their
                // package process and private `:sub` processes.
                process == app.package()
                    || app.declares_process(&process)
                    || process
                        .strip_prefix(app.package())
                        .is_some_and(|rest| rest.starts_with(':'))
            }
            _ => process == recipient.name(),
        })
}

pub(super) fn allows_withheld(target: FixturePrincipal, node: u64, code: u32) -> bool {
    use crate::android::activity::authority::{
        ACTIVITY_MANAGER_NODE, FIRST_FACADE_NODE, SET_SERVICE_FOREGROUND,
    };
    matches!(target, FixturePrincipal::HostedActivity(_))
        && (node >= FIRST_FACADE_NODE
            || (node == ACTIVITY_MANAGER_NODE && code == SET_SERVICE_FOREGROUND))
}

pub(super) fn window_peers(
    hosted: Option<AdmittedApp>,
    client: FixturePrincipal,
    owner: FixturePrincipal,
) -> bool {
    use FixturePrincipal::*;
    match hosted {
        Some(app) => {
            matches!((client, owner), (VisualProbe(actual), SurfaceFlinger) if actual == app)
        }
        None => {
            matches!(owner, SystemServer)
                && matches!(
                    client,
                    SystemUi | ActivityProbe | HomeProbe | VisualProbe(_)
                )
        }
    }
}

/// `IContentProvider.openFile`, from the authority to the app it hosts.
pub(super) fn provider_file(
    sender: FixturePrincipal,
    receiver: FixturePrincipal,
    code: u32,
    flags: u32,
    bytes: &[u8],
) -> bool {
    code == 14
        && flags & super::parcel::ONE_WAY == 0
        && matches!(sender, FixturePrincipal::HostedActivity(_))
        && activity_region_peers(receiver, sender)
        && super::wire::Reader::new(bytes)
            .interface(descriptors::CONTENT_PROVIDER)
            .is_ok()
}

pub(super) fn window_add(
    hosted: Option<AdmittedApp>,
    sender: FixturePrincipal,
    receiver: FixturePrincipal,
    flags: u32,
    code: u32,
    bytes: &[u8],
) -> bool {
    code == 2
        && flags & super::parcel::ONE_WAY == 0
        && window_peers(hosted, sender, receiver)
        && super::wire::Reader::new(bytes)
            .interface(descriptors::WINDOW_SESSION)
            .is_ok()
}

pub(super) fn profile_request(bytes: &[u8], principal: FixturePrincipal) -> std::io::Result<bool> {
    let mut input = super::wire::Reader::new(bytes);
    input.interface(descriptors::GRAPHICS_STATS)?;
    let package = input.string()?;
    Ok(matches!(
        principal,
        FixturePrincipal::ActivityProbe | FixturePrincipal::VisualProbe(_)
    ) && package == principal.name())
}

// A synchronous IVold call is the sole storage exception. Ordinary
// Binder call and object transfer policy still apply after this check.
pub(super) fn hosted_storage_call(
    sender: FixturePrincipal,
    receiver: FixturePrincipal,
    node: u64,
    code: u32,
    flags: u32,
    parcel: &Parcel,
) -> bool {
    matches!(
        (sender, receiver),
        (FixturePrincipal::HostedActivity(_), FixturePrincipal::Vold)
    ) && node == super::super::host_service::NODE
        && flags == (super::parcel::ACCEPT_FDS | super::parcel::CLEAR_BUF)
        && crate::android::vold::matches_storage_request(code, parcel)
}

// The framework SID is needed for the original Service Manager policy.
// It never makes a host activity endpoint a general system_server peer.
// Keep the ordinary Binder and descriptor policy checks after this filter.
pub(super) fn activity_peers(sender: FixturePrincipal, receiver: FixturePrincipal) -> bool {
    use FixturePrincipal::*;
    match (sender, receiver) {
        (HostedActivity(app), VisualProbe(client)) | (VisualProbe(client), HostedActivity(app)) => {
            app == client
        }
        (HostedActivity(_), ServiceManager | SurfaceFlinger)
        | (SurfaceFlinger, HostedActivity(_)) => true,
        // The other app reaches what any app reaches: the activity service,
        // the Service Manager that names it and what this app gives it.
        (HostedActivity(_), OtherApp(_)) | (OtherApp(_), HostedActivity(_)) => true,
        (HostedActivity(_), _) | (_, HostedActivity(_)) => false,
        (OtherApp(_), ServiceManager | VisualProbe(_)) | (VisualProbe(_), OtherApp(_)) => true,
        (OtherApp(_), _) | (_, OtherApp(_)) => false,
        _ => true,
    }
}

pub(super) fn activity_region_peers(client: FixturePrincipal, owner: FixturePrincipal) -> bool {
    use FixturePrincipal::*;
    match owner {
        SystemServer => matches!(
            client,
            SystemUi | ActivityProbe | HomeProbe | VisualProbe(_)
        ),
        HostedActivity(app) => matches!(client, VisualProbe(actual) if actual == app),
        _ => false,
    }
}

pub(super) fn settings_request(
    client: FixturePrincipal,
    owner: FixturePrincipal,
    node: u64,
    code: u32,
    flags: u32,
    bytes: &[u8],
) -> bool {
    if code != 21 || flags & super::parcel::ONE_WAY != 0 || !activity_region_peers(client, owner) {
        return false;
    }
    let hosted = matches!(owner, FixturePrincipal::HostedActivity(_));
    if hosted && node != crate::android::activity::authority::SETTINGS_NODE {
        return false;
    }
    let Ok((method, tail)) = settings_method(bytes) else {
        return false;
    };
    // One generation region per table. The provider itself refuses the keys
    // the caller cannot read, on either side.
    if matches!(method.as_str(), "GET_global" | "GET_secure" | "GET_system") {
        return true;
    }
    if hosted {
        return matches!(client, FixturePrincipal::VisualProbe(_))
            && method == "LIST_config"
            && crate::android::settings::tracked_config_request(tail);
    }
    method == "LIST_config"
        && (matches!(client, FixturePrincipal::VisualProbe(_))
            || (matches!(client, FixturePrincipal::ActivityProbe)
                && crate::android::settings::tracked_textclassifier_request(tail)))
}

// IContentProvider.call writes AttributionSourceState as a sized Parcelable
// before the authority and method. Android still validates the attribution
// and enforces access to the requested setting inside the original provider.
fn settings_method(bytes: &[u8]) -> std::io::Result<(String, super::wire::Reader<'_>)> {
    let mut input = super::wire::Reader::new(bytes);
    input.interface(descriptors::CONTENT_PROVIDER)?;
    let size = input.i32()?;
    if size < 8 || size % 4 != 0 {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    input.take((size - 4) as usize)?;
    if input.string()? != "settings" {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok((input.string()?, input))
}
