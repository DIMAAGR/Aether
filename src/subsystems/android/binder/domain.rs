//! Posse do nó de contexto e mediação de transações em um domínio Binder.

use super::{
    context_transport::RemoteContext,
    first_use::FirstUse,
    host_service::HostEvent,
    members::{Member, Members},
    offers::{Offer, PackageOffers},
    parcel::{Caller, Delivery, Endpoint, FLAT_BINDER_FLAG_ACCEPTS_FDS, Incoming, Message, Parcel},
    policy::{FixturePrincipal, Policy},
    reference_capture::ReferenceCapture,
    transaction_count::TransactionCount,
};
use crate::{
    android::admission::AdmittedApp,
    platforms::{process_identity::ProcessIdentity, unix_rights},
    subsystems::android::properties::Readiness,
};
use std::{
    fs::File,
    io::Write,
    os::{
        fd::{AsFd, OwnedFd},
        unix::net::UnixStream,
    },
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

fn host_ready(signal: std::os::fd::BorrowedFd<'_>, host: HostEvent<'_>) -> std::io::Result<bool> {
    use crate::platforms::fd_events::{Interest, poll};
    use std::io::ErrorKind;
    const SLOTS: usize = 1 + crate::android::display::MAX_WINDOWS;
    let mut extra = [None; SLOTS];
    let (fd, disconnect, deadline) = match host {
        HostEvent::Readable(fd) => (fd, false, None),
        HostEvent::Disconnect(fd) => (fd, true, None),
        HostEvent::DisconnectUntil(fd, limit) => (fd, true, Some(limit)),
        HostEvent::Display {
            display,
            preview,
            input,
            deadline,
        } => {
            extra[0] = preview;
            extra[1..].copy_from_slice(&input);
            (display, true, deadline)
        }
        HostEvent::Activity {
            display,
            finish,
            storage,
            choice,
            notices,
            media,
            network,
            pages,
            packages,
            deadline,
        } => {
            extra[0] = Some(finish);
            extra[1] = storage;
            extra[2] = choice;
            extra[3] = notices;
            extra[4] = media;
            extra[5] = network;
            extra[6] = pages;
            extra[7] = packages;
            (display, true, deadline)
        }
    };
    // Only live endpoints enter poll. Activity storage retains slot 3.
    let mut fds = [fd; SLOTS + 2];
    fds[0] = signal;
    let mut count = 2;
    for descriptor in extra.into_iter().flatten() {
        fds[count] = descriptor;
        count += 1;
    }
    let interests = fds.map(|fd| Interest {
        fd,
        read: true,
        write: false,
    });
    let interests = &interests[..count];
    loop {
        let ready = match poll(
            interests,
            deadline.map(|limit| limit.saturating_duration_since(std::time::Instant::now())),
        ) {
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            result => result?,
        };
        if ready.iter().any(|r| r.error || r.invalid) || (ready[1].hangup && !disconnect) {
            return Err(ErrorKind::InvalidData.into());
        }
        // The storage owner never sends another byte after preparation.
        // Revocation outranks concurrent Binder traffic or a finish request.
        if matches!(
            host,
            HostEvent::Activity {
                storage: Some(_),
                ..
            }
        ) && ready.get(3).is_some_and(|r| r.read || r.hangup)
        {
            return Err(ErrorKind::ConnectionAborted.into());
        }
        return Ok(
            deadline.is_some_and(|limit| std::time::Instant::now() >= limit)
                || ready[1..].iter().any(|r| r.read || r.hangup),
        );
    }
}

#[test]
fn native_event_and_broker_close_remain_observable_together() {
    use crate::platforms::fd_events::{pipe, read_marker, write_marker};
    let [signal, broker] = pipe(false).map_err(std::io::Error::from).unwrap();
    let [host, writer] = pipe(true).map_err(std::io::Error::from).unwrap();
    let [display, owner] = pipe(true).map_err(std::io::Error::from).unwrap();
    let (grant, retire) = UnixStream::pair().unwrap();
    let event = |deadline| HostEvent::Activity {
        display: display.as_fd(),
        finish: host.as_fd(),
        storage: Some(grant.as_fd()),
        choice: None,
        notices: None,
        media: None,
        network: None,
        pages: None,
        packages: None,
        deadline,
    };
    assert!(host_ready(signal.as_fd(), event(Some(std::time::Instant::now()))).unwrap());
    let ready = || host_ready(signal.as_fd(), HostEvent::Readable(host.as_fd()));
    let deadline = std::time::Instant::now() + Duration::from_millis(2);
    assert!(
        host_ready(
            signal.as_fd(),
            HostEvent::DisconnectUntil(host.as_fd(), deadline)
        )
        .unwrap()
    );
    assert!(std::time::Instant::now() >= deadline);
    let (response, mut app) = UnixStream::pair().unwrap();
    app.write_all(b"r").unwrap();
    for preview in [None, Some(host.as_fd())] {
        assert!(
            host_ready(
                signal.as_fd(),
                HostEvent::Display {
                    display: display.as_fd(),
                    preview,
                    input: std::array::from_fn(|i| if i == 0 {
                        Some(response.as_fd())
                    } else {
                        None
                    }),
                    deadline: None
                }
            )
            .unwrap()
        );
    }
    // Keep Binder readable. If the modal descriptor is skipped, poll
    // returns immediately for Binder alone and host_ready must be false.
    write_marker(broker.as_fd()).unwrap();
    let (quiet, _peer) = UnixStream::pair().unwrap();
    for preview in [None, Some(host.as_fd())] {
        for base in [None, Some(quiet.as_fd())] {
            assert!(
                host_ready(
                    signal.as_fd(),
                    HostEvent::Display {
                        display: display.as_fd(),
                        preview,
                        input: std::array::from_fn(|i| match i {
                            0 => base,
                            n if n + 1 == crate::android::display::MAX_WINDOWS =>
                                Some(response.as_fd()),
                            _ => None,
                        }),
                        deadline: None
                    }
                )
                .unwrap()
            );
        }
    }
    assert!(
        !host_ready(
            signal.as_fd(),
            HostEvent::Display {
                display: display.as_fd(),
                preview: None,
                input: std::array::from_fn(|i| if i == 0 { Some(quiet.as_fd()) } else { None }),
                deadline: None
            }
        )
        .unwrap()
    );
    read_marker(signal.as_fd()).unwrap();
    write_marker(writer.as_fd()).unwrap();
    assert!(ready().unwrap());
    drop(broker);
    assert!(ready().unwrap());
    read_marker(host.as_fd()).unwrap();
    assert!(!ready().unwrap());
    assert!(!host_ready(signal.as_fd(), event(None)).unwrap());
    drop(owner);
    assert!(host_ready(signal.as_fd(), event(None)).unwrap());
    retire.shutdown(std::net::Shutdown::Write).unwrap();
    assert_eq!(
        host_ready(signal.as_fd(), event(None)).unwrap_err().kind(),
        std::io::ErrorKind::ConnectionAborted
    );
    drop(writer);
    crate::shared::testing::eventually(|| ready().is_err());
    assert!(host_ready(signal.as_fd(), HostEvent::Disconnect(host.as_fd())).unwrap());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContextNode {
    pub binder: u64,
    pub cookie: u64,
    pub flags: u32,
}

pub(crate) enum ContextError {
    Busy,
    Denied,
    DifferentUid,
    PolicyUnavailable,
}

struct Context {
    last_uid: Option<u32>,
    node: Weak<ContextNode>,
    endpoint: Weak<Endpoint>,
}

enum ContextOwner {
    Local(Box<Authority>),
    Remote(Arc<RemoteContext>),
}

pub(crate) enum Lease {
    Local { _node: Arc<ContextNode> },
    Remote { _connection: RemoteLease },
}

pub(crate) struct RemoteLease(Arc<RemoteContext>);

impl Drop for RemoteLease {
    fn drop(&mut self) {
        self.0.release();
    }
}

/// Autoridade compartilhada do domínio experimental, fora dos workers.
pub(super) struct Authority {
    #[cfg(feature = "keystore")]
    pub(super) startup: Option<Box<super::startup::Startup>>,
    first_use: Option<Box<FirstUse>>,
    transactions: Option<Box<TransactionCount>>,
    capture: Option<Box<ReferenceCapture>>,
    pub(super) package_offers: Option<Mutex<PackageOffers>>,
    // Only a domain composed with hosted windows can select an app here.
    hosted_windows: Option<AdmittedApp>,
    policy: Mutex<Policy>,
    context: Mutex<Context>,
    readiness: Option<Mutex<Readiness>>,
    pub(super) members: Members,
    pub(super) activity_launch: Option<UnixStream>,
    pub(super) network: crate::android::netd::control::Control,
    // Where the lmkd of the session receives its clients.
    lmkd: Mutex<Option<UnixStream>>,
}

impl Authority {
    pub(super) fn new(channel: UnixStream, readiness: Option<Readiness>) -> std::io::Result<Self> {
        let mut broker = Self::direct(channel, readiness)?;
        broker.first_use = FirstUse::enabled();
        broker.transactions = TransactionCount::enabled();
        broker.capture = ReferenceCapture::enabled();
        Ok(broker)
    }

    #[cfg(feature = "keystore")]
    pub(super) fn observe(&mut self, output: File, count: bool) {
        self.first_use = Some(FirstUse::new(Some(output)));
        self.transactions = count.then(Box::default);
    }

    pub(super) fn finish_observation(&mut self) -> std::io::Result<()> {
        if let Some(trace) = &mut self.first_use
            && let Some(file) = trace.finish()?
            && let Some(count) = &mut self.transactions
        {
            count.report(file)?;
        }
        Ok(())
    }

    // The hosted broker runs inside the caller. Never inherit laboratory
    // parcel capture from its environment.
    pub(super) fn direct(
        channel: UnixStream,
        readiness: Option<Readiness>,
    ) -> std::io::Result<Self> {
        Ok(Self {
            #[cfg(feature = "keystore")]
            startup: None,
            first_use: None,
            transactions: None,
            capture: None,
            package_offers: None,
            hosted_windows: None,
            policy: Mutex::new(Policy::new(channel)?),
            context: Mutex::new(Context {
                last_uid: None,
                node: Weak::new(),
                endpoint: Weak::new(),
            }),
            readiness: readiness.map(Mutex::new),
            members: Members::default(),
            activity_launch: None,
            network: Default::default(),
            lmkd: Mutex::new(None),
        })
    }
}

/// A process of the session, as the authority hands it to lmkd.
pub(crate) struct AdmittedProcess {
    pub(crate) identity: ProcessIdentity,
    pub(crate) name: String,
    /// Reads as closed once the process leaves the session.
    pub(crate) ended: File,
}

/// Dados do processo admitido. O papel vem do compositor, nunca do convidado.
pub(crate) struct Domain {
    principal: FixturePrincipal,
    owner: ContextOwner,
}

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
        match &self.owner {
            ContextOwner::Remote(remote) => remote.network_control(request),
            ContextOwner::Local(_) => Err(std::io::ErrorKind::NotConnected.into()),
        }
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
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.display_descriptor()
    }

    pub(crate) fn require_verity_policy(&self) -> std::io::Result<()> {
        match &self.owner {
            ContextOwner::Remote(remote) => remote.require_verity_policy(),
            ContextOwner::Local(local) => local.require_verity_policy(self.principal),
        }
    }

    pub(crate) fn watch_display(&self) -> std::io::Result<std::fs::File> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.watch_display()
    }

    pub(crate) fn connect_display_vsync(&self) -> std::io::Result<std::os::unix::net::UnixStream> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.connect_display_vsync()
    }

    pub(crate) fn display_refresh_hz(&self) -> std::io::Result<u32> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.display_refresh_hz()
    }

    pub(crate) fn has_suspend_authority(&self) -> bool {
        matches!(&self.owner, ContextOwner::Remote(_))
    }

    pub(crate) fn suspend_blocker(&self, acquire: bool, name: &[u8]) -> std::io::Result<()> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.suspend_blocker(acquire, name)
    }

    pub(crate) fn connect_zygote(&self) -> std::io::Result<UnixStream> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.connect_zygote()
    }

    /// Connect to the lmkd of the session, as `/dev/socket/lmkd` does.
    pub(crate) fn connect_lmkd(&self) -> std::io::Result<UnixStream> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.connect_lmkd()
    }

    /// Become the lmkd of the session and receive its clients.
    pub(crate) fn serve_lmkd(&self) -> std::io::Result<UnixStream> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.serve_lmkd()
    }

    /// Ask for a process of the session by the PID a client gave to lmkd.
    pub(crate) fn admit_process(&self, pid: i32) -> std::io::Result<AdmittedProcess> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.admit_process(pid)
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
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.submit_parcel(tid, reply, handle, code, flags, parcel)
    }

    pub(crate) fn thread_exit(&self, tid: i64) -> std::io::Result<()> {
        match &self.owner {
            ContextOwner::Local(_) => Ok(()),
            ContextOwner::Remote(remote) => remote.thread_exit(tid),
        }
    }

    pub(crate) fn acknowledge(&self, binder: u64, cookie: u64, kind: u8) -> std::io::Result<()> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.acknowledge(binder, cookie, kind)
    }

    pub(super) fn disconnect(&self) {
        if let ContextOwner::Remote(remote) = &self.owner {
            remote.disconnect();
        }
    }

    pub(crate) fn retire(&self, binder: u64, force: bool) -> std::io::Result<bool> {
        match &self.owner {
            ContextOwner::Remote(remote) => remote.retire(binder, force),
            ContextOwner::Local(_) => Err(std::io::ErrorKind::NotConnected.into()),
        }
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
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.change_reference(handle, operation)
    }

    pub(crate) fn death_notification(
        &self,
        request: bool,
        handle: Option<u32>,
        cookie: u64,
    ) -> std::io::Result<()> {
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.death_notification(request, handle, cookie)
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
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.receive_parcel(tid, slot, nodes_only, false)
    }

    /// Native services with no independent event source sleep until the
    /// broker closes the notification pipe. Never hold the RPC lock across
    /// this wait. A wakeup grants nothing: retry eligibility at the broker.
    pub(super) fn receive_native(
        &self,
        tid: i64,
        slot: u32,
        host: Option<HostEvent<'_>>,
    ) -> std::io::Result<Option<Delivery>> {
        use std::io::{ErrorKind, Read};
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(ErrorKind::NotConnected.into());
        };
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
        let ContextOwner::Remote(remote) = &self.owner else {
            return Err(std::io::ErrorKind::NotConnected.into());
        };
        remote.receive_parcel(tid, slot, false, true)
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

impl Authority {
    pub(super) fn owns_context(&self, endpoint: &Arc<Endpoint>) -> bool {
        let context = self.context.lock().unwrap_or_else(|e| e.into_inner());
        context.node.strong_count() != 0 && context.endpoint.ptr_eq(&Arc::downgrade(endpoint))
    }

    pub(super) fn manager_is_listening(&self) -> bool {
        let context = self.context.lock().unwrap_or_else(|e| e.into_inner());
        context.node.strong_count() != 0
            && context
                .endpoint
                .upgrade()
                .is_some_and(|endpoint| endpoint.has_active_looper())
    }

    pub(super) fn require_manager_policy(
        &self,
        principal: FixturePrincipal,
    ) -> std::io::Result<()> {
        use std::io::ErrorKind;
        let mut policy = self.policy.lock().map_err(|_| ErrorKind::Other)?;
        if policy.context_manager(principal)? {
            Ok(())
        } else {
            Err(ErrorKind::PermissionDenied.into())
        }
    }

    pub(super) fn compute_access(
        &self,
        request: &[u8],
        principal: FixturePrincipal,
        delegated: Option<FixturePrincipal>,
    ) -> std::io::Result<Vec<u8>> {
        use std::io::ErrorKind;
        let request = std::str::from_utf8(request).map_err(|_| ErrorKind::InvalidInput)?;
        let mut tokens = request.split_ascii_whitespace();
        let source = tokens.next().ok_or(ErrorKind::InvalidInput)?;
        let target = tokens.next().ok_or(ErrorKind::InvalidInput)?;
        let class = tokens
            .next()
            .and_then(|c| c.parse::<u16>().ok())
            .ok_or(ErrorKind::InvalidInput)?;
        let requested = tokens
            .next()
            .and_then(|a| u32::from_str_radix(a, 16).ok())
            .ok_or(ErrorKind::InvalidInput)?;
        if tokens.next().is_some()
            || !target
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_:-,.".contains(&b))
        {
            return Err(ErrorKind::InvalidInput.into());
        }
        // Only the admitted Service Manager may evaluate the authenticated
        // caller of its active transaction against the service_manager class.
        if source != principal.context()
            && !(matches!(principal, FixturePrincipal::ServiceManager)
                && class == 100
                && delegated.is_some_and(|caller| source == caller.context()))
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let query = format!("av {source} {target} {class} {requested:x}");
        let [allowed, decided, auditallow, auditdeny, seqno, flags] = self
            .policy
            .lock()
            .map_err(|_| ErrorKind::Other)?
            .access_vector(&query)?
            .ok_or(ErrorKind::InvalidInput)?;
        Ok(
            format!("{allowed:x} {decided:x} {auditallow:x} {auditdeny:x} {seqno} {flags:x}")
                .into_bytes(),
        )
    }

    pub(super) fn install_context(
        &self,
        node: ContextNode,
        principal: FixturePrincipal,
        endpoint: Option<&Arc<Endpoint>>,
    ) -> Result<Lease, ContextError> {
        let mut context = self
            .context
            .lock()
            .map_err(|_| ContextError::PolicyUnavailable)?;
        if context.node.strong_count() != 0 {
            return Err(ContextError::Busy);
        }
        let allowed = self
            .policy
            .lock()
            .map_err(|_| ContextError::PolicyUnavailable)?
            .context_manager(principal)
            .map_err(|_| ContextError::PolicyUnavailable)?;
        if !allowed {
            return Err(ContextError::Denied);
        }
        let uid = principal.uid();
        if context.last_uid.is_some_and(|previous| previous != uid) {
            return Err(ContextError::DifferentUid);
        }
        let node = Arc::new(node);
        context.last_uid = Some(uid);
        context.node = Arc::downgrade(&node);
        context.endpoint = endpoint.map_or_else(Weak::new, Arc::downgrade);
        Ok(Lease::Local { _node: node })
    }

    pub(super) fn revoke(&self, lease: Option<Lease>) {
        let _context = self.context.lock().unwrap_or_else(|e| e.into_inner());
        if lease.is_some()
            && let Some(property) = &self.readiness
            && let Err(error) = property
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .update(false)
        {
            eprintln!("binder readiness revocation: {error}");
        }
        drop(lease);
    }

    pub(super) fn authorize_display(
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

    pub(super) fn require_verity_policy(&self, principal: FixturePrincipal) -> std::io::Result<()> {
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

    pub(super) fn authorize_suspend_blocker(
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
    pub(super) fn serve_lmkd(&self, principal: FixturePrincipal) -> std::io::Result<OwnedFd> {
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

    pub(super) fn retire_lmkd(&self) {
        self.lmkd.lock().unwrap_or_else(|e| e.into_inner()).take();
    }

    pub(super) fn authorize_zygote(&self, client: &Endpoint) -> std::io::Result<bool> {
        Ok(self.activity_launch.is_some()
            && matches!(client.principal, FixturePrincipal::SystemServer)
            && self
                .policy
                .lock()
                .map_err(|_| std::io::ErrorKind::Other)?
                .reach_zygote()?)
    }

    pub(super) fn connect_lmkd(&self, client: &Endpoint) -> std::io::Result<OwnedFd> {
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

    pub(super) fn admit_process(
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

    pub(super) fn authorize_artd_start(&self) -> std::io::Result<bool> {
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

    pub(super) fn set_session_property(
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

    pub(super) fn publish_readiness(&self, endpoint: &Arc<Endpoint>) -> std::io::Result<()> {
        use std::io::ErrorKind;
        let context = self.context.lock().map_err(|_| ErrorKind::Other)?;
        if !matches!(endpoint.principal, FixturePrincipal::ServiceManager)
            || !endpoint.has_active_looper()
            || context.node.strong_count() == 0
            || !context.endpoint.ptr_eq(&Arc::downgrade(endpoint))
            || !self
                .policy
                .lock()
                .map_err(|_| ErrorKind::Other)?
                .set_manager_readiness(endpoint.principal)?
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        self.readiness
            .as_ref()
            .ok_or(ErrorKind::NotConnected)?
            .lock()
            .map_err(|_| ErrorKind::Other)?
            .update(true)
    }

    pub(super) fn send_call(
        &self,
        mut source: Caller,
        handle: u32,
        code: u32,
        flags: u32,
        mut parcel: Parcel,
        parent: Option<&Caller>,
    ) -> std::io::Result<Arc<Endpoint>> {
        use std::io::ErrorKind;
        let context = self.context.lock().map_err(|_| ErrorKind::Other)?;
        let endpoint = &source.endpoint;
        let (node, target) = if handle == 0 {
            let node = context.node.upgrade().ok_or(ErrorKind::NotConnected)?;
            (
                *node,
                context.endpoint.upgrade().ok_or(ErrorKind::NotConnected)?,
            )
        } else {
            let object = endpoint.object(handle)?;
            parcel.pin_target(&object)?;
            (
                object.node,
                object.owner.upgrade().ok_or(ErrorKind::NotConnected)?,
            )
        };
        let mut policy = self.policy.lock().map_err(|_| ErrorKind::Other)?;
        if parcel.tube.is_some()
            || parcel.input_channel
            || parcel.document
            || parcel.bridge
            || parcel.provided
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if parcel.shared
            && !allows_shared_request(
                endpoint.principal,
                target.principal,
                node.binder,
                code,
                flags,
            )
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if parcel.withheld && !allows_withheld(target.principal, node.binder, code) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        use crate::android::activity::authority::{
            ACTIVITY_MANAGER_NODE, PUBLISH_CONTENT_PROVIDERS,
        };
        if matches!(target.principal, FixturePrincipal::HostedActivity(_))
            // Notification tokens and callbacks must originate at the
            // calling endpoint, before transfer turns both into handles. A
            // Notification also brings back the PendingIntents of the target.
            && ((node.binder == ACTIVITY_MANAGER_NODE && code == PUBLISH_CONTENT_PROVIDERS)
                || node.binder == crate::android::facades::NOTIFICATION_NODE)
            && !parcel.offsets.iter().all(|&offset| {
                parcel.local_export(offset)
                    || (node.binder == crate::android::facades::NOTIFICATION_NODE
                        && code == crate::android::facades::ENQUEUE_NOTIFICATION
                        && parcel.returns(offset, endpoint, &target))
            })
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let storage = hosted_storage_call(
            endpoint.principal,
            target.principal,
            node.binder,
            code,
            flags,
            &parcel,
        );
        if !storage && !activity_peers(endpoint.principal, target.principal) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        // Hosted ISurfaceComposer::setTransactionState. In the supported
        // two-object synchronous forms the last object is the producer's
        // own listener or apply token. Check before transfer turns either
        // local exports or forwarded references into destination handles.
        if self.hosted_windows.is_some()
            && node.binder == 3
            && code == 8
            && flags & super::parcel::ONE_WAY == 0
            && let [_, last] = parcel.offsets.as_slice()
            && window_peers(self.hosted_windows, endpoint.principal, target.principal)
            && !parcel.local_export(*last)
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        source.provider_file = provider_file(
            endpoint.principal,
            target.principal,
            code,
            flags,
            &parcel.bytes,
        );
        source.window_add = window_add(
            self.hosted_windows,
            endpoint.principal,
            target.principal,
            flags,
            code,
            &parcel.bytes,
        );
        // Match the call shape before comparing principals or reading strings.
        // HomeProbe may use a window, but profile_request never grants it a profile.
        source.profile_request = code == 1
            && flags & super::parcel::ONE_WAY == 0
            && parcel.offsets.len() == 1
            && parcel.file.is_none()
            && matches!(target.principal, FixturePrincipal::SystemServer)
            && matches!(
                endpoint.principal,
                FixturePrincipal::ActivityProbe | FixturePrincipal::VisualProbe(_)
            )
            && profile_request(&parcel.bytes, endpoint.principal).unwrap_or(false);
        source.settings_read = settings_request(
            endpoint.principal,
            target.principal,
            node.binder,
            code,
            flags,
            &parcel.bytes,
        );
        // ActivityProbe and visual fixtures use the same appId in different volumes.
        // Reject the headless principal before the allocator sees any request.
        if matches!(target.principal, FixturePrincipal::GraphicsAllocator)
            && matches!(endpoint.principal, FixturePrincipal::ActivityProbe)
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        source.allocate_graphics =
            matches!(
                endpoint.principal,
                FixturePrincipal::SystemUi
                    | FixturePrincipal::HomeProbe
                    | FixturePrincipal::VisualProbe(_)
            ) && matches!(target.principal, FixturePrincipal::GraphicsAllocator)
                && code == 2
                && flags & super::parcel::ONE_WAY == 0
                && super::wire::Reader::new(&parcel.bytes)
                    .interface(super::super::graphics_allocator::DESCRIPTOR)
                    .is_ok();
        if matches!(
            parcel.region,
            Some(
                super::SharedRegion::Profile(_)
                    | super::SharedRegion::Settings(_)
                    | super::SharedRegion::Graphics(_)
            )
        ) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if let Some(super::SharedRegion::Drawing(size, producer)) = parcel.region {
            if producer != 0
                || endpoint.pid == 0
                || !matches!(
                    endpoint.principal,
                    FixturePrincipal::SystemUi
                        | FixturePrincipal::HomeProbe
                        | FixturePrincipal::VisualProbe(_)
                )
                || !matches!(target.principal, FixturePrincipal::SurfaceFlinger)
                || node.binder != 3
                || code != 8
                || flags != 0x11
                || super::wire::Reader::new(&parcel.bytes)
                    .interface("android.ui.ISurfaceComposer")
                    .is_err()
            {
                return Err(ErrorKind::PermissionDenied.into());
            }
            // Android oneway calls expose pid 0. Only the host compositor
            // receives the authenticated producer identity out of band.
            parcel.region = Some(super::SharedRegion::Drawing(size, endpoint.pid));
        } else if parcel.region.is_some()
            && !font_binding(
                endpoint.principal,
                target.principal,
                code,
                flags,
                &parcel.bytes,
            )
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        // HostService erases these requests before returning the slot. Never
        // deliver a key through a guest arena, a file, or an unmarked parcel.
        if matches!(target.principal, super::FixturePrincipal::Vold)
            && code == 44
            && flags & super::parcel::CLEAR_BUF == 0
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if matches!(target.principal, super::FixturePrincipal::Keystore) {
            use super::parcel::{CLEAR_BUF, ONE_WAY};
            let access = match (node.binder, code) {
                (2, 1) | (4.., 1..=4) => Some("use"),
                (2, 3) => Some("rebind"),
                (1, 2) => Some("get_info"),
                (1, 5) => Some("delete"),
                _ => None,
            };
            if flags & ONE_WAY != 0
                || parcel.file.is_some()
                || !parcel.offsets.is_empty()
                || (matches!((node.binder, code), (2, 1 | 3) | (3, 2) | (4.., 1..=4))
                    && flags & CLEAR_BUF == 0)
                || (node.binder == 3
                    && code == 2
                    && !policy.change_keystore_user(endpoint.principal)?)
            {
                return Err(ErrorKind::PermissionDenied.into());
            }
            if let Some(op) = access
                && !policy.locksettings_key(endpoint.principal, op)?
            {
                return Err(ErrorKind::PermissionDenied.into());
            }
        }
        if flags & super::parcel::CLEAR_BUF != 0
            && !storage
            && !(matches!(endpoint.principal, super::FixturePrincipal::SystemServer)
                && matches!(
                    target.principal,
                    super::FixturePrincipal::Vold | super::FixturePrincipal::Keystore
                )
                && flags & super::parcel::ONE_WAY == 0
                && parcel.file.is_none())
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if !policy.binder_call(endpoint.principal, target.principal)? {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let packages = self.package_offers.as_ref().filter(|_| {
            code == 3
                && matches!(endpoint.principal, FixturePrincipal::SystemServer)
                && matches!(target.principal, FixturePrincipal::ServiceManager)
        });
        let offer = if packages.is_some() || self.first_use.is_some() {
            Offer::decode_at(endpoint, target.principal, code, &parcel)
        } else {
            None
        };
        let lookup = if let Some(count) = &self.transactions {
            let request = count.call(
                endpoint.principal,
                target.principal,
                &parcel.bytes,
                code,
                flags & super::parcel::ONE_WAY != 0,
            );
            let interest = self.first_use.as_ref().and_then(|_| {
                let (name, complete) = request.as_ref()?;
                FirstUse::interest(&parcel, name, *complete)
            });
            source.lookup = request.map(|(name, _)| name);
            interest
        } else {
            self.first_use
                .as_ref()
                .and_then(|_| FirstUse::lookup(target.principal, code, &parcel))
        };
        if let Some(capture) = &self.capture {
            source.capture = capture.request(
                endpoint.principal,
                target.principal,
                &parcel.bytes,
                &parcel.offsets,
                code,
            );
        }
        let sender = (endpoint.pid, endpoint.principal);
        parcel.transfer(endpoint, source.tid, &target, |file| {
            if file {
                if node.flags & FLAT_BINDER_FLAG_ACCEPTS_FDS == 0 {
                    return Ok(false);
                }
                policy.fd_use(target.principal, endpoint.principal)
            } else {
                policy.binder_transfer(endpoint.principal, target.principal)
            }
        })?;
        // Capture only after transfer, while the translated handle is
        // still pinned. A refused post drops the witness without an event.
        let offer = offer.map(|(offer, offset)| {
            let witness = self.first_use.as_ref()
                .filter(|trace| trace.tracks_releases())
                .and_then(|_| target.offered_object(&parcel, offset));
            (offer, witness)
        });
        #[cfg(feature = "keystore")]
        let observation = self
            .startup
            .as_ref()
            .and_then(|s| s.request(endpoint, &target, code, &parcel.bytes));
        let result = target.post(Message::Call(Incoming {
            code,
            flags,
            parcel,
            target: node,
            reply: source,
            return_to: parent
                .filter(|caller| {
                    flags & super::parcel::ONE_WAY == 0 && Arc::ptr_eq(&caller.endpoint, &target)
                })
                .map(|caller| caller.transaction.clone()),
            queued: std::time::Instant::now(),
        }));
        if result.is_ok() {
            #[cfg(feature = "keystore")]
            if let Some(mark) = observation {
                mark.commit();
            }
            if let (Some(gate), Some((Offer { name, .. }, _))) = (packages, &offer)
                && matches!(name.as_str(), "package" | "activity")
                && let Ok(mut gate) = gate.lock()
            {
                gate.observe(sender.0, name);
            }
            if let Some(trace) = &self.first_use {
                trace.delivered(
                    sender,
                    (target.pid, target.principal),
                    node.binder,
                    code,
                    offer,
                    lookup,
                );
            }
        }
        result.map(|()| target)
    }

    pub(super) fn send_reply(
        &self,
        endpoint: &Arc<Endpoint>,
        tid: i64,
        caller: &Caller,
        status_reply: bool,
        mut parcel: Parcel,
        allows_files: bool,
    ) -> std::io::Result<()> {
        if let Some(super::SharedRegion::Profile(pid)) = parcel.region
            && (status_reply
                || !allows_files
                || !caller.profile_request
                || pid != caller.endpoint.pid
                || !matches!(endpoint.principal, FixturePrincipal::SystemServer)
                || !matches!(
                    caller.endpoint.principal,
                    FixturePrincipal::ActivityProbe
                        | FixturePrincipal::HomeProbe
                        | FixturePrincipal::VisualProbe(_)
                ))
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        // Only the authority of the app hands over what the user chose, and
        // only to that app.
        if parcel.withheld {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        if (parcel.document || parcel.bridge)
            && (status_reply
                || !allows_files
                || !matches!(endpoint.principal, FixturePrincipal::HostedActivity(_))
                || !activity_region_peers(caller.endpoint.principal, endpoint.principal))
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        // A file goes from app to app with the access of its open.
        if parcel.provided && apps(endpoint.principal, caller.endpoint.principal) {
            parcel.provided = false;
            parcel.shared = true;
        }
        if parcel.shared
            && (status_reply
                || !allows_files
                || !apps(endpoint.principal, caller.endpoint.principal))
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        // The app hands over a file of its own, and only because the authority
        // asked its provider to open it.
        if parcel.provided && (status_reply || !allows_files || !caller.provider_file) {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        if parcel.input_channel
            && (status_reply
                || !allows_files
                || !caller.window_add
                || !window_peers(
                    self.hosted_windows,
                    caller.endpoint.principal,
                    endpoint.principal,
                )
                || !parcel.window_channel().unwrap_or(false))
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        if matches!(
            parcel.region,
            Some(super::SharedRegion::Fonts(_) | super::SharedRegion::Drawing(..))
        ) || (matches!(parcel.region, Some(super::SharedRegion::Graphics(_)))
            && (status_reply
                || !allows_files
                || !caller.allocate_graphics
                || !matches!(endpoint.principal, FixturePrincipal::GraphicsAllocator)
                || !matches!(
                    caller.endpoint.principal,
                    FixturePrincipal::SystemUi
                        | FixturePrincipal::HomeProbe
                        | FixturePrincipal::VisualProbe(_)
                )))
            || (matches!(parcel.region, Some(super::SharedRegion::Settings(_)))
                && (status_reply
                    || !allows_files
                    || !caller.settings_read
                    || !activity_region_peers(caller.endpoint.principal, endpoint.principal)))
            || (parcel.tube.is_some()
                && (status_reply
                    || !allows_files
                    || !matches!(endpoint.principal, FixturePrincipal::SurfaceFlinger)
                    || !matches!(
                        caller.endpoint.principal,
                        FixturePrincipal::SystemUi
                            | FixturePrincipal::ActivityProbe
                            | FixturePrincipal::HomeProbe
                            | FixturePrincipal::VisualProbe(_)
                    )))
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        if status_reply
            && (parcel.bytes.len() != 4 || !parcel.offsets.is_empty() || parcel.file.is_some())
        {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        // A null binder is written without an object offset (libbinder
        // flattenBinder), so a lookup reply with no object found no service.
        if let (Some(count), Some(name)) = (&self.transactions, &caller.lookup)
            && matches!(endpoint.principal, FixturePrincipal::ServiceManager)
            && !status_reply
            && parcel.offsets.is_empty()
        {
            count.absent(caller.endpoint.principal, name.clone());
        }
        if let (Some(capture), Some(id)) = (&self.capture, caller.capture) {
            capture.reply(id, status_reply, &parcel.bytes, &parcel.offsets);
        }
        let mut policy = self.policy.lock().map_err(|_| std::io::ErrorKind::Other)?;
        if caller.transaction.strong_count() == 0 {
            return Ok(());
        }
        let recipient = &caller.endpoint;
        parcel.transfer(endpoint, tid, recipient, |file| {
            if file {
                if !allows_files {
                    return Ok(false);
                }
                policy.fd_use(recipient.principal, endpoint.principal)
            } else {
                policy.binder_transfer(endpoint.principal, recipient.principal)
            }
        })?;
        recipient.post(Message::Reply {
            sender: Arc::clone(endpoint),
            destination: caller.transaction.clone(),
            flags: if status_reply {
                super::parcel::STATUS_CODE
            } else {
                0
            },
            parcel,
        })
    }
}

/// Two processes of apps: of the same one, or of another behind its bridge.
fn apps(one: FixturePrincipal, other: FixturePrincipal) -> bool {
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
fn allows_shared_request(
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

fn font_binding(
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
        && input.interface("android.app.IApplicationThread").is_ok()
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

fn allows_withheld(target: FixturePrincipal, node: u64, code: u32) -> bool {
    use crate::android::activity::authority::{
        ACTIVITY_MANAGER_NODE, FIRST_FACADE_NODE, SET_SERVICE_FOREGROUND,
    };
    matches!(target, FixturePrincipal::HostedActivity(_))
        && (node >= FIRST_FACADE_NODE
            || (node == ACTIVITY_MANAGER_NODE && code == SET_SERVICE_FOREGROUND))
}

#[test]
fn withheld_notification_bitmap_is_admitted_for_set_service_foreground_and_facades() {
    use crate::android::activity::authority::{
        ACTIVITY_MANAGER_NODE, FIRST_FACADE_NODE, SET_SERVICE_FOREGROUND,
    };
    use crate::android::visual_fixture::VisualFixture;
    let hosted = FixturePrincipal::HostedActivity(VisualFixture::Counter.app());
    assert!(allows_withheld(hosted, FIRST_FACADE_NODE, 1));
    assert!(allows_withheld(
        hosted,
        ACTIVITY_MANAGER_NODE,
        SET_SERVICE_FOREGROUND
    ));
    let caller = FixturePrincipal::VisualProbe(VisualFixture::Counter.app());
    assert!(allows_shared_request(
        caller,
        hosted,
        (1 << 36) + 1,
        6,
        0
    ));
    assert!(!allows_shared_request(
        caller,
        hosted,
        (1 << 36) + 1,
        6,
        super::parcel::ONE_WAY
    ));
    assert!(!allows_shared_request(caller, hosted, 1 << 36, 6, 0));
    assert!(!allows_shared_request(
        caller,
        hosted,
        (1 << 36) + 1,
        12,
        0
    ));
    assert!(!allows_shared_request(
        caller,
        FixturePrincipal::SystemServer,
        (1 << 36) + 1,
        6,
        0
    ));
    // Negative controls: other AMS codes and non-hosted principals stay refused.
    assert!(!allows_withheld(hosted, ACTIVITY_MANAGER_NODE, 1));
    assert!(!allows_withheld(
        FixturePrincipal::SystemServer,
        ACTIVITY_MANAGER_NODE,
        SET_SERVICE_FOREGROUND
    ));
}

#[test]
fn hosted_font_binding_is_restricted_to_the_admitted_process() {
    use super::parcel::ONE_WAY;
    use crate::android::{activity::authority::captured_start, visual_fixture::VisualFixture};
    use FixturePrincipal::*;
    let app = VisualFixture::Counter.app();
    let other = AdmittedApp::all()
        .find(|candidate| *candidate != app)
        .unwrap();
    let start = captured_start();
    let owner = start.host_principal(app).unwrap();
    let client = VisualProbe(app);
    let parcel = start.bind.parcel(start.font_map.as_ref()).unwrap();
    assert!(matches!(parcel.region, Some(super::SharedRegion::Fonts(_))));
    let bytes = &parcel.bytes;
    assert!(font_binding(owner, client, 5, ONE_WAY, bytes));
    assert!(font_binding(SystemServer, client, 5, ONE_WAY, bytes));
    assert!(!font_binding(
        HostedActivity(other),
        client,
        5,
        ONE_WAY,
        bytes
    ));
    assert!(!font_binding(
        HostedActivity(other),
        VisualProbe(other),
        5,
        ONE_WAY,
        bytes
    ));
    assert!(!font_binding(client, owner, 5, ONE_WAY, bytes));
    assert!(!font_binding(owner, client, 5, 0, bytes));
    assert!(!font_binding(owner, client, 6, ONE_WAY, bytes));
    let named = |process: String| {
        let mut parcel = super::wire::Writer::default();
        parcel
            .interface("android.app.IApplicationThread")
            .string(&process);
        font_binding(owner, client, 5, ONE_WAY, &parcel.bytes)
    };
    assert!(named(format!("{}:remote", app.package())));
    assert!(!named(format!("{}.remote", app.package())));
    assert!(!named(format!("{}:remote", other.package())));

    // ADR 110: declared global processes are authorized by exact manifest
    // declaration bound to the session, never by package-name prefix.
    #[cfg(feature = "keystore")]
    {
        let declared = vec![
            "org.example.adr110".to_owned(),
            "org.example.adr110:priv".to_owned(),
            "org.global.worker".to_owned(),
        ];
        let ext = AdmittedApp::bind_session(
            "1".repeat(64),
            "2".repeat(64),
            "org.example.adr110".into(),
            1,
            "org.example.adr110.Main".into(),
            35,
            declared,
            Vec::new(),
        )
        .expect("bind external session");
        let ext_owner = FixturePrincipal::HostedActivity(ext);
        let ext_client = VisualProbe(ext);
        let check = |sender, process: &str| {
            let mut parcel = super::wire::Writer::default();
            parcel
                .interface("android.app.IApplicationThread")
                .string(process);
            font_binding(sender, ext_client, 5, ONE_WAY, &parcel.bytes)
        };
        assert!(check(ext_owner, "org.example.adr110"));
        assert!(check(ext_owner, "org.example.adr110:priv"));
        assert!(check(ext_owner, "org.global.worker"));
        // Undeclared names are refused even when sharing the package prefix!
        assert!(!check(ext_owner, "org.example.adr110.undeclared"));
        assert!(!check(ext_owner, "org.example.adr110:undeclared"));
        // Another app's principal can never bind this session's global process.
        assert!(!check(HostedActivity(other), "org.global.worker"));
    }
}

#[test]
fn font_binding_checks_process_identity_and_direction() {
    use super::parcel::ONE_WAY;
    use FixturePrincipal::{ActivityProbe, Shell, SystemServer, SystemUi};
    for (recipient, other) in [(SystemUi, ActivityProbe), (ActivityProbe, SystemUi)] {
        let mut parcel = super::wire::Writer::default();
        parcel
            .interface("android.app.IApplicationThread")
            .string(recipient.name());
        let bytes = &parcel.bytes;
        assert!(font_binding(SystemServer, recipient, 5, ONE_WAY, bytes));
        assert!(!font_binding(SystemServer, other, 5, ONE_WAY, bytes));
        assert!(!font_binding(Shell, recipient, 5, ONE_WAY, bytes));
        assert!(!font_binding(SystemServer, recipient, 5, 0, bytes));
        assert!(!font_binding(SystemServer, recipient, 6, ONE_WAY, bytes));
        for end in 0..bytes.len() {
            assert!(!font_binding(
                SystemServer,
                recipient,
                5,
                ONE_WAY,
                &bytes[..end]
            ));
        }
    }
}

fn window_peers(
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
fn provider_file(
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
            .interface("android.content.IContentProvider")
            .is_ok()
}

#[test]
fn only_the_authority_asks_its_own_app_for_a_file() {
    use FixturePrincipal::*;
    let mut apps = AdmittedApp::all();
    let (app, other) = (apps.next().unwrap(), apps.next().unwrap());
    let named = |name: &str| {
        let mut w = super::wire::Writer::default();
        w.interface(name);
        w.bytes
    };
    let ask = named("android.content.IContentProvider");
    let (host, client) = (HostedActivity(app), VisualProbe(app));
    assert!(provider_file(host, client, 14, 0x10, &ask));
    for (sender, receiver, code, flags, bytes) in [
        (HostedActivity(other), client, 14, 0x10, &ask),
        (SystemServer, client, 14, 0x10, &ask),
        (client, host, 14, 0x10, &ask),
        (client, client, 14, 0x10, &ask),
        (host, SurfaceFlinger, 14, 0x10, &ask),
        (host, client, 15, 0x10, &ask),
        (host, client, 14, 0x11, &ask),
        (
            host,
            client,
            14,
            0x10,
            &named("android.app.IActivityManager"),
        ),
        (host, client, 14, 0x10, &Vec::new()),
    ] {
        assert!(!provider_file(sender, receiver, code, flags, bytes));
    }
}

fn window_add(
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
            .interface("android.view.IWindowSession")
            .is_ok()
}

#[test]
fn window_channel_reply_scope_is_specific_to_the_synchronous_session_call() {
    use FixturePrincipal::{SurfaceFlinger, SystemServer, SystemUi};
    let mut w = super::wire::Writer::default();
    w.interface("android.view.IWindowSession");
    let b = &w.bytes;
    assert!(window_add(
        None,
        FixturePrincipal::ActivityProbe,
        SystemServer,
        0,
        2,
        b
    ));
    assert!(window_add(None, SystemUi, SystemServer, 0, 2, b));
    assert!(!window_add(
        None,
        SystemUi,
        SystemServer,
        super::parcel::ONE_WAY,
        2,
        b
    ));
    assert!(!window_add(None, SystemUi, SystemServer, 0, 3, b));
    assert!(!window_add(None, SystemUi, SurfaceFlinger, 0, 2, b));
    assert!(!window_add(None, SystemServer, SystemUi, 0, 2, b));
    for end in 0..b.len() {
        assert!(!window_add(None, SystemUi, SystemServer, 0, 2, &b[..end]));
    }
}

#[test]
fn hosted_window_channel_is_exclusive_to_the_admitted_app_and_compositor() {
    use FixturePrincipal::*;
    let mut apps = AdmittedApp::all();
    let app = apps.next().unwrap();
    let client = VisualProbe(app);
    let other = VisualProbe(apps.next().unwrap());
    let mut w = super::wire::Writer::default();
    w.interface("android.view.IWindowSession");
    let add = |caller, owner, flags, code, bytes| {
        window_add(Some(app), caller, owner, flags, code, bytes)
    };
    assert!(add(client, SurfaceFlinger, 0, 2, &w.bytes[..]));
    for (caller, owner) in [
        (other, SurfaceFlinger),
        (SystemUi, SurfaceFlinger),
        (ActivityProbe, SurfaceFlinger),
        (HomeProbe, SurfaceFlinger),
        (client, SystemServer),
        (SurfaceFlinger, client),
    ] {
        assert!(!window_peers(Some(app), caller, owner));
        assert!(!add(caller, owner, 0, 2, &w.bytes));
    }
    assert!(!add(
        client,
        SurfaceFlinger,
        super::parcel::ONE_WAY,
        2,
        &w.bytes
    ));
    assert!(!add(client, SurfaceFlinger, 0, 3, &w.bytes));
    assert!(!add(client, SurfaceFlinger, 0, 2, &w.bytes[1..]));
    assert!(!window_peers(None, client, SurfaceFlinger));
    assert!(window_peers(None, client, SystemServer));
}

fn profile_request(bytes: &[u8], principal: FixturePrincipal) -> std::io::Result<bool> {
    let mut input = super::wire::Reader::new(bytes);
    input.interface("android.view.IGraphicsStats")?;
    let package = input.string()?;
    Ok(matches!(
        principal,
        FixturePrincipal::ActivityProbe | FixturePrincipal::VisualProbe(_)
    ) && package == principal.name())
}

#[test]
fn profile_lookup_is_specific_to_service_and_package() {
    for (service, package, expected) in [
        (
            "android.view.IGraphicsStats",
            "dev.aether.activityprobe",
            true,
        ),
        ("android.view.IGraphicsStats", "android", false),
        (
            "android.view.IGraphicsStats",
            "dev.aether.probes.hello",
            false,
        ),
        (
            "android.view.IWindowSession",
            "dev.aether.activityprobe",
            false,
        ),
    ] {
        let mut w = super::wire::Writer::default();
        w.interface(service);
        w.string(package);
        assert_eq!(
            profile_request(
                &w.bytes,
                FixturePrincipal::VisualProbe(
                    crate::android::visual_fixture::VisualFixture::Hello.app()
                )
            )
            .unwrap_or(false),
            package == "dev.aether.probes.hello"
        );
        assert_eq!(
            profile_request(&w.bytes, FixturePrincipal::ActivityProbe).unwrap_or(false),
            expected
        );
    }
}

// A synchronous IVold call is the sole storage exception. Ordinary
// Binder call and object transfer policy still apply after this check.
fn hosted_storage_call(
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
    ) && node == super::host_service::NODE
        && flags == (super::parcel::ACCEPT_FDS | super::parcel::CLEAR_BUF)
        && crate::android::vold::matches_storage_request(code, parcel)
}

#[test]
fn hosted_storage_does_not_grant_general_peer_access() {
    use super::parcel::{ACCEPT_FDS, CLEAR_BUF, ONE_WAY};
    use FixturePrincipal::*;
    let app = AdmittedApp::all().next().unwrap();
    let owner = HostedActivity(app);
    assert!(!activity_peers(owner, Vold));
    let flags = ACCEPT_FDS | CLEAR_BUF;
    for code in [1, 4, 6, 48] {
        let parcel = crate::android::vold::storage_request(code).unwrap();
        let check =
            |from, to, node, flags| hosted_storage_call(from, to, node, code, flags, &parcel);
        assert!(check(owner, Vold, 1, flags));
        assert!(!check(Vold, owner, 1, flags));
        assert!(!check(VisualProbe(app), Vold, 1, flags));
        assert!(!check(owner, Keystore, 1, flags));
        assert!(!check(owner, Vold, 2, flags));
        assert!(!check(owner, Vold, 1, ACCEPT_FDS));
        assert!(!check(owner, Vold, 1, flags | ONE_WAY));
    }
}

// The framework SID is needed for the original Service Manager policy.
// It never makes a host activity endpoint a general system_server peer.
// Keep the ordinary Binder and descriptor policy checks after this filter.
fn activity_peers(sender: FixturePrincipal, receiver: FixturePrincipal) -> bool {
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

fn activity_region_peers(client: FixturePrincipal, owner: FixturePrincipal) -> bool {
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

fn settings_request(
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
    input.interface("android.content.IContentProvider")?;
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

#[test]
fn generation_access_requires_the_provider_read_contract() {
    use super::wire::Writer;
    let request = |authority: &str, method: &str, size| {
        let mut w = Writer::default();
        w.interface("android.content.IContentProvider")
            .i32(size)
            .i32(1000)
            .string(authority)
            .string(method);
        w.bytes
    };
    use crate::android::activity::authority::SETTINGS_NODE;
    use FixturePrincipal::*;
    let mut apps = AdmittedApp::all();
    let app = apps.next().unwrap();
    let client = VisualProbe(app);
    let owner = HostedActivity(app);
    let reference = |bytes: &[u8], visual| {
        settings_request(
            if visual { client } else { ActivityProbe },
            SystemServer,
            1,
            21,
            0,
            bytes,
        )
    };
    let valid = request("settings", "GET_global", 8);
    let listing = request("settings", "LIST_config", 8);
    assert!(reference(&listing, true));
    for (prefix, track, allowed, activity_allowed) in [
        ("autofill/", true, true, false),
        ("runtime/", true, true, false),
        ("runtime/", false, false, false),
        ("private/", true, false, false),
        ("textclassifier/", true, true, true),
        ("device_config_overrides/", true, true, true),
        ("textclassifier/", false, false, false),
        ("device_config_overrides/", false, false, false),
    ] {
        let mut w = Writer::default();
        w.bytes.extend_from_slice(&listing);
        w.i32(-1);
        let units = prefix.encode_utf16().collect::<Vec<_>>();
        use super::bundle::{Reply, write};
        let mut extras = vec![("_prefix", Reply::String(Some(&units)))];
        if track {
            extras.push(("_track_generation", Reply::String(None)));
        }
        write(&mut w, extras);
        let granted = |bytes: &[u8]| settings_request(client, owner, SETTINGS_NODE, 21, 0, bytes);
        assert_eq!(granted(&w.bytes), allowed);
        assert_eq!(reference(&w.bytes, false), activity_allowed);
        for role in [HomeProbe, SystemUi, Shell] {
            assert!(!settings_request(role, SystemServer, 1, 21, 0, &w.bytes));
        }
        assert!(!settings_request(
            ActivityProbe,
            Keystore,
            1,
            21,
            0,
            &w.bytes
        ));
        assert!(!settings_request(
            ActivityProbe,
            owner,
            SETTINGS_NODE,
            21,
            0,
            &w.bytes
        ));
        assert!(!settings_request(
            ActivityProbe,
            SystemServer,
            1,
            20,
            0,
            &w.bytes
        ));
        assert!(!settings_request(
            ActivityProbe,
            SystemServer,
            1,
            21,
            super::parcel::ONE_WAY,
            &w.bytes
        ));
        w.i32(0);
        assert!(!granted(&w.bytes));
        assert!(!reference(&w.bytes, false));
    }
    assert!(!reference(&listing, false));
    assert!(reference(&valid, false));
    for n in 0..valid.len() {
        assert!(!reference(&valid[..n], true));
    }
    for bad in [
        request("other", "GET_global", 8),
        request("settings", "PUT_global", 8),
        request("settings", "PUT_config", 8),
        request("other", "LIST_config", 8),
        request("settings", "LIST_secure", 8),
        request("settings", "GET_global", i32::MAX),
        request("settings", "GET_global", -4),
    ] {
        assert!(!reference(&bad, true));
    }
    assert!(settings_request(
        client,
        owner,
        SETTINGS_NODE,
        21,
        0,
        &valid
    ));
    assert!(!settings_request(
        client,
        owner,
        SETTINGS_NODE + 1,
        21,
        0,
        &valid
    ));
    assert!(!settings_request(
        client,
        owner,
        SETTINGS_NODE,
        21,
        super::parcel::ONE_WAY,
        &valid
    ));
    assert!(!settings_request(
        client,
        owner,
        SETTINGS_NODE,
        20,
        0,
        &valid
    ));
    for caller in [
        SystemUi,
        ActivityProbe,
        HomeProbe,
        VisualProbe(apps.next().unwrap()),
    ] {
        assert!(!activity_region_peers(caller, owner));
        assert!(!settings_request(
            caller,
            owner,
            SETTINGS_NODE,
            21,
            0,
            &valid
        ));
    }
    // The hosted provider answers all three tables, but a listing still
    // needs a public prefix.
    for (method, hosted) in [
        ("GET_secure", true),
        ("GET_system", true),
        ("LIST_config", false),
        ("PUT_secure", false),
        ("PUT_system", false),
        ("LIST_system", false),
    ] {
        let bytes = request("settings", method, 8);
        assert_eq!(
            settings_request(client, owner, SETTINGS_NODE, 21, 0, &bytes),
            hosted,
            "{method}"
        );
        assert_eq!(reference(&bytes, true), hosted || method == "LIST_config");
    }
    assert!(!activity_region_peers(client, SurfaceFlinger));
    assert!(owner.is_host_service());
    assert!(activity_peers(owner, client) && activity_peers(client, owner));
    assert!(activity_peers(owner, ServiceManager));
    assert!(activity_peers(SurfaceFlinger, owner));
    for peer in [
        SystemServer,
        Keystore,
        Netd,
        Shell,
        ActivityProbe,
        HomeProbe,
        HostedActivity(app),
    ] {
        assert!(!activity_peers(owner, peer) && !activity_peers(peer, owner));
    }
}

#[test]
fn hosted_generation_reaches_only_the_live_reader_after_fd_policy() {
    use super::host_service::{Call, NODE, Service};
    use crate::android::{
        activity::authority::SETTINGS_NODE, settings, visual_fixture::VisualFixture,
    };
    use std::io::Read;

    let app = VisualFixture::Counter.app();
    let provider = Endpoint::new(32, FixturePrincipal::HostedActivity(app), None);
    let client = Endpoint::new(42, FixturePrincipal::VisualProbe(app), None);
    let (channel, mut policy) = UnixStream::pair().unwrap();
    channel
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let broker = Authority::new(channel, None).unwrap();
    let mut service = settings::captured_provider();
    let (bytes, objects, _) = settings::exchanges().remove(0);
    let live = Arc::new(());
    let caller = Caller {
        endpoint: client.clone(),
        tid: 1,
        transaction: Arc::downgrade(&live),
        settings_read: settings_request(
            client.principal,
            provider.principal,
            SETTINGS_NODE,
            21,
            0,
            &bytes,
        ),
        profile_request: false,
        window_add: false,
        provider_file: false,
        allocate_graphics: false,
        lookup: None,
        capture: None,
    };
    assert!(caller.settings_read);
    let mut deliver = |caller: &Caller, status, files| {
        let reply = service.answer(&Call {
            node: NODE,
            code: 21,
            pid: client.pid,
            uid: 10009,
            security_context: b"u:r:untrusted_app:s0:c9,c256,c512,c768\0",
            parcel: &bytes,
            objects: &objects,
        });
        assert!(matches!(
            reply.region,
            Some(super::SharedRegion::Settings(_))
        ));
        broker.send_reply(&provider, 1, caller, status, reply, files)
    };
    let receive = || client.receive(false, None, |_| true).unwrap();
    policy.write_all(&[0, 1]).unwrap();
    for result in [
        deliver(&caller, true, true),
        deliver(&caller, false, false),
        deliver(
            &Caller {
                settings_read: false,
                ..caller.clone()
            },
            false,
            true,
        ),
        deliver(&caller, false, true),
    ] {
        assert_eq!(
            result.unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
    }
    assert!(receive().is_none());
    deliver(&caller, false, true).unwrap();
    let Some(Message::Reply { parcel, .. }) = receive() else {
        panic!("expected generation reply")
    };
    assert!(
        crate::platforms::memory::file::readonly_shm(parcel.file.as_deref().unwrap(), 16384)
            .unwrap()
    );
    drop(live);
    deliver(&caller, false, true).unwrap();
    assert!(receive().is_none());
    drop(broker);
    let query = b"u:r:untrusted_app:s0:c9,c256,c512,c768 u:r:system_server:s0 fd use";
    let mut frame = (query.len() as u16).to_le_bytes().to_vec();
    frame.extend(query);
    let mut queries = Vec::new();
    policy.read_to_end(&mut queries).unwrap();
    assert_eq!(queries, frame.repeat(2));
}

#[test]
fn only_the_authorized_display_owner_can_enable_window_channels() {
    use FixturePrincipal::*;
    let mut apps = AdmittedApp::all();
    let app = apps.next().unwrap();
    let other = apps.next().unwrap();
    let (channel, mut policy) = UnixStream::pair().unwrap();
    channel
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut broker = Authority::new(channel, None).unwrap();
    policy.write_all(&[1, 1, 0, 1, 1, 1]).unwrap();
    for (owner, plan) in [
        (SystemServer, Some(app)),
        (HostedActivity(other), Some(app)),
        (HostedActivity(app), None),
        (SurfaceFlinger, None),
        (HostedActivity(app), Some(app)),
    ] {
        assert!(broker.authorize_display(owner, plan).is_err());
        assert!(broker.hosted_windows.is_none());
    }
    broker
        .authorize_display(HostedActivity(app), Some(app))
        .unwrap();
    assert_eq!(broker.hosted_windows, Some(app));
}

#[test]
fn context_replacement_is_exclusive_and_requires_fresh_policy_after_revoke() {
    use std::{io::Read, sync::Barrier, thread};
    let (channel, mut fixture) = UnixStream::pair().unwrap();
    let authority = Authority::new(channel, None).unwrap();
    let manager = FixturePrincipal::ServiceManager;
    let first = Endpoint::new(7, manager, None);
    let next = Endpoint::new(8, manager, None);
    let node = ContextNode {
        binder: 1,
        cookie: 2,
        flags: 0,
    };
    let acquire = |endpoint| authority.install_context(node, manager, Some(endpoint));

    // Respostas do avaliador de teste. Busy não deve consultar a política.
    let policy = thread::spawn(move || {
        fixture
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        for answer in [1, 1, 0] {
            let mut len = [0; 2];
            fixture.read_exact(&mut len).unwrap();
            let mut query = vec![0; u16::from_le_bytes(len) as usize];
            fixture.read_exact(&mut query).unwrap();
            assert_eq!(
                query,
                b"u:r:servicemanager:s0 u:r:servicemanager:s0 binder set_context_mgr"
            );
            fixture.write_all(&[answer]).unwrap();
        }
    });
    let Ok(lease) = acquire(&first) else {
        panic!("first owner")
    };
    assert!(matches!(acquire(&next), Err(ContextError::Busy)));
    let ready = Barrier::new(2);
    let result = thread::scope(|scope| {
        scope.spawn(|| {
            ready.wait();
            authority.revoke(Some(lease));
        });
        ready.wait();
        acquire(&next)
    });
    let replacement = match result {
        Ok(lease) => lease,
        Err(ContextError::Busy) => acquire(&next).ok().expect("replacement after revoke"),
        Err(_) => panic!("unexpected replacement failure"),
    };
    assert!(!authority.owns_context(&first));
    assert!(authority.owns_context(&next));
    assert!(matches!(acquire(&first), Err(ContextError::Busy)));
    authority.revoke(Some(replacement));
    assert!(matches!(acquire(&first), Err(ContextError::Denied)));
    assert!(!authority.owns_context(&first));
    assert!(!authority.owns_context(&next));
    policy.join().unwrap();
}

#[cfg(all(test, feature = "keystore"))]
#[test]
fn hosted_observation_is_private_optional_and_ends_once() -> std::io::Result<()> {
    use FixturePrincipal::*;
    use std::io::Read;
    use std::os::fd::OwnedFd;
    for count in [false, true] {
        let (channel, _policy) = UnixStream::pair()?;
        let mut owner = Authority::direct(channel, None)?;
        assert!(
            owner.first_use.is_none() && owner.transactions.is_none() && owner.capture.is_none()
        );
        let (out, mut input) = UnixStream::pair()?;
        input.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
        owner.observe(File::from(OwnedFd::from(out)), count);
        assert!(owner.capture.is_none());
        let trace = owner.first_use.as_ref().unwrap();
        let app = crate::android::visual_fixture::VisualFixture::Counter.app();
        let client = (50, VisualProbe(app));
        let host = (33, HostedActivity(app));
        trace.dispatched(
            host,
            (34, ServiceManager),
            0,
            3,
            Some(Offer {
                owner: host,
                binder: 11,
                name: "display".into(),
            }),
            None,
        );
        for _ in 0..2 {
            trace.dispatched(client, host, 11, 1, None, None);
            if let Some(totals) = &owner.transactions {
                let mut parcel = super::wire::Writer::default();
                parcel
                    .interface("org.example.Private")
                    .string("private argument");
                totals.call(client.1, host.1, &parcel.bytes, 1, false);
            }
        }
        owner.finish_observation()?;
        owner.finish_observation()?;
        let mut text = String::new();
        input.read_to_string(&mut text)?;
        assert_eq!(text.matches("binder-first ").count(), 1);
        assert_eq!(
            text.matches("binder-count-end ").count(),
            usize::from(count)
        );
        assert!(!text.contains("org.example") && !text.contains("private argument"));
        if count {
            assert!(text.contains("interface=<other> code=1 oneway=0 n=2"));
            assert!(text.ends_with("binder-count-end keys=1 absent=0\n"));
        }
    }
    Ok(())
}
