//! Keep lookup, publication and reference rollback together for each domain.
use super::*;
use crate::core::constants::android::interfaces::SERVICE_MANAGER_DESCRIPTOR;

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

impl HostService {
    pub(crate) fn register(domain: Domain, name: &str, stability: Stability) -> io::Result<Self> {
        Self::register_with_flags(domain, name, stability, 0)
    }

    pub(crate) fn register_with_security_context(
        domain: Domain,
        name: &str,
        stability: Stability,
    ) -> io::Result<Self> {
        use crate::core::constants::android::binder::FLAT_BINDER_FLAG_TXN_SECURITY_CTX;
        Self::register_with_flags(domain, name, stability, FLAT_BINDER_FLAG_TXN_SECURITY_CTX as i32)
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

    pub(super) fn void_status(reply: &Parcel) -> io::Result<()> {
        if !reply.offsets.is_empty()
            || reply.file.is_some()
            || reply.region.is_some()
            || reply.tube.is_some()
        {
            return Err(ErrorKind::InvalidData.into());
        }
        let mut reader = Reader::new(&reply.bytes);
        // EX_ILLEGAL_STATE: the target cannot do it now, but the caller may.
        use crate::core::constants::android::parcel::EX_ILLEGAL_STATE;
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
        request.interface(SERVICE_MANAGER_DESCRIPTOR).string(name);
        let offset = request.bytes.len() as u64;
        contract::write_local_binder(&mut request, node, stability, flags);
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

    pub(super) fn remote_registration(name: &str, handle: u32) -> (Writer, Vec<u64>) {
        let mut request = Writer::default();
        let mut offsets = Vec::new();
        request.interface(SERVICE_MANAGER_DESCRIPTOR).string(name);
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

    pub(super) fn lookup_with(&self, name: &str, code: u32) -> io::Result<HeldHandle<'_>> {
        let mut request = Writer::default();
        request.interface(SERVICE_MANAGER_DESCRIPTOR).string(name);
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

    pub(super) fn service_handle(result: &Parcel) -> io::Result<u32> {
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
}
