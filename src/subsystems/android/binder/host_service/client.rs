//! The caller owns the receive slot even while answering a nested request.
use crate::core::constants::android::interfaces::SERVICE_MANAGER_DESCRIPTOR;
use super::*;
use std::io::Write as _;

impl HostClient {
    pub(crate) fn new(domain: Domain) -> Self {
        Self {
            domain,
            tid: i64::from(crate::platforms::process::pid()),
        }
    }

    /// Call `handle` and keep the reply in `slot` until `free`.
    pub(super) fn transact(
        &self,
        slot: u32,
        handle: u32,
        code: u32,
        parcel: &Parcel,
    ) -> io::Result<Vec<u8>> {
        Ok(std::mem::take(
            &mut self.transact_parcel(slot, handle, code, parcel)?.bytes,
        ))
    }

    pub(super) fn transact_parcel(
        &self,
        slot: u32,
        handle: u32,
        code: u32,
        parcel: &Parcel,
    ) -> io::Result<Parcel> {
        self.transact_answering(slot, handle, code, parcel, &mut |_| None)
    }

    /// `expected` answers the questions that this call leads to.
    pub(super) fn transact_answering(
        &self,
        slot: u32,
        handle: u32,
        code: u32,
        parcel: &Parcel,
        expected: &mut dyn FnMut(&Call<'_>) -> Option<Parcel>,
    ) -> io::Result<Parcel> {
        let flags = if parcel.clear {
            ACCEPT_FDS | super::super::CLEAR_BUF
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
                        .then(|| expected(&Call::borrowed(&nested)))
                        .flatten();
                    if let Some(answer) = answer {
                        drop(nested.parcel);
                        self.domain.free_buffer(slot)?;
                        self.domain
                            .submit_parcel(self.tid, true, 0, 0, 0, &answer)?;
                        continue;
                    }
                    let _ = writeln!(
                        std::io::stderr(),
                        "binder: refused reentrant call code={} oneway={oneway}",
                        nested.code
                    );
                    drop(nested.parcel);
                    self.domain.free_buffer(slot)?;
                    if oneway {
                        return Err(ErrorKind::InvalidData.into());
                    }
                    let status = Parcel::new(INVALID_OPERATION.to_le_bytes().to_vec(), Vec::new());
                    self.domain.submit_parcel(
                        self.tid,
                        true,
                        0,
                        0,
                        super::super::STATUS_CODE,
                        &status,
                    )?;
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
        request.interface(SERVICE_MANAGER_DESCRIPTOR).string(name);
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
    pub(super) fn next(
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
