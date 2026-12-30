use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    /// `startServiceLocked`: the class it started, or none that matches.
    pub(in super::super) fn start_own_service(
        &mut self,
        intent: Intent,
    ) -> Result<Option<Result<String, String>>, Refusal> {
        let Some(at) = self.retrieve(&intent)? else {
            return Ok(None);
        };
        if let Err(reason) = self.reach_process(at) {
            return Ok(Some(Err(reason)));
        }
        self.start_service(at, intent).map(|class| Some(Ok(class)))
    }

    pub(super) fn process_of(&self, at: usize) -> &str {
        let process = &self.services.live[at].info.component.process_name;
        process.as_deref().unwrap_or(&self.start.bind.process_name)
    }

    /// Have the process of a service, or forget a service nobody uses yet.
    pub(super) fn reach_process(&mut self, at: usize) -> Result<(), String> {
        let process = self.process_of(at).to_owned();
        self.ensure_process(&process)
            .map_err(|Refusal::Exception(_, reason)| {
                let record = &self.services.live[at];
                let used = |binding: &Binding| !binding.connections.is_empty();
                if !record.started && !record.bindings.iter().any(used) {
                    self.services.live.remove(at);
                }
                reason
            })
    }

    fn start_service(&mut self, at: usize, intent: Intent) -> Result<String, Refusal> {
        let record = &mut self.services.live[at];
        record.started = true;
        record.last_start = record.last_start.checked_add(1).unwrap_or(1);
        record.pending.push_back(StartItem {
            id: record.last_start,
            intent: Some(intent),
            deliveries: 0,
        });
        let class = record.class.clone();
        self.bring_up(at)?;
        Ok(class)
    }

    /// `realStartServiceLocked`, or only the new arguments when it runs.
    pub(super) fn bring_up(&mut self, at: usize) -> Result<(), Refusal> {
        let record = &self.services.live[at];
        // It waits for its restart, whoever asks meanwhile.
        if record.restart.is_some() {
            return Ok(());
        }
        if !record.running {
            let process = self.process_of(at).to_owned();
            let record = &mut self.services.live[at];
            record.running = true;
            let mut w = Writer::default();
            let mut objects = Vec::new();
            w.interface(bind::DESCRIPTOR);
            push_binder(&mut w, &mut objects, record.token);
            w.i32(1);
            record.info.write_to(&mut w);
            w.i32(1);
            self.start.bind.compat.write(&mut w);
            w.i32(PROCESS_STATE_TOP);
            #[cfg(feature = "counter-audit")]
            eprintln!("services: create {}", record.class);
            self.send_in(
                &process,
                SCHEDULE_CREATE_SERVICE,
                Parcel::new(w.bytes, objects),
            )?;
            for index in 0..self.services.live[at].bindings.len() {
                self.request_binding(at, index, false)?;
            }
        }
        self.send_arguments(at)
    }

    fn send_arguments(&mut self, at: usize) -> Result<(), Refusal> {
        if self.services.live[at].pending.is_empty() {
            return Ok(());
        }
        let process = self.process_of(at).to_owned();
        let record = &mut self.services.live[at];
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        push_binder(&mut w, &mut objects, record.token);
        // ParceledListSlice<ServiceStartArgs>.
        record.delivered.reserve(record.pending.len());
        w.inline_list(START_ARGS, record.pending.drain(..), |w, mut item| {
            // Service.START_FLAG_REDELIVERY.
            w.i32(0).i32(item.id);
            w.i32(i32::from(item.deliveries > 0));
            match &item.intent {
                Some(intent) => put_intent_with_objects(w, &mut objects, intent, |node| {
                    self.senders.issued(node)
                }),
                None => {
                    w.i32(0);
                }
            }
            item.deliveries += 1;
            record.delivered.push(item);
        });
        self.send_in(
            &process,
            SCHEDULE_SERVICE_ARGS,
            Parcel::new(w.bytes, objects),
        )
    }

    pub(super) fn stop_token(
        &mut self,
        class: &str,
        token: u64,
        start: i32,
    ) -> Result<bool, Refusal> {
        let Some(at) = (self.services.live.iter())
            .position(|record| record.token == token && record.class == class)
        else {
            return Ok(false);
        };
        let record = &mut self.services.live[at];
        if start >= 0 {
            if let Some(until) = record.delivered.iter().position(|item| item.id == start) {
                record.delivered.drain(..=until);
            }
            if record.last_start != start {
                return Ok(false);
            }
        }
        record.started = false;
        self.bring_down_if_unused(at)?;
        Ok(true)
    }

    pub(super) fn bring_down_if_unused(&mut self, at: usize) -> Result<(), Refusal> {
        let record = &self.services.live[at];
        let mut connections = record.bindings.iter().flat_map(|b| &b.connections);
        if record.started || connections.any(|connection| connection.auto_create) {
            return Ok(());
        }
        for index in 0..record.bindings.len() {
            if self.services.live[at].running && self.services.live[at].bindings[index].bound {
                self.unbind(at, index)?;
            }
        }
        self.end_service(at, true);
        let record = self.services.live.remove(at);
        for binding in &record.bindings {
            for connection in &binding.connections {
                self.connected(&record.class, connection.holder, None, true);
                self.services
                    .release_connection(self.app, connection.holder);
            }
            if let Some(Some(binder)) = binding.published {
                self.services.release(self.app, binder);
            }
        }
        if !record.running {
            return Ok(());
        }
        #[cfg(feature = "counter-audit")]
        eprintln!("services: stop {}", record.class);
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(bind::DESCRIPTOR);
        push_binder(&mut w, &mut objects, record.token);
        let process = record
            .info
            .component
            .process_name
            .unwrap_or_else(|| self.start.bind.process_name.clone());
        self.send_in(
            &process,
            SCHEDULE_STOP_SERVICE,
            Parcel::new(w.bytes, objects),
        )
    }

    /// `killServicesLocked`: what ran in a process that ended is scheduled
    /// again while somebody needs it.
    pub(in super::super) fn process_ended(&mut self, process: &str) {
        self.receivers_ended(process);
        let now = Instant::now();
        let mut at = 0;
        while at < self.services.live.len() {
            if !self.services.live[at].running || self.process_of(at) != process {
                at += 1;
                continue;
            }
            self.end_service(at, true);
            let mut stale = Vec::new();
            let record = &mut self.services.live[at];
            record.running = false;
            record.foreground = None;
            record.crashes += 1;
            for binding in &mut record.bindings {
                for connection in &binding.connections {
                    // `onServiceDisconnected`: the run ends with its process.
                    if let Holder::Job(id) = connection.holder {
                        self.jobs.tell(id, None);
                    }
                }
                binding.requested = false;
                binding.bound = false;
                binding.rebind = false;
                stale.extend(binding.published.take().flatten());
            }
            // The Intents it did not finish come first again.
            for item in record.delivered.drain(..).rev() {
                if item.intent.is_some() && item.deliveries < MAX_DELIVERIES {
                    record.pending.push_front(item);
                }
            }
            if !record.sticky && record.pending.is_empty() {
                record.started = false;
            }
            let bound = (record.bindings.iter())
                .flat_map(|binding| &binding.connections)
                .any(|connection| connection.auto_create);
            let returns = (record.started || bound) && record.crashes < MAX_CRASHES;
            if returns {
                if record.started && record.pending.is_empty() {
                    record.last_start = record.last_start.checked_add(1).unwrap_or(1);
                    record.pending.push_back(StartItem {
                        id: record.last_start,
                        intent: None,
                        deliveries: 0,
                    });
                }
                match record.restarted {
                    None => {}
                    Some(last) if now.duration_since(last) > RESTART_RESET => {
                        record.crashes = 1;
                        record.delay = RESTART_DELAY;
                    }
                    Some(_) => record.delay *= RESTART_FACTOR,
                }
                record.restart = Some(now + record.delay);
                record.restarted = record.restart;
                at += 1;
            }
            for handle in stale {
                self.services.release(self.app, handle);
            }
            if !returns {
                self.drop_service(at);
            }
        }
    }

    /// Nobody brings it back: who is connected hears that it is gone.
    fn drop_service(&mut self, at: usize) {
        let record = self.services.live.remove(at);
        for connection in record.bindings.iter().flat_map(|b| &b.connections) {
            self.connected(&record.class, connection.holder, None, true);
            self.services
                .release_connection(self.app, connection.holder);
        }
    }

    /// Run the services whose wait is over. Answers when the next one is due.
    pub(in super::super) fn restart_services(&mut self) -> Option<Instant> {
        let now = Instant::now();
        let due = |record: &Record| record.restart.is_some_and(|at| at <= now);
        while let Some(at) = self.services.live.iter().position(due) {
            self.services.live[at].restart = None;
            let brought = match self.reach_process(at) {
                Ok(()) => (self.bring_up(at)).map_err(|Refusal::Exception(_, reason)| reason),
                Err(reason) => Err(reason),
            };
            if let Err(reason) = brought {
                eprintln!("services: no restart: {reason}");
                if at < self.services.live.len() {
                    self.drop_service(at);
                }
            }
        }
        (self.services.live.iter())
            .filter_map(|record| record.restart)
            .min()
    }
}
