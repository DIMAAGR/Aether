//! Each worker acts through its own connection, never through a borrowed principal.
use super::*;

impl Domain {
    pub(crate) fn new(channel: UnixStream, principal: FixturePrincipal) -> std::io::Result<Self> {
        Ok(Self {
            principal,
            owner: ContextOwner::Local(Box::new(Authority::new(channel, None)?)),
        })
    }

    pub(crate) fn remote(
        channel: UnixStream,
        principal: FixturePrincipal,
    ) -> std::io::Result<Self> {
        Ok(Self {
            principal,
            owner: ContextOwner::Remote(Arc::new(RemoteContext::new(channel)?)),
        })
    }

    /// The private channel of a hosted process. The authority itself has none.
    fn connected(&self) -> std::io::Result<&RemoteContext> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        Ok(remote)
    }

    pub(crate) fn require_manager_policy(&self) -> std::io::Result<()> {
        match &self.owner {
            ContextOwner::Local(local) => local.require_manager_policy(self.principal),
            ContextOwner::Remote(remote) => remote.require_manager_policy(),
        }
    }

    pub(crate) fn security_context(&self) -> &'static str {
        self.principal.context()
    }

    pub(crate) fn network_control(
        &self,
        request: crate::android::netd::control::Request,
    ) -> std::io::Result<u64> {
        self.connected()?.network_control(request)
    }

    pub(crate) fn is_artd(&self) -> bool {
        matches!(self.principal, FixturePrincipal::Artd)
    }

    pub(crate) fn is_activity_probe(&self) -> bool {
        matches!(
            self.principal,
            FixturePrincipal::ActivityProbe | FixturePrincipal::VisualProbe(_)
        )
    }

    pub(crate) fn probe_package(&self) -> Option<&'static str> {
        self.is_activity_probe().then(|| self.principal.name())
    }

    pub(crate) fn is_system_server(&self) -> bool {
        matches!(self.principal, FixturePrincipal::SystemServer)
    }

    pub(crate) fn uid(&self) -> u32 {
        self.principal.uid()
    }

    pub(crate) fn compute_access(&self, tid: i64, request: &[u8]) -> std::io::Result<Vec<u8>> {
        match &self.owner {
            ContextOwner::Local(local) => local.compute_access(request, self.principal, None),
            ContextOwner::Remote(remote) => remote.compute_access(tid, request),
        }
    }

    /// Authorize a host-composed resource before running the admitted guest.
    pub(crate) fn require_initial_access(
        &self,
        target: &str,
        class: u16,
        required: u32,
    ) -> std::io::Result<()> {
        use std::io::ErrorKind;
        if !crate::platforms::process::is_initial_thread() {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let tid = i64::from(crate::platforms::process::pid());
        if !self.permits(tid, target, class, required)? {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    /// Ask the session policy for one access of the admitted process.
    pub(crate) fn permits(
        &self,
        tid: i64,
        target: &str,
        class: u16,
        required: u32,
    ) -> std::io::Result<bool> {
        Ok(self.access_vector(tid, target, class)? & required == required)
    }

    /// Every permission of a class the policy gives the process on a label.
    pub(crate) fn access_vector(&self, tid: i64, target: &str, class: u16) -> std::io::Result<u32> {
        let query = format!("{} {target} {class} ffffffff", self.security_context());
        let response = self.compute_access(tid, query.as_bytes())?;
        std::str::from_utf8(&response)
            .ok()
            .and_then(|text| text.split_whitespace().next())
            .and_then(|word| u32::from_str_radix(word, 16).ok())
            .ok_or_else(|| std::io::ErrorKind::InvalidData.into())
    }

    pub(crate) fn display_descriptor(&self) -> std::io::Result<[u8; 32]> {
        self.connected()?.display_descriptor()
    }

    pub(crate) fn require_verity_policy(&self) -> std::io::Result<()> {
        match &self.owner {
            ContextOwner::Remote(remote) => remote.require_verity_policy(),
            ContextOwner::Local(local) => local.require_verity_policy(self.principal),
        }
    }

    pub(crate) fn watch_display(&self) -> std::io::Result<std::fs::File> {
        self.connected()?.watch_display()
    }

    pub(crate) fn connect_display_vsync(&self) -> std::io::Result<std::os::unix::net::UnixStream> {
        self.connected()?.connect_display_vsync()
    }

    pub(crate) fn display_refresh_hz(&self) -> std::io::Result<u32> {
        self.connected()?.display_refresh_hz()
    }

    pub(crate) fn has_suspend_authority(&self) -> bool {
        matches!(&self.owner, ContextOwner::Remote(_))
    }

    pub(crate) fn suspend_blocker(&self, acquire: bool, name: &[u8]) -> std::io::Result<()> {
        self.connected()?.suspend_blocker(acquire, name)
    }

    pub(crate) fn connect_zygote(&self) -> std::io::Result<UnixStream> {
        self.connected()?.connect_zygote()
    }

    /// Connect to the lmkd of the session, as `/dev/socket/lmkd` does.
    pub(crate) fn connect_lmkd(&self) -> std::io::Result<UnixStream> {
        self.connected()?.connect_lmkd()
    }

    /// Become the lmkd of the session and receive its clients.
    pub(crate) fn serve_lmkd(&self) -> std::io::Result<UnixStream> {
        self.connected()?.serve_lmkd()
    }

    /// Ask for a process of the session by the PID a client gave to lmkd.
    pub(crate) fn admit_process(&self, pid: i32) -> std::io::Result<AdmittedProcess> {
        self.connected()?.admit_process(pid)
    }

    pub(crate) fn submit_parcel(
        &self,
        tid: i64,
        reply: bool,
        handle: u32,
        code: u32,
        flags: u32,
        parcel: &Parcel,
    ) -> std::io::Result<()> {
        self.connected()?
            .submit_parcel(tid, reply, handle, code, flags, parcel)
    }

    pub(crate) fn thread_exit(&self, tid: i64) -> std::io::Result<()> {
        match &self.owner {
            ContextOwner::Local(_) => Ok(()),
            ContextOwner::Remote(remote) => remote.thread_exit(tid),
        }
    }

    pub(crate) fn acknowledge(&self, binder: u64, cookie: u64, kind: u8) -> std::io::Result<()> {
        self.connected()?.acknowledge(binder, cookie, kind)
    }

    pub(in super::super) fn acknowledge_acquired(
        &self,
        binder: u64,
        cookie: u64,
        acquire: u8,
    ) -> std::io::Result<()> {
        use super::super::{STRONG, WEAK};
        for kind in [WEAK, STRONG] {
            if acquire & kind != 0 {
                self.acknowledge(binder, cookie, kind)?;
            }
        }
        Ok(())
    }

    pub(in super::super) fn disconnect(&self) {
        if let ContextOwner::Remote(remote) = &self.owner {
            remote.disconnect();
        }
    }

    pub(crate) fn retire(&self, binder: u64, force: bool) -> std::io::Result<bool> {
        self.connected()?.retire(binder, force)
    }

    pub(crate) fn free_buffer(&self, slot: u32) -> std::io::Result<()> {
        match &self.owner {
            ContextOwner::Remote(remote) => remote.free_buffer(slot),
            ContextOwner::Local(_) => Ok(()),
        }
    }

    pub(crate) fn node_counts(&self, handle: u32) -> std::io::Result<(u32, u32)> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        };
        remote.node_counts(handle)
    }

    pub(crate) fn change_reference(&self, handle: u32, operation: u8) -> std::io::Result<()> {
        self.connected()?.change_reference(handle, operation)
    }

    pub(crate) fn death_notification(
        &self,
        request: bool,
        handle: Option<u32>,
        cookie: u64,
    ) -> std::io::Result<()> {
        self.connected()?
            .death_notification(request, handle, cookie)
    }

    /// Hold the reference until its death subscription is cleared.
    pub(in super::super) fn retain_and_watch(
        &self,
        handle: u32,
        cookie: u64,
    ) -> std::io::Result<()> {
        use crate::core::constants::android::binder::{RELEASE, RETAIN};
        self.change_reference(handle, RETAIN)?;
        let watching = self.death_notification(true, Some(handle), cookie);
        if watching.is_err() {
            self.change_reference(handle, RELEASE)?;
        }
        watching
    }

    pub(in super::super) fn unwatch_and_release(
        &self,
        handle: u32,
        cookie: u64,
        died: bool,
    ) -> std::io::Result<()> {
        use crate::core::constants::android::binder::RELEASE;
        if died {
            self.death_notification(false, None, cookie)?;
        }
        self.death_notification(false, Some(handle), cookie)?;
        self.change_reference(handle, RELEASE)
    }

    pub(crate) fn transport_looper_entered(&self) -> std::io::Result<()> {
        match &self.owner {
            ContextOwner::Local(_) => Ok(()),
            ContextOwner::Remote(remote) => remote.looper_entered(),
        }
    }

    pub(crate) fn receive_parcel(
        &self,
        tid: i64,
        slot: u32,
        nodes_only: bool,
    ) -> std::io::Result<Option<Delivery>> {
        self.connected()?
            .receive_parcel(tid, slot, nodes_only, false)
    }

    /// Native services with no independent event source sleep until the
    /// broker closes the notification pipe. Never hold the RPC lock across
    /// this wait. A wakeup grants nothing: retry eligibility at the broker.
    pub(in super::super) fn receive_native(
        &self,
        tid: i64,
        slot: u32,
        host: Option<HostEvent<'_>>,
    ) -> std::io::Result<Option<Delivery>> {
        use std::io::{ErrorKind, Read};
        let remote = self.connected()?;
        loop {
            let message = remote.receive_parcel(tid, slot, false, true)?;
            let Some(Delivery::Wait(mut signal)) = message else {
                return Ok(message);
            };
            if let Some(fd) = host
                && host_ready(signal.as_fd(), fd)?
            {
                // The service consumes the event before the next receive.
                // A simultaneous Binder wakeup leaves the work in the inbox.
                return Ok(None);
            }
            loop {
                match signal.read(&mut [0]) {
                    Ok(0) => break,
                    Ok(_) => return Err(ErrorKind::InvalidData.into()),
                    Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                    Err(error) => return Err(error),
                }
            }
        }
    }

    /// Every Linux reader waits outside the channel, whatever its process:
    /// the thread that owes a reply shares that channel (ADR 051).
    pub(crate) fn receive_or_wait(&self, tid: i64, slot: u32) -> std::io::Result<Option<Delivery>> {
        self.connected()?.receive_parcel(tid, slot, false, true)
    }

    pub(crate) fn install_context(&self, node: ContextNode) -> Result<Lease, ContextError> {
        match &self.owner {
            ContextOwner::Local(authority) => authority.install_context(node, self.principal, None),
            ContextOwner::Remote(remote) => {
                remote.install(node)?;
                Ok(Lease::Remote {
                    _connection: RemoteLease(Arc::clone(remote)),
                })
            }
        }
    }
}
