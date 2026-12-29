use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    /// The provider of another app, once the own ones do not have it.
    /// Whether the reply is written.
    pub(in super::super::super) fn other_provider(
        &mut self,
        authority: &str,
        thread: u32,
        stable: bool,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<bool, Refusal> {
        for neighbor in &mut self.neighbors.known {
            let wanted = (neighbor.wanted.iter_mut()).find(|w| names(&w.info, authority));
            let Some(wanted) = wanted else { continue };
            wanted.count(stable, 1);
            if wanted.provider.is_none() {
                wanted.waiting.push(thread);
            }
            reply.i32(1);
            wanted.write(reply, offsets);
            return Ok(true);
        }
        let Some(others) = &mut self.start.others else {
            return Ok(false);
        };
        let found = (others)
            .provider(authority, &holds(&self.start.permissions, self.start.uid))
            .map_err(|error| unanswered(format!("another app: {error}")))?;
        let Some(found) = found else {
            return Ok(false);
        };
        let here = |n: &Neighbor| n.package == found.package && n.root.is_some();
        if let Some(reason) = found.refusal
            // Only the other session knows what was granted, and it has no
            // grants while it is not open.
            && !(found.info.grant_uri_permissions && self.neighbors.known.iter().any(here))
        {
            return Err(Refusal::Exception(
                EX_SECURITY,
                format!("Permission Denial: {reason}"),
            ));
        }
        let wanted = |n: &Neighbor| n.wanted.len();
        if self.neighbors.known.iter().map(wanted).sum::<usize>() >= MAX_WANTED {
            return Err(unanswered("too many providers of other apps"));
        }
        let at = self.neighbor(found.package, found.uid)?;
        self.neighbors.providers.issued += 1;
        let mut wanted = Wanted {
            id: self.neighbors.providers.issued,
            authority: authority.to_owned(),
            info: found.info,
            provider: None,
            waiting: vec![thread],
            stable: 0,
            unstable: 0,
            again: false,
        };
        wanted.count(stable, 1);
        reply.i32(1);
        wanted.write(reply, offsets);
        self.neighbors.known[at].wanted.push(wanted);
        if self.neighbors.known[at].root.is_some() {
            let last = self.neighbors.known[at].wanted.len() - 1;
            self.ask_provider(at, last);
        } else {
            self.reach(at);
        }
        Ok(true)
    }

    pub(in super::super) fn ask_provider(&self, at: usize, index: usize) {
        let neighbor = &self.neighbors.known[at];
        let (Some(root), Some(wanted)) = (neighbor.root, neighbor.wanted.get(index)) else {
            return;
        };
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(wanted.id as i32);
        w.string(&wanted.authority);
        push_binder(&mut w, &mut objects, ACTIVITY_MANAGER_NODE);
        if let Err(error) = self.app.send(root, PROVIDE, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: {}: {error}", neighbor.package);
        }
    }

    /// The answer of the other session to `PROVIDE`.
    pub(in super::super) fn provided(
        &mut self,
        uid: u32,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let provider = request.nullable_handle().map_err(malformed)?;
        finish(request)?;
        let known = &mut self.neighbors.known;
        let Some(at) = known.iter().position(|n| n.uid == uid) else {
            return Ok(());
        };
        let waits = |w: &Wanted| w.id == id && w.provider.is_none();
        let Some(index) = known[at].wanted.iter().position(waits) else {
            return Ok(());
        };
        let Some(provider) = provider else {
            let mut wanted = known[at].wanted.swap_remove(index);
            self.published(&mut wanted);
            self.leave_neighbor(at);
            return Ok(());
        };
        self.services.hold(self.app, provider)?;
        let mut wanted = self.neighbors.known[at].wanted.swap_remove(index);
        wanted.provider = Some(provider);
        self.published(&mut wanted);
        self.neighbors.known[at].wanted.push(wanted);
        Ok(())
    }

    /// `notifyContentProviderPublishStatus`, with no provider for a failure.
    pub(in super::super) fn published(&self, wanted: &mut Wanted) {
        for thread in std::mem::take(&mut wanted.waiting) {
            let (mut w, mut objects) = (Writer::default(), Vec::new());
            w.interface(bind::DESCRIPTOR).i32(1);
            wanted.write(&mut w, &mut objects);
            w.string(&wanted.authority).i32(0);
            w.i32(wanted.provider.is_some().into());
            if let Err(error) =
                (self.app).send(thread, NOTIFY_PUBLISHED, Parcel::new(w.bytes, objects))
            {
                eprintln!("neighbors: provider {}: {error}", wanted.authority);
            }
        }
    }

    /// Give back a provider that nobody here uses.
    pub(super) fn leave_provider(&mut self, at: usize, index: usize) {
        let neighbor = &mut self.neighbors.known[at];
        let wanted = &neighbor.wanted[index];
        // Counts saturate independently. Their sum need not fit in an i32.
        if wanted.stable > 0 || wanted.unstable > 0 || !wanted.waiting.is_empty() {
            return;
        }
        let wanted = neighbor.wanted.swap_remove(index);
        if let Some(root) = neighbor.root {
            let (mut w, mut objects) = (Writer::default(), Vec::new());
            w.interface(LINK).i32(wanted.id as i32);
            push_binder(&mut w, &mut objects, ACTIVITY_MANAGER_NODE);
            if let Err(error) = self
                .app
                .send(root, UNPROVIDE, Parcel::new(w.bytes, objects))
            {
                eprintln!("neighbors: provider: {error}");
            }
        }
        if let Some(provider) = wanted.provider {
            self.services.release(self.app, provider);
        }
        self.leave_neighbor(at);
    }

    /// The other app is gone and its providers with it. The app that uses
    /// one learns by its binder, and asks again when it needs it. One that
    /// was not answered yet waits once more, as r1 starts again a process that
    /// died while its providers were launching.
    pub(in super::super) fn lose_providers(&mut self, at: usize, comes_back: bool) {
        for mut wanted in std::mem::take(&mut self.neighbors.known[at].wanted) {
            if comes_back && wanted.provider.is_none() && !wanted.again {
                wanted.again = true;
                self.neighbors.known[at].wanted.push(wanted);
                continue;
            }
            self.published(&mut wanted);
            if let Some(provider) = wanted.provider {
                self.services.release(self.app, provider);
            }
        }
    }

    /// A provider died, and the end of its app is still on its way. Whoever
    /// watches the binder lets go of it.
    pub(in super::super) fn provider_died(&mut self, handle: u32) {
        for neighbor in &mut self.neighbors.known {
            (neighbor.wanted).retain(|wanted| wanted.provider != Some(handle));
        }
    }

    /// `PROVIDE` of another app, for a provider of this one.
    pub(in super::super) fn provide(
        &mut self,
        uid: u32,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let authority = request.string().map_err(malformed)?;
        let session = request.handle().map_err(malformed)?;
        finish(request)?;
        let providers = &self.neighbors.providers;
        if providers.early.len() + providers.leases.len() >= MAX_LEASES {
            return Err(unanswered("too many uses of providers"));
        }
        self.neighbors.attended = true;
        self.services.hold(self.app, session)?;
        if self.neighbors.ready {
            self.provide_now(uid, id, session, &authority);
        } else {
            (self.neighbors.providers.early).push((uid, id, session, authority));
        }
        Ok(())
    }

    /// Whichever process of this app declares it. As in r1, whether the caller
    /// may use it is decided before any process starts.
    pub(in super::super) fn provide_now(
        &mut self,
        uid: u32,
        id: u32,
        session: u32,
        authority: &str,
    ) {
        let info = (self.start.packages.as_ref()).and_then(|packages| {
            packages
                .declared_provider(&self.start.bind.info, authority)
                .ok()?
        });
        let Some(info) = info.filter(|info| self.lets_in(uid, info)) else {
            eprintln!("neighbors: provider {authority} is not for uid {uid}");
            return self.settle_provider(session, id, None);
        };
        let process = (info.component.process_name.as_deref())
            .unwrap_or(&self.start.bind.package_name)
            .to_owned();
        match self.provider_for_other(&process, authority, session, id) {
            Ok(Some(handle)) => self.settle_provider(session, id, Some(handle)),
            Ok(None) => {}
            Err(Refusal::Exception(_, reason)) => {
                eprintln!("neighbors: provider {authority}: {reason}");
                self.settle_provider(session, id, None);
            }
        }
    }

    /// Answer `PROVIDE`. The session that asked stays held while it uses it.
    pub(in super::super::super) fn settle_provider(
        &mut self,
        session: u32,
        id: u32,
        handle: Option<u32>,
    ) {
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(LINK).i32(id as i32);
        match handle {
            Some(handle) => w.handle(&mut objects, handle),
            None => w.null_binder(),
        }
        if let Err(error) = (self.app).send(session, PROVIDED, Parcel::new(w.bytes, objects)) {
            eprintln!("neighbors: provider: {error}");
        }
        if handle.is_some() {
            (self.neighbors.providers.leases).push(Lease { session, id });
        } else {
            self.services.release(self.app, session);
        }
    }

    pub(in super::super) fn unprovide(&mut self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let id = request.i32().map_err(malformed)? as u32;
        let session = request.handle().map_err(malformed)?;
        finish(request)?;
        let leases = &mut self.neighbors.providers.leases;
        let same = |lease: &Lease| lease.session == session && lease.id == id;
        if let Some(at) = leases.iter().position(same) {
            leases.swap_remove(at);
            self.services.release(self.app, session);
        } else {
            for _ in 0..self.forget_waiting(session, Some(id)) {
                self.services.release(self.app, session);
            }
        }
        Ok(())
    }
}

impl Wanted {
    pub(super) fn count(&mut self, stable: bool, by: i32) {
        let count = if stable {
            &mut self.stable
        } else {
            &mut self.unstable
        };
        *count = count.saturating_add(by).max(0);
    }

    /// `ContentProviderHolder.writeToParcel`.
    pub(super) fn write(&self, w: &mut Writer, objects: &mut Vec<u64>) {
        self.info.write_to(w);
        match self.provider {
            Some(handle) => w.handle(objects, handle),
            None => w.null_binder(),
        }
        push_binder(w, objects, FIRST_LINK_NODE + u64::from(self.id));
        w.i32(0).i32(0);
    }
}
