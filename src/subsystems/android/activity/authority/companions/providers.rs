use super::*;

// Sibling processes stay alive for the session. No external connection or
// grant is created. A null remote binder tells ActivityThread to wait.
fn sibling_holder(
    info: &ProviderInfo,
    handle: Option<u32>,
    w: &mut Writer,
    objects: &mut Vec<u64>,
) {
    w.i32(1);
    info.write_to(w);
    match handle {
        Some(handle) => w.handle(objects, handle),
        None => w.null_binder(),
    }
    w.null_binder();
    w.i32(1).i32(0); // noReleaseNeeded, !mLocal
}

/// `ContentProviderRecord.canRunHere`: the caller makes its own instance, even
/// before its process publishes any.
fn local_holder(info: &ProviderInfo, w: &mut Writer) {
    w.i32(1);
    info.write_to(w);
    w.null_binder();
    w.null_binder();
    w.i32(0).i32(1); // !noReleaseNeeded, mLocal
}

/// Answers with the requests of other apps, which the caller settles.
pub(super) fn notify_waiting(
    app: &impl App,
    process: &mut Companion,
) -> Vec<(u32, u32, Option<u32>)> {
    let mut others = Vec::new();
    for waiter in process.waiting.drain(..) {
        let handle = process.handles.get(waiter.index).copied().flatten();
        let (thread, authority) = match waiter.waiter {
            Waiter::Thread { thread, authority } => (thread, authority),
            Waiter::Session { session, id } => {
                others.push((session, id, handle));
                continue;
            }
        };
        let (mut w, mut objects) = (Writer::default(), Vec::new());
        w.interface(bind::DESCRIPTOR);
        sibling_holder(
            &process.bind.providers[waiter.index],
            handle,
            &mut w,
            &mut objects,
        );
        w.string(&authority).i32(0).i32(handle.is_some().into());
        if let Err(error) = app.send(
            thread,
            neighbors::providers::NOTIFY_PUBLISHED,
            Parcel::new(w.bytes, objects),
        ) {
            eprintln!("processes: provider notification failed: {error}");
        }
    }
    others
}

impl<A: App> ActivityAuthority<'_, A> {
    /// The caller's UID, PID, application thread, package and user have already
    /// been checked by dispatch and content_provider.
    pub(in super::super) fn sibling_provider(
        &mut self,
        pid: u32,
        authority: &str,
        thread: u32,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<bool, Refusal> {
        let Some(packages) = self.start.packages.as_ref() else {
            return Ok(false);
        };
        let Some(info) = packages
            .declared_provider(&self.start.bind.info, authority)
            .map_err(unavailable)?
        else {
            return Ok(false);
        };
        let matches = |info: &ProviderInfo| neighbors::providers::names(info, authority);
        let bound = if pid == self.start.pid {
            Some(&self.start.bind)
        } else {
            self.companions.of(pid).map(|companion| &companion.bind)
        };
        // The process publishes the instance it makes now, so it has to be the
        // one that its binding describes.
        let own = bound.and_then(|bind| bind.providers.iter().find(|info| matches(info)));
        if let Some(info) = own.or(info.multiprocess.then_some(&info)) {
            local_holder(info, reply);
            return Ok(true);
        }
        let Some(process) = info.component.process_name.clone() else {
            return Ok(false);
        };
        if self.is_main(&process) {
            let Some((index, handle)) = self
                .providers
                .iter()
                .find(|(i, _)| matches(&self.start.bind.providers[*i]))
            else {
                reply.i32(0);
                return Ok(true);
            };
            sibling_holder(
                &self.start.bind.providers[*index],
                Some(*handle),
                reply,
                offsets,
            );
            return Ok(true);
        }
        let peer = self.secondary(&process)?;
        let index = peer
            .bind
            .providers
            .iter()
            .position(matches)
            .ok_or_else(|| unavailable("provider absent from process binding"))?;
        let handle = peer.handles.get(index).copied().flatten();
        if !peer.published {
            if peer.waiting.len() >= MAX_QUEUED {
                return Err(unavailable("too many provider requests"));
            }
            peer.waiting.push(ProviderRequest {
                waiter: Waiter::Thread {
                    thread,
                    authority: authority.into(),
                },
                index,
            });
        } else if handle.is_none() {
            reply.i32(0);
            return Ok(true);
        }
        sibling_holder(&peer.bind.providers[index], handle, reply, offsets);
        Ok(true)
    }

    /// A provider of this app for an app in another session, which was already
    /// let in. The process that declares it starts when it does not run. `None`
    /// says that the answer comes when that process publishes or ends.
    pub(in super::super) fn provider_for_other(
        &mut self,
        process: &str,
        authority: &str,
        session: u32,
        id: u32,
    ) -> Result<Option<u32>, Refusal> {
        let matches = |info: &ProviderInfo| neighbors::providers::names(info, authority);
        let absent = || unavailable("provider absent from process binding");
        if self.is_main(process) {
            let place = (self.start.bind.providers.iter()).position(matches);
            let found = (self.providers.iter()).find(|(at, _)| Some(*at) == place);
            return found.map(|(_, handle)| Some(*handle)).ok_or_else(absent);
        }
        let peer = self.secondary(process)?;
        let index = (peer.bind.providers.iter())
            .position(matches)
            .ok_or_else(absent)?;
        if peer.published {
            let handle = peer.handles.get(index).copied().flatten();
            return handle
                .map(Some)
                .ok_or_else(|| unavailable("the provider died"));
        }
        if peer.waiting.len() >= MAX_QUEUED {
            return Err(unavailable("too many provider requests"));
        }
        peer.waiting.push(ProviderRequest {
            waiter: Waiter::Session { session, id },
            index,
        });
        Ok(None)
    }

    /// Another app no longer waits for one provider, or for any with `None`.
    /// Answers how many it waited for.
    pub(in super::super) fn forget_waiting(&mut self, session: u32, id: Option<u32>) -> usize {
        let mut gone = 0;
        for peer in &mut self.companions.live {
            peer.waiting.retain(|request| {
                let same = matches!(request.waiter, Waiter::Session { session: its, id: one }
                    if its == session && id.is_none_or(|id| id == one));
                gone += usize::from(same);
                !same
            });
        }
        gone
    }

    /// Whether another app waits for a process that is still starting.
    pub(in super::super) fn others_wait(&self) -> bool {
        (self.companions.live.iter())
            .flat_map(|peer| &peer.waiting)
            .any(|request| matches!(request.waiter, Waiter::Session { .. }))
    }
}
