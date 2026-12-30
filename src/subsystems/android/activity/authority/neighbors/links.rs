use super::*;

impl Neighbors {
    /// The session ends and lets go of the other apps.
    pub(in super::super) fn close<A: App>(&mut self, app: &A) {
        for neighbor in self.known.drain(..) {
            if let Some(root) = neighbor.root {
                let _ = app.forget(root, false);
            }
        }
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    /// The place of another app here, which may not be open yet.
    pub(super) fn neighbor(&mut self, package: String, uid: u32) -> Result<usize, Refusal> {
        let known = &mut self.neighbors.known;
        if let Some(at) = known.iter().position(|n| n.package == package) {
            return Ok(at);
        }
        if known.len() >= MAX_NEIGHBORS {
            return Err(unanswered("too many other apps"));
        }
        known.push(Neighbor {
            package,
            uid,
            root: None,
            links: Vec::new(),
            wanted: Vec::new(),
            accounts: Vec::new(),
            screens: Vec::new(),
            stays: None,
            due: None,
            asked: false,
            tries: 0,
        });
        Ok(known.len() - 1)
    }

    /// `bindService` of another app: the answer of `IActivityManager`, which
    /// is negative for a service that exists and is not for this app.
    pub(in super::super) fn bind_other(
        &mut self,
        intent: Intent,
        connection: u32,
        flags: i64,
    ) -> Result<i32, Refusal> {
        let Some(others) = &mut self.start.others else {
            return Ok(0);
        };
        let failed = |error: io::Error| unanswered(format!("another app: {error}"));
        let package = other_package(&intent, &self.start.bind.package_name)
            .ok_or_else(|| unanswered("no other app named"))?
            .to_owned();
        let Some(uid) = others.uid(&package).map_err(failed)? else {
            eprintln!("neighbors: {package} is not visible");
            return Ok(0);
        };
        let found = (others)
            .service(&intent, &holds(&self.start.permissions, self.start.uid))
            .map_err(failed)?;
        match found {
            None => return Ok(0),
            Some(Err(reason)) => {
                eprintln!("neighbors: {package}: {reason}");
                return Ok(-1);
            }
            Some(Ok(_)) => {}
        }
        let known = &self.neighbors.known;
        if known.iter().map(|n| n.links.len()).sum::<usize>() >= MAX_LINKS {
            return Err(unanswered("too many service connections"));
        }
        let at = self.neighbor(package, uid)?;
        if let Err(refusal) = self.services.hold(self.app, connection) {
            self.leave_neighbor(at);
            return Err(refusal);
        }
        self.neighbors.known[at].links.push(Link {
            connection,
            intent,
            flags,
        });
        if self.neighbors.known[at].root.is_some() {
            let last = self.neighbors.known[at].links.len() - 1;
            self.ask(at, last);
        } else {
            self.reach(at);
        }
        Ok(1)
    }

    /// Bring the other app in, unless it is already on the way.
    pub(super) fn reach(&mut self, at: usize) {
        let neighbor = &mut self.neighbors.known[at];
        if neighbor.asked || neighbor.due.is_some() {
            return;
        }
        let asked = match &mut self.start.others {
            Some(others) => others.reach(&neighbor.package),
            None => Err(io::ErrorKind::NotConnected.into()),
        };
        match asked {
            Ok(()) => {
                neighbor.asked = true;
                neighbor.due = Some(Instant::now() + ARRIVAL);
            }
            Err(error) => {
                eprintln!("neighbors: {}: {error}", neighbor.package);
                self.lost(at);
            }
        }
    }

    /// The other app is not here. While somebody wants it, it is brought
    /// back as Android restarts the process of a bound service.
    fn lost(&mut self, at: usize) {
        let neighbor = &mut self.neighbors.known[at];
        let was_here = neighbor.root.take().is_some();
        neighbor.asked = false;
        neighbor.due = None;
        let comes_back = was_here && neighbor.tries < MAX_RETRIES;
        self.lose_providers(at, comes_back);
        let stays = self.neighbors.known[at].stays.take();
        let accounts = std::mem::take(&mut self.neighbors.known[at].accounts);
        let (kept, gone): (Vec<_>, Vec<_>) = (accounts.into_iter())
            .partition(|asked| comes_back && !asked.on_screen && stays != Some(true));
        self.neighbors.known[at].accounts = kept;
        for asked in gone {
            // The user left the screen, and nobody can answer any more. The
            // app of Android would wait for as long as it wants to.
            let error = if asked.on_screen && stays == Some(false) {
                Outcome::Error(super::super::accounts::CANCELED, "canceled".into())
            } else {
                // Like a session of Android whose authenticator went away.
                Outcome::Error(1, "disconnected".into())
            };
            self.tell_asker(asked.asker, &error);
        }
        self.lose_screens(at, comes_back);
        if self.leave_neighbor(at) {
            return;
        }
        let neighbor = &mut self.neighbors.known[at];
        if neighbor.tries < MAX_RETRIES {
            neighbor.due = Some(Instant::now() + RETRY * RETRY_FACTOR.pow(neighbor.tries));
            neighbor.tries += 1;
        } else {
            eprintln!("neighbors: {} does not stay open", neighbor.package);
        }
    }

    pub(super) fn ask(&self, at: usize, index: usize) {
        let neighbor = &self.neighbors.known[at];
        let (Some(root), Some(link)) = (neighbor.root, neighbor.links.get(index)) else {
            return;
        };
        let mut w = Writer::default();
        let mut objects = Vec::new();
        w.interface(LINK);
        put_intent(&mut w, &link.intent);
        w.handle(&mut objects, link.connection);
        w.i64(link.flags);
        if let Err(error) = self.app.send(root, BIND, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: {}: {error}", neighbor.package);
        }
    }

    /// Whether this connection was to another app.
    pub(in super::super) fn unbind_other(&mut self, connection: u32) -> bool {
        self.drop_links(connection, false)
    }

    fn drop_links(&mut self, connection: u32, died: bool) -> bool {
        let mut found = false;
        let mut at = 0;
        while at < self.neighbors.known.len() {
            let neighbor = &mut self.neighbors.known[at];
            let before = neighbor.links.len();
            neighbor.links.retain(|link| link.connection != connection);
            let gone = before - neighbor.links.len();
            if gone == 0 {
                at += 1;
                continue;
            }
            found = true;
            // Its death crosses the bridge by itself.
            if let Some(root) = neighbor.root.filter(|_| !died) {
                let mut w = Writer::default();
                let mut objects = Vec::new();
                w.interface(LINK).handle(&mut objects, connection);
                if let Err(error) = self.app.send(root, UNBIND, Parcel::new(w.bytes, objects)) {
                    eprintln!("neighbors: unbind: {error}");
                }
            }
            // What died leaves the services with its notification.
            for _ in 0..if died { 0 } else { gone } {
                self.services.release(self.app, connection);
            }
            if !self.leave_neighbor(at) {
                at += 1;
            }
        }
        found
    }

    /// Let go of an app that nobody uses. The bridge ends with its root.
    pub(super) fn leave_neighbor(&mut self, at: usize) -> bool {
        let neighbor = &self.neighbors.known[at];
        if !neighbor.links.is_empty()
            || !neighbor.wanted.is_empty()
            || !neighbor.accounts.is_empty()
            || !neighbor.screens.is_empty()
        {
            return false;
        }
        let neighbor = self.neighbors.known.swap_remove(at);
        if let Some(root) = neighbor.root
            && let Err(error) = self.app.forget(root, false)
        {
            eprintln!("neighbors: release {}: {error}", neighbor.package);
        }
        true
    }

    /// Calls of another app, or of the bridge that stands for it. The broker
    /// gives the UID, which no app of this session has.
    pub(in super::super) fn neighbor_call(&mut self, call: &Call<'_>) -> bool {
        if call.node != ACTIVITY_MANAGER_NODE
            || !matches!(
                call.code,
                ARRIVED
                    | BIND
                    | UNBIND
                    | PROVIDE
                    | PROVIDED
                    | UNPROVIDE
                    | VISIT
                    | CHANGED
                    | STAYS
                    | ACCOUNT
                    | ACCOUNT_DONE
                    | SCREEN
                    | SCREEN_OPEN
                    | SCREEN_DONE
                    | FAILED
            )
            || call.uid == self.start.uid
            || !self.active()
        {
            return false;
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let result = (request.interface(LINK).map_err(malformed)).and_then(|()| match call.code {
            ARRIVED => self.arrived(call.uid, &mut request),
            BIND => self.bind_for_other(call.uid, &mut request),
            PROVIDE => self.provide(call.uid, &mut request),
            PROVIDED => self.provided(call.uid, &mut request),
            UNPROVIDE => self.unprovide(&mut request),
            VISIT => self.visited(call.uid, &mut request),
            CHANGED => self.told_of_change(call.uid, &mut request),
            STAYS => self.told_if_it_stays(call.uid, &mut request),
            ACCOUNT => self.account_asked(call.uid, &mut request),
            ACCOUNT_DONE => self.account_done(call.uid, &mut request),
            SCREEN => self.screen_asked(call, &mut request),
            SCREEN_OPEN => self.screen_opened(call.uid, &mut request),
            SCREEN_DONE => self.screen_done(call, &mut request),
            FAILED => {
                let waits = |n: &Neighbor| n.uid == call.uid && n.root.is_none() && n.asked;
                if let Some(at) = self.neighbors.known.iter().position(waits) {
                    self.lost(at);
                }
                Ok(())
            }
            _ => {
                let connection = request.handle().map_err(malformed)?;
                finish(&request)?;
                self.forget_early(connection, false);
                self.unbind_service(Holder::App(connection)).map(drop)
            }
        });
        if let Err(Refusal::Exception(_, reason)) = result {
            eprintln!("neighbors: uid={} code={}: {reason}", call.uid, call.code);
        }
        true
    }

    fn forget_early(&mut self, connection: u32, died: bool) {
        let early = &mut self.neighbors.early;
        let before = early.len();
        early.retain(|(_, handle, _)| *handle != connection);
        for _ in 0..if died { 0 } else { before - early.len() } {
            self.services.release(self.app, connection);
        }
    }

    fn arrived(&mut self, uid: u32, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let root = request.handle().map_err(malformed)?;
        finish(request)?;
        // Nobody waits for it any more. Its root is not kept, so it leaves.
        let Some(at) = (self.neighbors.known.iter()).position(|n| n.uid == uid && n.root.is_none())
        else {
            return Ok(());
        };
        (self.app.watch(root)).map_err(|error| unanswered(format!("arrival: {error}")))?;
        let neighbor = &mut self.neighbors.known[at];
        neighbor.root = Some(root);
        neighbor.asked = false;
        neighbor.due = None;
        self.announce(root);
        for index in 0..self.neighbors.known[at].links.len() {
            self.ask(at, index);
        }
        for index in 0..self.neighbors.known[at].wanted.len() {
            self.ask_provider(at, index);
        }
        for index in 0..self.neighbors.known[at].accounts.len() {
            self.send_account(at, index);
        }
        for index in 0..self.neighbors.known[at].screens.len() {
            self.ask_screen(at, index);
        }
        Ok(())
    }

    /// `bindService` of an app in another session, for a service of this one.
    fn bind_for_other(&mut self, uid: u32, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let intent = Self::intent(request)?;
        let connection = request.handle().map_err(malformed)?;
        let flags = request.i64().map_err(malformed)?;
        finish(request)?;
        let Some((class, info)) = self.service_info(&intent)? else {
            return Err(unanswered("no such service"));
        };
        let admitted = info.component.exported
            && (self.start.others.as_mut())
                .is_some_and(|others| others.admits(uid, info.permission.as_deref()));
        if !admitted {
            return Err(Refusal::Exception(
                EX_SECURITY,
                format!("{class} is not for this app"),
            ));
        }
        self.neighbors.attended = true;
        if self.neighbors.ready {
            return self
                .bind_resolved(intent, Holder::App(connection), flags, (class, info))
                .map(drop);
        }
        if self.neighbors.early.len() >= MAX_LINKS {
            return Err(unanswered("too many service connections"));
        }
        self.services.hold(self.app, connection)?;
        self.neighbors.early.push((intent, connection, flags));
        Ok(())
    }

    /// The process of the app is ready for its first component.
    pub(in super::super) fn admit_neighbors(&mut self) {
        self.neighbors.ready = true;
        if let Some(others) = &mut self.start.others {
            others.ready();
        }
        for (intent, connection, flags) in std::mem::take(&mut self.neighbors.early) {
            let bound = self.bind_own(intent, Holder::App(connection), flags);
            if let Err(Refusal::Exception(_, reason)) = bound {
                eprintln!("neighbors: {reason}");
            }
            self.services.release(self.app, connection);
        }
        for (uid, session, id, ask) in std::mem::take(&mut self.neighbors.early_accounts) {
            self.account_for_other(uid, session, id, ask);
        }
        for (uid, id, session, authority) in std::mem::take(&mut self.neighbors.providers.early) {
            self.provide_now(uid, id, session, &authority);
        }
        self.show_screens();
    }

    /// The bridge to another app ended, or a connection it had of this one.
    pub(in super::super) fn neighbor_died(&mut self, handle: u32) {
        let ended = (self.neighbors.known.iter()).position(|n| n.root == Some(handle));
        if let Some(at) = ended {
            if let Err(error) = self.app.forget(handle, true) {
                eprintln!("neighbors: release a dead app: {error}");
            }
            self.lost(at);
            return;
        }
        self.provider_died(handle);
        self.neighbors.screens.forget(handle);
        self.forget_early(handle, true);
        (self.neighbors.visitors).retain(|(_, visitor)| *visitor != handle);
        let providers = &mut self.neighbors.providers;
        providers.leases.retain(|lease| lease.session != handle);
        providers
            .early
            .retain(|(_, _, session, _)| *session != handle);
        self.forget_waiting(handle, None);
        self.drop_links(handle, true);
    }

    /// Try again what is due. Answers when something is due next.
    pub(in super::super) fn attend_neighbors(&mut self) -> Option<Instant> {
        self.take_leave();
        self.show_screens();
        let now = Instant::now();
        // One that nobody needs any more leaves the list as it is lost.
        for at in (0..self.neighbors.known.len()).rev() {
            let neighbor = &mut self.neighbors.known[at];
            if neighbor.due.is_none_or(|due| due > now) {
                continue;
            }
            neighbor.due = None;
            if neighbor.asked {
                eprintln!("neighbors: {} did not answer", neighbor.package);
                self.lost(at);
            } else {
                self.reach(at);
            }
        }
        let leaving = self.leave_when_unused(now);
        (self.neighbors.known.iter())
            .filter_map(|neighbor| neighbor.due)
            .chain(leaving)
            .min()
    }

    /// A session without a window exists for others and ends without them.
    /// Under host memory pressure (`Warning` or `Critical`), an idle attended
    /// background session terminates immediately instead of lingering.
    fn leave_when_unused(&mut self, now: Instant) -> Option<Instant> {
        self.leave_if_idle(now, || {
            crate::platforms::memory_pressure::PressureLevel::current()
                .unwrap_or(crate::platforms::memory_pressure::PressureLevel::Normal)
        })
    }

    pub(super) fn leave_if_idle(
        &mut self,
        now: Instant,
        pressure: impl FnOnce() -> crate::platforms::memory_pressure::PressureLevel,
    ) -> Option<Instant> {
        if !self.start.background || !(self.state == State::Attached || self.asleep()) {
            return None;
        }
        if self.services.in_use()
            || !self.neighbors.providers.leases.is_empty()
            || self.others_wait()
            || !self.neighbors.screens.is_empty()
        {
            self.neighbors.unused = None;
            return None;
        }
        // Host pressure can shorten linger only after the first request.
        if let Some(pressure) = self.neighbors.attended.then(pressure)
            && pressure != crate::platforms::memory_pressure::PressureLevel::Normal
        {
            eprintln!(
                "neighbors: ending idle background session under memory pressure ({pressure:?})"
            );
            self.state = State::Destroyed;
            return Some(now);
        }
        // The first request comes only after the app is ready.
        let wait = if self.neighbors.attended {
            LINGER
        } else {
            ARRIVAL
        };
        let due = *self.neighbors.unused.get_or_insert(now + wait);
        if due > now {
            return Some(due);
        }
        self.state = State::Destroyed;
        // The wait that follows must end at once to see it.
        Some(now)
    }
}
