//! A lease and its readiness belong to the same live manager endpoint.
use super::*;

pub(super) fn host_ready(signal: std::os::fd::BorrowedFd<'_>, host: HostEvent<'_>) -> std::io::Result<bool> {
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

impl Drop for RemoteLease {
    fn drop(&mut self) {
        self.0.release();
    }
}

impl Authority {
    pub(in super::super) fn new(channel: UnixStream, readiness: Option<Readiness>) -> std::io::Result<Self> {
        let mut broker = Self::direct(channel, readiness)?;
        broker.first_use = FirstUse::enabled();
        broker.transactions = TransactionCount::enabled();
        broker.capture = ReferenceCapture::enabled();
        Ok(broker)
    }

    #[cfg(feature = "keystore")]
    pub(in super::super) fn observe(&mut self, output: File, count: bool) {
        self.first_use = Some(FirstUse::new(Some(output)));
        self.transactions = count.then(Box::default);
    }

    pub(in super::super) fn finish_observation(&mut self) -> std::io::Result<()> {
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
    pub(in super::super) fn direct(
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
impl Authority {
    pub(in super::super) fn owns_context(&self, endpoint: &Arc<Endpoint>) -> bool {
        let context = self.context.lock().unwrap_or_else(|e| e.into_inner());
        context.node.strong_count() != 0 && context.endpoint.ptr_eq(&Arc::downgrade(endpoint))
    }

    pub(in super::super) fn manager_is_listening(&self) -> bool {
        let context = self.context.lock().unwrap_or_else(|e| e.into_inner());
        context.node.strong_count() != 0
            && context
                .endpoint
                .upgrade()
                .is_some_and(|endpoint| endpoint.has_active_looper())
    }

    pub(in super::super) fn require_manager_policy(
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

    pub(in super::super) fn compute_access(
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

    pub(in super::super) fn install_context(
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

    pub(in super::super) fn revoke(&self, lease: Option<Lease>) {
        let _context = self.context.lock().unwrap_or_else(|e| e.into_inner());
        if lease.is_some()
            && let Some(property) = &self.readiness
            && let Err(error) = property
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .update(false)
        {
            let _ = writeln!(std::io::stderr(), "binder readiness revocation: {error}");
        }
        drop(lease);
    }

    pub(in super::super) fn publish_readiness(&self, endpoint: &Arc<Endpoint>) -> std::io::Result<()> {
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
}
