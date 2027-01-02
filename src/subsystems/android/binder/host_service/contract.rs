//! Borrow each delivery only until its slot is released by the host loop.
use super::super::parcel::ReceivedParcel;
use super::*;
use crate::core::constants::android::interfaces::SERVICE_MANAGER_DESCRIPTOR;
use std::io::Write as _;

pub(super) fn service_request(name: &str) -> Writer {
    let mut request = Writer::default();
    request.interface(SERVICE_MANAGER_DESCRIPTOR).string(name);
    request
}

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
    write_local_binder(
        reply,
        node,
        stability,
        crate::core::constants::android::binder::FLAT_BINDER_FLAG_TXN_SECURITY_CTX as i32,
    );
}

pub(super) fn write_local_binder(reply: &mut Writer, node: u64, stability: Stability, flags: i32) {
    reply
        .i32(TYPE_BINDER as i32)
        .i32(flags)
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

impl<'a> Call<'a> {
    /// The authority and a synchronous callback must see the same admitted
    /// identity. Neither projection may outlive the received parcel.
    pub(super) fn borrowed(call: &'a ReceivedParcel) -> Self {
        Self {
            node: call.binder,
            pid: call.pid,
            security_context: &call.security_context,
            code: call.code,
            uid: call.uid,
            parcel: &call.parcel.bytes,
            objects: &call.parcel.offsets,
        }
    }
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

impl HostService {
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
                let _ = writeln!(std::io::stderr(), "binder: TF_CLEAR_BUF method {}", call.code);
            }
            let request = Call::borrowed(&call);
            if let Some(super::super::SharedRegion::Drawing(size, producer)) = call.parcel.region {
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
                    let _ = writeln!(std::io::stderr(), "binder: rejected drawing {error:?}");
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
                let _ = writeln!(
                    std::io::stderr(),
                    "binder: refused reply node={} code={}: {error}",
                    call.binder, call.code
                );
                let status = Parcel::new(FAILED_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
                self.domain().submit_parcel(
                    self.0.tid,
                    true,
                    0,
                    0,
                    super::super::STATUS_CODE,
                    &status,
                )?;
            }
        }
        Ok(())
    }
}
