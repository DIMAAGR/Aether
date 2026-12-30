use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn request_binding(
        &mut self,
        at: usize,
        index: usize,
        again: bool,
    ) -> Result<(), Refusal> {
        let binding = &self.services.live[at].bindings[index];
        if binding.connections.is_empty() || binding.requested && !again {
            return Ok(());
        }
        let process = self.process_of(at).to_owned();
        let record = &mut self.services.live[at];
        let binding = &mut record.bindings[index];
        binding.requested = true;
        binding.bound = true;
        binding.rebind = false;
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        push_binder(&mut w, &mut objects, record.token);
        put_intent(&mut w, &binding.intent);
        w.i32(again.into()).i32(PROCESS_STATE_TOP).i64(0);
        self.send_in(
            &process,
            SCHEDULE_BIND_SERVICE,
            Parcel::new(w.bytes, objects),
        )
    }

    /// `IServiceConnection.connected`. A dead one is only reported.
    pub(super) fn connected(&self, class: &str, holder: Holder, binder: Option<u32>, dead: bool) {
        let connection = match holder {
            Holder::App(connection) => connection,
            Holder::Account(id) => return self.accounts.tell(id, binder.filter(|_| !dead)),
            Holder::Job(id) => return self.jobs.tell(id, binder.filter(|_| !dead)),
        };
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(CONNECTION).i32(1);
        w.string(&self.start.bind.package_name).string(class);
        match binder {
            Some(handle) => w.handle(&mut objects, handle),
            None => w.null_binder(),
        }
        w.i32(dead.into());
        if let Err(error) = (self.app).send(connection, 1, Parcel::new(w.bytes, objects)) {
            eprintln!("services: connection: {error}");
        }
    }

    /// Bind a service of this app. Whether there is one.
    pub(in super::super) fn bind_own(
        &mut self,
        intent: Intent,
        connection: Holder,
        flags: i64,
    ) -> Result<bool, Refusal> {
        let Some(service) = self.service_info(&intent)? else {
            eprintln!("services: no service of the app matches the Intent");
            return Ok(false);
        };
        self.bind_resolved(intent, connection, flags, service)
    }

    /// Consume the resolution checked by this request. Deferred requests
    /// still enter through bind_own when their process becomes ready.
    pub(in super::super) fn bind_resolved(
        &mut self,
        intent: Intent,
        connection: Holder,
        flags: i64,
        (class, info): (String, ServiceInfo),
    ) -> Result<bool, Refusal> {
        let auto_create = flags & BIND_AUTO_CREATE != 0;
        let previous = self.services.live.len();
        let at = self.service_record(class, info)?;
        if auto_create && let Err(reason) = self.reach_process(at) {
            eprintln!("services: {reason}");
            return Ok(false);
        }
        if let Err(reason) = self.bind_service(at, intent, connection, auto_create) {
            if at == previous {
                self.discard_idle(at);
            }
            return Err(reason);
        }
        Ok(true)
    }

    fn bind_service(
        &mut self,
        at: usize,
        intent: Intent,
        connection: Holder,
        auto_create: bool,
    ) -> Result<(), Refusal> {
        let all = self.services.live.iter().flat_map(|r| &r.bindings);
        if all.map(|b| b.connections.len()).sum::<usize>() >= MAX_CONNECTIONS {
            return Err(unanswered("too many service connections"));
        }
        self.services.hold_connection(self.app, connection)?;
        let record = &mut self.services.live[at];
        let index = match (record.bindings.iter()).position(|b| same_filter(&b.intent, &intent)) {
            Some(index) => index,
            None => {
                record.bindings.push(Binding {
                    intent,
                    requested: false,
                    published: None,
                    bound: false,
                    rebind: false,
                    connections: Vec::new(),
                });
                record.bindings.len() - 1
            }
        };
        let binding = &mut record.bindings[index];
        binding.connections.push(Connection {
            holder: connection,
            auto_create,
        });
        let first = binding.connections.len() == 1;
        let (published, rebind) = (binding.published, binding.rebind);
        if auto_create {
            self.bring_up(at)?;
        }
        if !self.services.live[at].running {
            return Ok(());
        }
        match published {
            Some(binder) => {
                self.connected(&self.services.live[at].class, connection, binder, false);
                if first && rebind {
                    self.request_binding(at, index, true)?;
                }
                Ok(())
            }
            None => self.request_binding(at, index, false),
        }
    }

    pub(super) fn publish_service(
        &mut self,
        token: u64,
        intent: &Intent,
        binder: Option<u32>,
    ) -> Result<(), Refusal> {
        let Some(at) = self
            .services
            .live
            .iter()
            .position(|record| record.token == token)
        else {
            return Ok(());
        };
        let Some(index) = self.services.live[at]
            .bindings
            .iter()
            .position(|b| same_filter(&b.intent, intent) && b.published.is_none())
        else {
            return Ok(());
        };
        if let Some(handle) = binder {
            self.services.hold(self.app, handle)?;
        }
        // Holding the publication changes held only. Notifications borrow live.
        let record = &mut self.services.live[at];
        let binding = &mut record.bindings[index];
        binding.requested = true;
        binding.published = Some(binder);
        let record = &self.services.live[at];
        for connection in &record.bindings[index].connections {
            self.connected(&record.class, connection.holder, binder, false);
        }
        Ok(())
    }

    pub(in super::super) fn unbind_service(&mut self, connection: Holder) -> Result<bool, Refusal> {
        let mut found = false;
        // Each pass can drop a record, so the positions are read again.
        while let Some((at, index, place)) = self.locate(connection) {
            found = true;
            let binding = &mut self.services.live[at].bindings[index];
            let auto_create = binding.connections.remove(place).auto_create;
            self.services.release_connection(self.app, connection);
            let record = &mut self.services.live[at];
            let binding = &mut record.bindings[index];
            if record.running && binding.connections.is_empty() && binding.bound {
                self.unbind(at, index)?;
            }
            self.after_disconnect(at, auto_create)?;
        }
        Ok(found)
    }

    fn after_disconnect(&mut self, at: usize, auto_create: bool) -> Result<(), Refusal> {
        if auto_create {
            return self.bring_down_if_unused(at);
        }
        self.discard_idle(at);
        Ok(())
    }

    // A refused connection or the last passive client can leave a record
    // that never ran. Keeping it would pin an otherwise idle background app.
    fn discard_idle(&mut self, at: usize) {
        let record = &self.services.live[at];
        if !record.running
            && !record.started
            && record.restart.is_none()
            && record.pending.is_empty()
            && record.delivered.is_empty()
            && record.notice == 0
            && record.foreground.is_none()
            && record.bindings.iter().all(|b| {
                b.connections.is_empty()
                    && !b.bound
                    && !b.requested
                    && !b.rebind
                    && b.published.is_none()
            })
        {
            self.services.live.remove(at);
        }
    }

    fn locate(&self, connection: Holder) -> Option<(usize, usize, usize)> {
        for (at, record) in self.services.live.iter().enumerate() {
            for (index, binding) in record.bindings.iter().enumerate() {
                let mut handles = binding.connections.iter().map(|c| c.holder);
                if let Some(place) = handles.position(|handle| handle == connection) {
                    return Some((at, index, place));
                }
            }
        }
        None
    }

    pub(super) fn unbind(&mut self, at: usize, index: usize) -> Result<(), Refusal> {
        let process = self.process_of(at).to_owned();
        let record = &mut self.services.live[at];
        let binding = &mut record.bindings[index];
        binding.bound = false;
        binding.rebind = false;
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        push_binder(&mut w, &mut objects, record.token);
        put_intent(&mut w, &binding.intent);
        self.send_in(
            &process,
            SCHEDULE_UNBIND_SERVICE,
            Parcel::new(w.bytes, objects),
        )
    }

    pub(super) fn unbind_finished(
        &mut self,
        token: u64,
        intent: &Intent,
        rebind: bool,
    ) -> Result<(), Refusal> {
        let services = &mut self.services.live;
        let Some(at) = services.iter().position(|r| r.token == token) else {
            return Ok(());
        };
        let bindings = &mut services[at].bindings;
        let Some(index) = (bindings.iter()).position(|b| same_filter(&b.intent, intent)) else {
            return Ok(());
        };
        if !rebind {
            return Ok(());
        }
        // Somebody bound again while the app was unbinding.
        if bindings[index].connections.is_empty() {
            bindings[index].rebind = true;
            Ok(())
        } else {
            self.request_binding(at, index, true)
        }
    }

    /// A binder a process gave to a service, a connection or a receiver died.
    pub(in super::super) fn service_binder_died(&mut self, handle: u32) {
        let Some(at) = self
            .services
            .held
            .iter()
            .position(|(held, _)| *held == handle)
        else {
            return;
        };
        self.services.held.swap_remove(at);
        self.broadcasts.died(handle);
        for record in &mut self.services.live {
            for binding in &mut record.bindings {
                if binding.published == Some(Some(handle)) {
                    binding.published = None;
                    binding.requested = false;
                }
            }
        }
        // `serviceDisconnected`: who held it is gone, and unbinds.
        while let Some((at, index, place)) = self.locate(Holder::App(handle)) {
            let record = &mut self.services.live[at];
            let binding = &mut record.bindings[index];
            let auto_create = binding.connections.remove(place).auto_create;
            let idle = record.running && binding.connections.is_empty() && binding.bound;
            let unbound = if idle { self.unbind(at, index) } else { Ok(()) };
            let ended = unbound.and_then(|()| self.after_disconnect(at, auto_create));
            if let Err(Refusal::Exception(_, reason)) = ended {
                eprintln!("services: {reason}");
            }
        }
        if let Err(error) = self.app.forget(handle, true) {
            eprintln!("services: release a dead binder: {error}");
        }
    }
}
