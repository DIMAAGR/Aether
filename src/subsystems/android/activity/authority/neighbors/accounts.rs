use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    /// Ask the authenticator of another app, in the session of that app. The
    /// response is already held.
    pub(in super::super) fn ask_other_authenticator(
        &mut self,
        package: &str,
        ask: Ask,
        asker: Asker,
    ) {
        // Android binds an authenticator that the app itself cannot see.
        let uid = (self.start.others.as_mut())
            .and_then(|others| others.uid_of_any(package).transpose())
            .unwrap_or_else(|| Err(io::ErrorKind::NotFound.into()));
        let place = uid
            .map_err(|error| unanswered(error.to_string()))
            .and_then(|uid| self.neighbor(package.to_owned(), uid));
        let at = match place {
            Ok(at) => at,
            Err(Refusal::Exception(_, reason)) => {
                eprintln!("neighbors: {package}: {reason}");
                self.tell_asker(asker, &Outcome::Error(1, "bind failure".into()));
                return;
            }
        };
        self.neighbors.issued_accounts = self.neighbors.issued_accounts.wrapping_add(1);
        let id = self.neighbors.issued_accounts;
        self.neighbors.known[at].accounts.push(Asked {
            id,
            ask,
            asker,
            on_screen: false,
        });
        if self.neighbors.known[at].root.is_some() {
            let last = self.neighbors.known[at].accounts.len() - 1;
            self.send_account(at, last);
        } else {
            self.reach(at);
        }
    }

    pub(super) fn send_account(&self, at: usize, index: usize) {
        let neighbor = &self.neighbors.known[at];
        let (Some(root), Some(asked)) = (neighbor.root, neighbor.accounts.get(index)) else {
            return;
        };
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(asked.id as i32);
        push_binder(&mut w, &mut objects, ACTIVITY_MANAGER_NODE);
        asked.ask.write(&mut w);
        if let Err(error) = self.app.send(root, ACCOUNT, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: {}: {error}", neighbor.package);
        }
    }

    pub(super) fn account_asked(
        &mut self,
        uid: u32,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let session = request.handle().map_err(malformed)?;
        let ask = Ask::receive(request).map_err(malformed)?;
        if self.ends() {
            // Its screen would lose the window, and its answer the way back.
            return Ok(());
        }
        self.neighbors.attended = true;
        if !self.neighbors.ready && self.neighbors.early_accounts.len() >= MAX_LINKS {
            return Err(unanswered("too many account requests"));
        }
        self.services.hold(self.app, session)?;
        if self.neighbors.ready {
            self.account_for_other(uid, session, id, ask);
        } else {
            self.neighbors.early_accounts.push((uid, session, id, ask));
        }
        Ok(())
    }

    pub(in super::super) fn answer_other_account(&self, session: u32, id: u32, outcome: &Outcome) {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(id as i32);
        outcome.write(&mut w, &mut objects);
        if let Err(error) = (self.app).send(session, ACCOUNT_DONE, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: account: {error}");
        }
    }

    pub(super) fn account_done(
        &mut self,
        uid: u32,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let mut outcome = Outcome::receive(request).map_err(malformed)?;
        if let Outcome::Result(result) = &mut outcome {
            self.keep_bundle(result)?;
        }
        let known = &mut self.neighbors.known;
        let found = known.iter().enumerate().find_map(|(at, neighbor)| {
            let index = neighbor.accounts.iter().position(|asked| asked.id == id);
            index
                .filter(|_| neighbor.uid == uid)
                .map(|index| (at, index))
        });
        let Some((at, index)) = found else {
            return Ok(());
        };
        if outcome.continues(&known[at].accounts[index].ask) {
            known[at].accounts[index].on_screen = true;
            let asker = known[at].accounts[index].asker;
            self.tell(asker, &outcome);
            return Ok(());
        }
        let asked = known[at].accounts.swap_remove(index);
        if let Some(facades) = &mut self.facades {
            facades.refresh_accounts();
        }
        // Leave first: what it says may ask this same app for a screen.
        self.leave_neighbor(at);
        self.tell_asker(asked.asker, &outcome);
        Ok(())
    }

    /// The user made the account, or gave up. The authenticator may never say
    /// so itself.
    pub(in super::super) fn forget_adding(&mut self, id: u64) {
        for at in (0..self.neighbors.known.len()).rev() {
            let accounts = &mut self.neighbors.known[at].accounts;
            let before = accounts.len();
            accounts.retain(|asked| asked.asker != Asker::Adding { id });
            if accounts.len() != before {
                self.leave_neighbor(at);
            }
        }
    }

    /// The process that asked is gone. Its response is not held any more.
    pub(in super::super) fn forget_asked(&mut self, handle: u32) {
        for at in (0..self.neighbors.known.len()).rev() {
            let accounts = &mut self.neighbors.known[at].accounts;
            let before = accounts.len();
            accounts.retain(|asked| asked.asker.handle() != Some(handle));
            if accounts.len() != before {
                self.leave_neighbor(at);
            }
        }
        (self.neighbors.early_accounts).retain(|(_, session, ..)| *session != handle);
    }
}
