//! A Binder service whose implementation is host code. It is one more
//! participant of the session domain: the original Service Manager decides the
//! registration and the broker attaches the authenticated caller to each call.
pub(crate) mod artd;
#[cfg(feature = "keystore")]
pub(crate) mod launch;
use super::{
    Delivery, Domain, Parcel, STRONG, WEAK,
    parcel::{ACCEPT_FDS, FAILED_TRANSACTION, ONE_WAY},
    wire::{Reader, TYPE_HANDLE, Writer},
};
use std::{
    io::{self, ErrorKind},
    time::{Duration, Instant},
};

/// A hangup revokes a display but is a fault on a notification stream.
#[derive(Clone, Copy)]
pub(crate) enum HostEvent<'a> {
    Display {
        display: std::os::fd::BorrowedFd<'a>,
        preview: Option<std::os::fd::BorrowedFd<'a>>,
        input: [Option<std::os::fd::BorrowedFd<'a>>; crate::android::display::MAX_WINDOWS],
        deadline: Option<Instant>,
    },
    Activity {
        display: std::os::fd::BorrowedFd<'a>,
        finish: std::os::fd::BorrowedFd<'a>,
        choice: Option<std::os::fd::BorrowedFd<'a>>,
        /// What the user did with a notification of the app.
        notices: Option<std::os::fd::BorrowedFd<'a>>,
        storage: Option<std::os::fd::BorrowedFd<'a>>,
        /// The shared storage changed, for the observers of its media.
        media: Option<std::os::fd::BorrowedFd<'a>>,
        /// The routes of the Mac changed, for an app that follows its network.
        network: Option<std::os::fd::BorrowedFd<'a>>,
        /// What the web pages of the app said.
        pages: Option<std::os::fd::BorrowedFd<'a>>,
        /// An app was installed or removed, or an installation ended.
        packages: Option<std::os::fd::BorrowedFd<'a>>,
        deadline: Option<Instant>,
    },
    Readable(std::os::fd::BorrowedFd<'a>),
    Disconnect(std::os::fd::BorrowedFd<'a>),
    DisconnectUntil(std::os::fd::BorrowedFd<'a>, std::time::Instant),
}

const SERVICE_MANAGER: u32 = 0;
const CHECK_SERVICE: u32 = 2;
const ADD_SERVICE: u32 = 3;
const TYPE_BINDER: u32 = 0x7362_2a85;
// Operations over a reference, as the broker numbers them.
const RETAIN: u8 = 2;
const RELEASE: u8 = 3;
const DUMP_PRIORITY_DEFAULT: i32 = 8;
// Primary service node. Additional names on this endpoint need distinct nodes.
pub(crate) const NODE: u64 = 1;
// The service has one thread, so it reuses one receive slot.
const SLOT: u32 = 0;
// Also receives a synchronous reply during Service::answer while SLOT
// still belongs to the outer call.
const HELD_SLOT: u32 = 1;
const INVALID_OPERATION: i32 = -38;

/// Export a system-stable child Binder with the caller security context.
pub(crate) fn push_binder(reply: &mut Writer, offsets: &mut Vec<u64>, node: u64) {
    push_stable_binder(reply, offsets, node, Stability::System);
}

pub(crate) fn push_stable_binder(
    reply: &mut Writer,
    offsets: &mut Vec<u64>,
    node: u64,
    stability: Stability,
) {
    offsets.push(reply.bytes.len() as u64);
    reply
        .i32(TYPE_BINDER as i32)
        .i32(0x1000)
        .i64(node as i64)
        .i64(node as i64)
        .i32(stability as i32);
}

pub(crate) struct Call<'a> {
    pub(crate) node: u64,
    pub(crate) pid: u32,
    pub(crate) security_context: &'a [u8],
    pub(crate) code: u32,
    /// Android UID of the caller, taken from the admitted worker.
    pub(crate) uid: u32,
    pub(crate) parcel: &'a [u8],
    /// Where the parcel carries objects. A reference in it only lasts as long
    /// as the call.
    pub(crate) objects: &'a [u64],
}

/// Who may rely on the interface staying the same.
#[derive(Clone, Copy)]
pub(crate) enum Stability {
    System = 0b001100,
    Vintf = 0b111111,
}

/// What a service does with what reaches it.
pub(crate) trait Service {
    fn answer(&mut self, call: &Call<'_>) -> Parcel;
    /// Like [`Self::answer`], carrying a caller-shared input descriptor when
    /// the transport admitted one for this request.
    fn answer_with_file(&mut self, call: &Call<'_>, _file: Option<&std::fs::File>) -> Parcel {
        self.answer(call)
    }
    // Only the transport may select asynchronous delivery. There is no
    // caller PID in a one-way transaction, but UID and SID remain authoritative.
    fn oneway(&mut self, call: &Call<'_>) {
        drop(self.answer(call));
    }
    fn drawing(
        &mut self,
        _call: &Call<'_>,
        _producer: u32,
        _size: u64,
        _reader: &std::fs::File,
        _credit: Option<std::sync::Arc<std::fs::File>>,
    ) -> io::Result<()> {
        Err(ErrorKind::PermissionDenied.into())
    }
    fn reply_flags(&self, _node: u64, _code: u32) -> u32 {
        0
    }
    fn released(&mut self, _node: u64) {}
    fn active(&self) -> bool {
        true
    }
    /// A process watched with this cookie is gone.
    fn died(&mut self, _cookie: u64) {}
    /// Only services which must also inspect an independent host source
    /// need the bounded receive until that source joins the same wait.
    fn retry_pending(&self) -> bool {
        false
    }
    fn event_source(&mut self) -> io::Result<Option<HostEvent<'_>>> {
        Ok(None)
    }
    fn idle(&mut self) {}
}

impl<F: FnMut(&Call<'_>) -> Vec<u8>> Service for F {
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        Parcel::new(self(call), Vec::new())
    }
}

/// One participant of the session domain with a single thread.
pub(crate) struct HostClient {
    domain: Domain,
    tid: i64,
}

impl HostClient {
    pub(crate) fn new(domain: Domain) -> Self {
        Self {
            domain,
            tid: i64::from(crate::platforms::process::pid()),
        }
    }

    /// Call `handle` and keep the reply in `slot` until `free`.
    fn transact(&self, slot: u32, handle: u32, code: u32, parcel: &Parcel) -> io::Result<Vec<u8>> {
        Ok(std::mem::take(
            &mut self.transact_parcel(slot, handle, code, parcel)?.bytes,
        ))
    }

    fn transact_parcel(
        &self,
        slot: u32,
        handle: u32,
        code: u32,
        parcel: &Parcel,
    ) -> io::Result<Parcel> {
        self.transact_answering(slot, handle, code, parcel, &mut |_| None)
    }

    /// `expected` answers the questions that this call leads to.
    fn transact_answering(
        &self,
        slot: u32,
        handle: u32,
        code: u32,
        parcel: &Parcel,
        expected: &mut dyn FnMut(&Call<'_>) -> Option<Parcel>,
    ) -> io::Result<Parcel> {
        let flags = if parcel.clear {
            ACCEPT_FDS | super::CLEAR_BUF
        } else {
            ACCEPT_FDS
        };
        self.domain
            .submit_parcel(self.tid, false, handle, code, flags, parcel)?;
        loop {
            match self.next(slot, false, None)? {
                Some(Delivery::Parcel(reply)) if reply.reply => return Ok(reply.parcel),
                Some(Delivery::Parcel(nested)) => {
                    // eligible_transaction only routes a synchronous callback
                    // from this very callee while its outbound ticket is live.
                    // Never re-enter an authority with a borrowed outer call.
                    let oneway = nested.flags & ONE_WAY != 0;
                    let answer = (!oneway)
                        .then(|| {
                            expected(&Call {
                                node: nested.binder,
                                pid: nested.pid,
                                security_context: &nested.security_context,
                                code: nested.code,
                                uid: nested.uid,
                                parcel: &nested.parcel.bytes,
                                objects: &nested.parcel.offsets,
                            })
                        })
                        .flatten();
                    if let Some(answer) = answer {
                        drop(nested.parcel);
                        self.domain.free_buffer(slot)?;
                        self.domain
                            .submit_parcel(self.tid, true, 0, 0, 0, &answer)?;
                        continue;
                    }
                    eprintln!(
                        "binder: refused reentrant call code={} oneway={oneway}",
                        nested.code
                    );
                    drop(nested.parcel);
                    self.domain.free_buffer(slot)?;
                    if oneway {
                        return Err(ErrorKind::InvalidData.into());
                    }
                    let status = Parcel::new(INVALID_OPERATION.to_le_bytes().to_vec(), Vec::new());
                    self.domain
                        .submit_parcel(self.tid, true, 0, 0, super::STATUS_CODE, &status)?;
                }
                Some(Delivery::DeadReply) => return Err(ErrorKind::NotConnected.into()),
                Some(Delivery::Node { .. }) | None => {}
                Some(_) => return Err(ErrorKind::InvalidData.into()),
            }
        }
    }

    /// Call a service by name with no arguments. None means the original
    /// Service Manager does not show it to this participant.
    pub(crate) fn call_by_name(
        &self,
        name: &str,
        descriptor: &str,
        code: u32,
    ) -> io::Result<Option<Vec<u8>>> {
        let mut request = Writer::default();
        request.interface("android.os.IServiceManager").string(name);
        let parcel = Parcel::new(request.bytes, Vec::new());
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            // The reference in this reply lives as long as its buffer.
            let reply = self.transact(HELD_SLOT, SERVICE_MANAGER, CHECK_SERVICE, &parcel)?;
            let result = self.call_visible_service(&reply, descriptor, code);
            self.domain.free_buffer(HELD_SLOT)?;
            match result {
                // ServiceManager removes a dead node asynchronously. A dead handle
                // is still a failure unless a new lookup confirms absence.
                Err(error)
                    if error.kind() == ErrorKind::NotConnected && Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(10));
                }
                done => return done,
            }
        }
    }

    fn call_visible_service(
        &self,
        reply: &[u8],
        descriptor: &str,
        code: u32,
    ) -> io::Result<Option<Vec<u8>>> {
        let mut reply = Reader::new(reply);
        if reply.i32()? != 0 {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let (kind, _, handle) = (reply.i32()? as u32, reply.i32()?, reply.i32()?);
        if kind != TYPE_HANDLE {
            return Ok(None);
        }
        let mut request = Writer::default();
        request.interface(descriptor);
        let parcel = Parcel::new(request.bytes, Vec::new());
        let reply = self.transact(SLOT, handle as u32, code, &parcel)?;
        self.domain.free_buffer(SLOT)?;
        Ok(Some(reply))
    }

    /// A service that this participant keeps for as long as it lives.
    pub(crate) fn into_service(self, name: &str) -> io::Result<(Domain, u32)> {
        let service = HostService(self);
        let held = service.lookup(name)?;
        let handle = held.handle();
        std::mem::forget(held);
        Ok((service.0.domain, handle))
    }

    /// The next delivery other than a transfer of references to the node.
    fn next(
        &self,
        slot: u32,
        poll_host: bool,
        host: Option<HostEvent<'_>>,
    ) -> io::Result<Option<Delivery>> {
        let message = if poll_host {
            self.domain.receive_parcel(self.tid, slot, false)?
        } else {
            self.domain.receive_native(self.tid, slot, host)?
        };
        match message {
            Some(Delivery::Node {
                binder,
                cookie,
                acquire,
                release,
            }) => {
                for kind in [WEAK, STRONG] {
                    if acquire & kind != 0 {
                        self.domain.acknowledge(binder, cookie, kind)?;
                    }
                }
                Ok(Some(Delivery::Node {
                    binder,
                    cookie,
                    acquire,
                    release,
                }))
            }
            other => Ok(other),
        }
    }
}

pub(crate) struct HostService(HostClient);

pub(crate) struct HeldHandle<'a>(&'a Domain, u32);

impl HeldHandle<'_> {
    pub(crate) fn handle(&self) -> u32 {
        self.1
    }
}

impl Drop for HeldHandle<'_> {
    fn drop(&mut self) {
        let _ = self.0.change_reference(self.1, RELEASE);
    }
}

#[test]
fn void_calls_require_exact_success_without_objects() {
    let mut reply = Parcel::new(vec![0; 4], vec![]);
    HostService::void_status(&reply).unwrap();
    reply.offsets.push(0);
    assert!(HostService::void_status(&reply).is_err());
    for bytes in [vec![], vec![0; 3], vec![0; 5], vec![255; 4]] {
        assert!(HostService::void_status(&Parcel::new(bytes, vec![])).is_err());
    }
}

impl HostService {
    pub(crate) fn register(domain: Domain, name: &str, stability: Stability) -> io::Result<Self> {
        Self::register_with_flags(domain, name, stability, 0)
    }

    pub(crate) fn register_with_security_context(
        domain: Domain,
        name: &str,
        stability: Stability,
    ) -> io::Result<Self> {
        Self::register_with_flags(domain, name, stability, 0x1000)
    }

    fn register_with_flags(
        domain: Domain,
        name: &str,
        stability: Stability,
        flags: i32,
    ) -> io::Result<Self> {
        let service = Self::connect(domain)?;
        service.add_service(name, NODE, stability, flags)?;
        Ok(service)
    }

    /// A session can acquire its prerequisites before publishing any name.
    pub(crate) fn connect(domain: Domain) -> io::Result<Self> {
        let client = HostClient::new(domain);
        client.domain.transport_looper_entered()?;
        Ok(Self(client))
    }

    /// Call a watched binder and wait. `expected` answers the questions that
    /// the callee asks before it returns; any other is refused.
    pub(crate) fn ask(
        &self,
        handle: u32,
        code: u32,
        request: &Parcel,
        expected: &mut dyn FnMut(&Call<'_>) -> Option<Parcel>,
    ) -> io::Result<Parcel> {
        let mut reply = (self.0).transact_answering(HELD_SLOT, handle, code, request, expected)?;
        // No reference in the reply outlives its buffer.
        reply.offsets.clear();
        self.domain().free_buffer(HELD_SLOT)?;
        Ok(reply)
    }

    /// Synchronous void method with an AIDL status and no return objects.
    pub(crate) fn call_void(
        &self,
        target: &HeldHandle<'_>,
        code: u32,
        request: &Parcel,
    ) -> io::Result<()> {
        if !std::ptr::eq(target.0, self.domain()) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let reply = self
            .0
            .transact_parcel(HELD_SLOT, target.handle(), code, request)?;
        self.domain().free_buffer(HELD_SLOT)?;
        Self::void_status(&reply)
    }

    fn void_status(reply: &Parcel) -> io::Result<()> {
        if !reply.offsets.is_empty()
            || reply.file.is_some()
            || reply.region.is_some()
            || reply.tube.is_some()
        {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut reader = Reader::new(&reply.bytes);
        // EX_ILLEGAL_STATE: the target cannot do it now, but the caller may.
        const EX_ILLEGAL_STATE: i32 = -5;
        match reader.i32()? {
            0 if reader.is_empty() => Ok(()),
            0 => Err(ErrorKind::InvalidData.into()),
            EX_ILLEGAL_STATE => Err(ErrorKind::ResourceBusy.into()),
            _ => Err(ErrorKind::PermissionDenied.into()),
        }
    }

    pub(crate) fn add_service(
        &self,
        name: &str,
        node: u64,
        stability: Stability,
        flags: i32,
    ) -> io::Result<()> {
        let mut request = Writer::default();
        request.interface("android.os.IServiceManager").string(name);
        let offset = request.bytes.len() as u64;
        request
            .i32(TYPE_BINDER as i32)
            .i32(flags)
            .i64(node as i64)
            .i64(node as i64)
            .i32(stability as i32);
        self.register_object(request, vec![offset])
    }

    // The publisher and the owner are distinct Binder endpoints. Keep the
    // original caller for addService and pass the translated child unchanged.
    pub(crate) fn publish_child(
        &self,
        owner: &str,
        code: u32,
        request: &Parcel,
        name: &str,
    ) -> io::Result<HeldHandle<'_>> {
        let service = self.lookup(owner)?;
        let child = self.request_handle(service.handle(), code, request)?;
        if child.handle() == service.handle() {
            return Err(ErrorKind::InvalidData.into());
        }
        let (request, offsets) = Self::remote_registration(name, child.handle());
        self.register_object(request, offsets)?;
        Ok(child)
    }

    fn remote_registration(name: &str, handle: u32) -> (Writer, Vec<u64>) {
        let mut request = Writer::default();
        let mut offsets = Vec::new();
        request.interface("android.os.IServiceManager").string(name);
        request.handle(&mut offsets, handle);
        (request, offsets)
    }

    fn register_object(&self, mut request: Writer, offsets: Vec<u64>) -> io::Result<()> {
        request
            .i32(0) // allowIsolated
            .i32(DUMP_PRIORITY_DEFAULT);
        let parcel = Parcel::new(request.bytes, offsets);
        let reply = self
            .0
            .transact(SLOT, SERVICE_MANAGER, ADD_SERVICE, &parcel)?;
        self.0.domain.free_buffer(SLOT)?;
        match Reader::new(&reply).i32()? {
            0 => Ok(()),
            _ => Err(ErrorKind::PermissionDenied.into()),
        }
    }

    pub(crate) fn domain(&self) -> &Domain {
        &self.0.domain
    }

    // The incoming call owns SLOT. Pin a lookup result before releasing
    // the separate reply slot. ServiceManager still enforces visibility.
    pub(crate) fn lookup(&self, name: &str) -> io::Result<HeldHandle<'_>> {
        self.lookup_with(name, CHECK_SERVICE)
    }

    fn lookup_with(&self, name: &str, code: u32) -> io::Result<HeldHandle<'_>> {
        let mut request = Writer::default();
        request.interface("android.os.IServiceManager").string(name);
        self.request_handle(
            SERVICE_MANAGER,
            code,
            &Parcel::new(request.bytes, Vec::new()),
        )
    }

    fn request_handle(
        &self,
        target: u32,
        code: u32,
        request: &Parcel,
    ) -> io::Result<HeldHandle<'_>> {
        let result = self.0.transact_parcel(HELD_SLOT, target, code, request)?;
        let held = Self::service_handle(&result).and_then(|handle| self.retain(handle));
        self.domain().free_buffer(HELD_SLOT)?;
        held
    }

    fn service_handle(result: &Parcel) -> io::Result<u32> {
        let mut r = Reader::with_objects(&result.bytes, &result.offsets);
        if r.i32()? != 0 {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let handle = r.nullable_handle()?.ok_or(ErrorKind::NotFound)?;
        if !r.is_empty() {
            return Err(ErrorKind::InvalidData.into());
        }
        if handle == 0 {
            return Err(ErrorKind::InvalidInput.into());
        }
        Ok(handle)
    }

    pub(crate) fn retain(&self, handle: u32) -> io::Result<HeldHandle<'_>> {
        if handle == 0 {
            return Err(ErrorKind::InvalidInput.into());
        }
        self.domain().change_reference(handle, RETAIN)?;
        Ok(HeldHandle(self.domain(), handle))
    }

    /// Keep the binder of a call past its end, and learn of its death.
    pub(crate) fn watch(&self, handle: u32, cookie: u64) -> io::Result<()> {
        self.domain().change_reference(handle, RETAIN)?;
        let watching = self.domain().death_notification(true, Some(handle), cookie);
        if watching.is_err() {
            self.domain().change_reference(handle, RELEASE)?;
        }
        watching
    }

    /// Let go of a watched binder. `died` is whether its death arrived.
    pub(crate) fn forget(&self, handle: u32, cookie: u64, died: bool) -> io::Result<()> {
        if died {
            self.domain().death_notification(false, None, cookie)?;
        }
        self.domain()
            .death_notification(false, Some(handle), cookie)?;
        self.domain().change_reference(handle, RELEASE)
    }

    /// Call a watched binder without waiting for it.
    pub(crate) fn notify(&self, handle: u32, code: u32, parcel: Vec<u8>) -> io::Result<()> {
        self.notify_parcel(handle, code, Parcel::new(parcel, Vec::new()))
    }

    pub(crate) fn notify_parcel(&self, handle: u32, code: u32, parcel: Parcel) -> io::Result<()> {
        self.domain()
            .submit_parcel(self.0.tid, false, handle, code, ONE_WAY, &parcel)
    }

    /// Answer calls until the session ends.
    pub(crate) fn run<S: Service>(&self, service: &mut S) -> io::Result<()> {
        let ended = |error: &io::Error| {
            matches!(
                error.kind(),
                ErrorKind::UnexpectedEof
                    | ErrorKind::BrokenPipe
                    | ErrorKind::ConnectionReset
                    | ErrorKind::NotConnected
            )
        };
        while service.active() {
            service.idle();
            let call = match self
                .0
                .next(SLOT, service.retry_pending(), service.event_source()?)
            {
                Ok(Some(Delivery::Parcel(call))) if !call.reply => call,
                Ok(Some(Delivery::Death(cookie))) => {
                    service.died(cookie);
                    continue;
                }
                Ok(Some(Delivery::Node {
                    binder, release, ..
                })) => {
                    if release & STRONG != 0 {
                        service.released(binder);
                    }
                    continue;
                }
                Ok(_) => continue,
                Err(error) if ended(&error) => return Ok(()),
                Err(error) => return Err(error),
            };
            if call.parcel.clear {
                eprintln!("binder: TF_CLEAR_BUF method {}", call.code);
            }
            let request = Call {
                node: call.binder,
                pid: call.pid,
                security_context: &call.security_context,
                code: call.code,
                uid: call.uid,
                parcel: &call.parcel.bytes,
                objects: &call.parcel.offsets,
            };
            if let Some(super::SharedRegion::Drawing(size, producer)) = call.parcel.region {
                let reader = call.parcel.file.as_deref().ok_or(ErrorKind::InvalidData)?;
                if call.flags & ONE_WAY == 0 {
                    return Err(ErrorKind::InvalidData.into());
                }
                if let Err(error) = service.drawing(
                    &request,
                    producer,
                    size,
                    reader,
                    call.parcel.graphics_credit.clone(),
                ) {
                    eprintln!("binder: rejected drawing {error:?}");
                }
                drop(call.parcel);
                self.domain().free_buffer(SLOT)?;
                continue;
            }
            let reply = if call.flags & ONE_WAY != 0 {
                service.oneway(&request);
                None
            } else {
                let file = call
                    .parcel
                    .shared
                    .then(|| call.parcel.file.as_deref())
                    .flatten();
                Some(service.answer_with_file(&request, file))
            };
            // Erase sensitive bytes before returning the slot to the broker.
            drop(call.parcel);
            self.domain().free_buffer(SLOT)?;
            let Some(reply) = reply else { continue };
            if let Err(error) = self.0.domain.submit_parcel(
                self.0.tid,
                true,
                0,
                0,
                service.reply_flags(call.binder, call.code),
                &reply,
            ) && !ended(&error)
            {
                // As the driver, which fails the call and not the service.
                if error.kind() != ErrorKind::InvalidInput {
                    return Err(error);
                }
                eprintln!(
                    "binder: refused reply node={} code={}: {error}",
                    call.binder, call.code
                );
                let status = Parcel::new(FAILED_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
                self.domain()
                    .submit_parcel(self.0.tid, true, 0, 0, super::STATUS_CODE, &status)?;
            }
        }
        Ok(())
    }
}

#[test]
fn reentrant_callbacks_get_status_before_the_original_reply() -> io::Result<()> {
    for dead in [false, true] {
        let (socket, peer) = std::os::unix::net::UnixStream::pair()?;
        let client = HostClient::new(Domain::remote(
            socket,
            super::FixturePrincipal::SystemServer,
        )?);
        let broker = std::thread::spawn(move || {
            super::context_transport::reentrant_peer(peer, HELD_SLOT, dead)
        });
        let result = client.transact_parcel(HELD_SLOT, 7, 31, &Parcel::new(Vec::new(), Vec::new()));
        if dead {
            assert_eq!(result.err().unwrap().kind(), ErrorKind::NotConnected);
        } else {
            let reply = result?;
            client.domain.free_buffer(HELD_SLOT)?;
            HostService::void_status(&reply)?;
        }
        broker.join().unwrap()?;
    }
    Ok(())
}

#[cfg(test)]
mod publication_tests {
    use super::*;
    use crate::android::binder::{FixturePrincipal, parcel::Endpoint};

    #[test]
    fn publication_refuses_existing_window_or_invalid_start_before_lookup() {
        use crate::android::activity::authority::{ActivityAuthority, captured_start};
        let (socket, peer) = std::os::unix::net::UnixStream::pair().unwrap();
        let domain = Domain::remote(
            socket,
            captured_start()
                .host_principal(crate::android::visual_fixture::VisualFixture::Counter.app())
                .unwrap(),
        )
        .unwrap();
        drop(peer);
        let publisher = HostService(HostClient::new(domain));
        let mut start = captured_start();
        let mut duplicate = ActivityAuthority::new(&publisher, captured_start());
        assert_eq!(
            duplicate.publish_window(Duration::ZERO).unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        start.bind.services.retain(|(name, _)| name != "window");
        let screen = crate::android::display::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let mut clean = captured_start();
        clean.bind.services.retain(|(name, _)| name != "window");
        let app = crate::android::visual_fixture::VisualFixture::Counter.app();
        let other = crate::android::admission::AdmittedApp::all()
            .find(|v| *v != app)
            .unwrap();
        let mut plan = crate::display::private_display(screen).unwrap();
        let settings = clean.settings.take();
        assert_eq!(
            clean
                .prepare_windows(app, &mut plan, false)
                .unwrap_err()
                .kind(),
            ErrorKind::NotConnected
        );
        assert!(plan.windows.is_none());
        clean.settings = settings;
        assert!(clean.prepare_windows(other, &mut plan, false).is_err());
        assert!(plan.windows.is_none());
        let mut revoked = crate::display::private_display(screen).unwrap();
        revoked.revocation().revoke();
        assert_eq!(
            clean
                .prepare_windows(app, &mut revoked, false)
                .unwrap_err()
                .kind(),
            ErrorKind::NotConnected
        );
        clean.prepare_windows(app, &mut plan, false).unwrap();
        assert_eq!(
            clean
                .prepare_windows(app, &mut plan, false)
                .unwrap_err()
                .kind(),
            ErrorKind::AlreadyExists
        );
        let mut ready = ActivityAuthority::new(&publisher, clean);
        let _owner = ready.arm_finish(Duration::from_secs(15)).unwrap();
        assert!(ready.run_until_destroyed().is_err());
        fn sendable<T: Send + 'static>(_: T) {}
        sendable(plan);
        start.uid += 1;
        let mut invalid = ActivityAuthority::new(&publisher, start);
        assert_eq!(
            invalid.publish_window(Duration::ZERO).unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn the_manager_receives_the_compositor_node_through_the_publisher() {
        let owner = Endpoint::new(32, FixturePrincipal::SurfaceFlinger, None);
        let publisher = Endpoint::new(
            33,
            FixturePrincipal::HostedActivity(
                crate::android::visual_fixture::VisualFixture::Counter.app(),
            ),
            None,
        );
        let manager = Endpoint::new(34, FixturePrincipal::ServiceManager, None);
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.i32(0);
        push_binder(&mut w, &mut objects, 5);
        let mut reply = Parcel::new(w.bytes, objects);
        assert!(HostService::service_handle(&reply).is_err());
        reply
            .transfer(&owner, 32, &publisher, |_| Ok(true))
            .unwrap();
        let handle = HostService::service_handle(&reply).unwrap();
        publisher.change_reference(handle, RETAIN).unwrap();
        drop(reply);
        let (w, offsets) = HostService::remote_registration("window", handle);
        let mut call = Parcel::new(w.bytes, offsets);
        use crate::android::binder::offers::Offer;
        assert!(
            matches!(Offer::decode(&publisher, manager.principal, 3, &call),
            Some(Offer { owner: (32, FixturePrincipal::SurfaceFlinger), binder: 5, name }) if name == "window")
        );
        assert!(Offer::decode(&owner, manager.principal, 3, &call).is_none());
        let (wrong, offsets) = HostService::remote_registration("package", handle);
        assert!(
            Offer::decode(
                &publisher,
                manager.principal,
                3,
                &Parcel::new(wrong.bytes, offsets)
            )
            .is_none()
        );
        assert!(
            call.transfer(&publisher, 33, &manager, |_| Ok(false))
                .is_err()
        );
        call.transfer(&publisher, 33, &manager, |_| Ok(true))
            .unwrap();
        call.transfer(&manager, 34, &owner, |_| Ok(true)).unwrap();
        let mut read = Reader::with_objects(&call.bytes, &call.offsets);
        read.interface("android.os.IServiceManager").unwrap();
        assert_eq!(read.string().unwrap(), "window");
        assert_eq!(read.nullable_local_binder().unwrap(), Some(5));
        assert!(read.is_empty());
        publisher.change_reference(handle, RELEASE).unwrap();
        let (w, offsets) = HostService::remote_registration("window", handle);
        let mut expired = Parcel::new(w.bytes, offsets);
        assert!(
            expired
                .transfer(&publisher, 33, &manager, |_| Ok(true))
                .is_err()
        );
    }
}
