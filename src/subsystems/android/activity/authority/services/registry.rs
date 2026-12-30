use super::*;

impl Services {
    pub(super) fn find(&mut self, token: u64) -> Option<&mut Record> {
        self.live.iter_mut().find(|record| record.token == token)
    }

    pub(in super::super) fn in_use(&self) -> bool {
        !self.live.is_empty()
    }

    pub(in super::super) fn hold<A: App>(&mut self, app: &A, handle: u32) -> Result<(), Refusal> {
        if let Some((_, count)) = self.held.iter_mut().find(|(held, _)| *held == handle) {
            *count += 1;
            return Ok(());
        }
        app.watch(handle)
            .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "dead service binder".into()))?;
        self.held.push((handle, 1));
        Ok(())
    }

    pub(super) fn hold_connection<A: App>(
        &mut self,
        app: &A,
        holder: Holder,
    ) -> Result<(), Refusal> {
        match holder {
            Holder::App(handle) => self.hold(app, handle),
            Holder::Account(_) | Holder::Job(_) => Ok(()),
        }
    }

    pub(super) fn release_connection<A: App>(&mut self, app: &A, holder: Holder) {
        if let Holder::App(handle) = holder {
            self.release(app, handle);
        }
    }

    pub(in super::super) fn release<A: App>(&mut self, app: &A, handle: u32) {
        let Some(at) = self.held.iter().position(|(held, _)| *held == handle) else {
            return;
        };
        self.held[at].1 -= 1;
        if self.held[at].1 == 0 {
            self.held.swap_remove(at);
            if let Err(error) = app.forget(handle, false) {
                eprintln!("services: release binder: {error}");
            }
        }
    }

    /// The session ends and the process goes with its services.
    pub(in super::super) fn close<A: App>(&mut self, app: &A) {
        self.live.clear();
        for (handle, _) in std::mem::take(&mut self.held) {
            let _ = app.forget(handle, false);
        }
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    /// `ActiveServices.retrieveServiceLocked`.
    pub(super) fn retrieve(&mut self, intent: &Intent) -> Result<Option<usize>, Refusal> {
        let Some((class, info)) = self.service_info(intent)? else {
            eprintln!("services: no service of the app matches the Intent");
            return Ok(None);
        };
        self.service_record(class, info).map(Some)
    }

    pub(super) fn service_record(
        &mut self,
        class: String,
        info: ServiceInfo,
    ) -> Result<usize, Refusal> {
        let services = &mut self.services;
        if let Some(at) = services.live.iter().position(|r| r.class == class) {
            return Ok(at);
        }
        if services.live.len() >= MAX_SERVICES {
            return Err(unanswered("too many services"));
        }
        services.live.push(Record {
            token: FIRST_SERVICE_NODE + services.issued,
            class,
            info,
            running: false,
            started: false,
            last_start: 0,
            pending: VecDeque::new(),
            delivered: Vec::new(),
            sticky: false,
            crashes: 0,
            restart: None,
            restarted: None,
            delay: RESTART_DELAY,
            foreground: None,
            notice: 0,
            bindings: Vec::new(),
        });
        services.issued += 1;
        Ok(services.live.len() - 1)
    }
}
