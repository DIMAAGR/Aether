//! A Binder service whose implementation is host code. It is one more
//! participant of the session domain: the original Service Manager decides the
//! registration and the broker attaches the authenticated caller to each call.
use super::{
    Delivery, Domain, Parcel, STRONG, WEAK,
    parcel::{ACCEPT_FDS, ONE_WAY},
    wire::{Reader, Writer},
};
use std::io::{self, ErrorKind};

const SERVICE_MANAGER: u32 = 0;
const CHECK_SERVICE: u32 = 2;
const ADD_SERVICE: u32 = 3;
const TYPE_BINDER: u32 = 0x7362_2a85;
const TYPE_HANDLE: u32 = 0x7368_2a85;
const SYSTEM_STABILITY: i32 = 12;
const DUMP_PRIORITY_DEFAULT: i32 = 8;
// One service per process: the node only has to be nonzero and constant.
const NODE: u64 = 1;
// The service has one thread, so it reuses one receive slot.
const SLOT: u32 = 0;
const HELD_SLOT: u32 = 1;

pub(crate) struct Call<'a> {
    pub(crate) code: u32,
    /// Android UID of the caller, taken from the admitted worker.
    pub(crate) uid: u32,
    pub(crate) parcel: &'a [u8],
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
        self.domain
            .submit_parcel(self.tid, false, handle, code, ACCEPT_FDS, parcel)?;
        loop {
            match self.next(slot)? {
                Some(Delivery::Parcel(reply)) if reply.reply => return Ok(reply.parcel.bytes),
                Some(Delivery::DeadReply) => return Err(ErrorKind::NotConnected.into()),
                Some(_) => return Err(ErrorKind::InvalidData.into()),
                None => {}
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
        // The reference in this reply lives as long as its buffer.
        let reply = self.transact(HELD_SLOT, SERVICE_MANAGER, CHECK_SERVICE, &parcel)?;
        let mut reply = Reader::new(&reply);
        if reply.i32()? != 0 {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let result = match (reply.i32()? as u32, reply.i32()?, reply.i32()?) {
            (TYPE_HANDLE, _, handle) => {
                let mut request = Writer::default();
                request.interface(descriptor);
                let parcel = Parcel::new(request.bytes, Vec::new());
                let reply = self.transact(SLOT, handle as u32, code, &parcel)?;
                self.domain.free_buffer(SLOT)?;
                Some(reply)
            }
            _ => None,
        };
        self.domain.free_buffer(HELD_SLOT)?;
        Ok(result)
    }

    /// The next delivery other than a transfer of references to the node.
    fn next(&self, slot: u32) -> io::Result<Option<Delivery>> {
        match self.domain.receive_parcel(self.tid, slot, false)? {
            Some(Delivery::Node {
                binder,
                cookie,
                acquire,
                ..
            }) => {
                // The node lives as long as the process: only retains are acknowledged.
                for kind in [WEAK, STRONG] {
                    if acquire & kind != 0 {
                        self.domain.acknowledge(binder, cookie, kind)?;
                    }
                }
                Ok(None)
            }
            other => Ok(other),
        }
    }
}

pub(crate) struct HostService(HostClient);

impl HostService {
    pub(crate) fn register(domain: Domain, name: &str) -> io::Result<Self> {
        let client = HostClient::new(domain);
        client.domain.transport_looper_entered()?;
        let mut request = Writer::default();
        request.interface("android.os.IServiceManager").string(name);
        let offset = request.bytes.len() as u64;
        request
            .i32(TYPE_BINDER as i32)
            .i32(0)
            .i64(NODE as i64)
            .i64(NODE as i64)
            .i32(SYSTEM_STABILITY)
            .i32(0) // allowIsolated
            .i32(DUMP_PRIORITY_DEFAULT);
        let parcel = Parcel::new(request.bytes, vec![offset]);
        let reply = client.transact(SLOT, SERVICE_MANAGER, ADD_SERVICE, &parcel)?;
        client.domain.free_buffer(SLOT)?;
        match Reader::new(&reply).i32()? {
            0 => Ok(Self(client)),
            _ => Err(ErrorKind::PermissionDenied.into()),
        }
    }

    pub(crate) fn domain(&self) -> &Domain {
        &self.0.domain
    }

    /// Answer calls until the session ends.
    pub(crate) fn run(&self, mut handle: impl FnMut(Call<'_>) -> Vec<u8>) -> io::Result<()> {
        let ended = |error: &io::Error| {
            matches!(
                error.kind(),
                ErrorKind::UnexpectedEof
                    | ErrorKind::BrokenPipe
                    | ErrorKind::ConnectionReset
                    | ErrorKind::NotConnected
            )
        };
        loop {
            let call = match self.0.next(SLOT) {
                Ok(Some(Delivery::Parcel(call))) if !call.reply => call,
                Ok(_) => continue,
                Err(error) if ended(&error) => return Ok(()),
                Err(error) => return Err(error),
            };
            self.domain().free_buffer(SLOT)?;
            let reply = handle(Call {
                code: call.code,
                uid: call.uid,
                parcel: &call.parcel.bytes,
            });
            if call.flags & ONE_WAY != 0 {
                continue;
            }
            let reply = Parcel::new(reply, Vec::new());
            if let Err(error) = self
                .0
                .domain
                .submit_parcel(self.0.tid, true, 0, 0, 0, &reply)
                && !ended(&error)
            {
                return Err(error);
            }
        }
    }
}
