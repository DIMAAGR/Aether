//! Serve the admitted display and drain pending events without extending the grant.
use super::*;

pub(crate) fn serve(
    channel: UnixStream,
    display: DisplayView,
    preview: Option<(AdmittedApp, UnixStream, Option<UnixStream>)>,
    hosted: Option<super::super::WindowPublication>,
) -> io::Result<()> {
    let domain = Domain::remote(channel, FixturePrincipal::SurfaceFlinger)?;
    let binder = HostService::register_with_security_context(domain, NAME, Stability::System)?;
    use crate::core::constants::android::binder::{FLAT_BINDER_FLAG_ACCEPTS_FDS, FLAT_BINDER_FLAG_TXN_SECURITY_CTX};
    binder.add_service(
        "SurfaceFlinger",
        LEGACY_ROOT,
        Stability::System,
        (FLAT_BINDER_FLAG_TXN_SECURITY_CTX | FLAT_BINDER_FLAG_ACCEPTS_FDS) as i32,
    )?;
    let next_connection = DISPLAY_TOKEN + 1;
    let managed = if let Some(publication) = hosted {
        if display.configuration().is_none() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        publication
            .registered
            .send(())
            .map_err(|_| io::ErrorKind::BrokenPipe)?;
        Some(WindowSlot::Reserved {
            plans: publication.plan,
            pending: None,
        })
    } else {
        None
    };
    eprintln!("surfaceflinger: registered private session compositor");
    let windows = WindowAuthority::new(preview.is_none());
    #[allow(unused_mut)]
    let mut app_layers = app_layers::AppLayers::default();
    #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
    app_layers.mix_with(display.iosurface.clone());
    binder.run(&mut SurfaceFlinger {
        binder: &binder,
        panel: Default::default(),
        app_layers,
        interactive_schedule: matches!(preview, Some((_, _, Some(_)))),
        preview,
        offered: None,
        draining: None,
        finishing: false,
        wanted: None,
        half_density: false,
        picture: Default::default(),
        last_serial: 0,
        announced: false,
        disconnect: display.disconnection.upgrade(),
        retry_update: false,
        #[cfg(all(target_os = "macos", feature = "keystore"))]
        iosurface: display.iosurface.clone(),
        display,
        events: BTreeMap::new(),
        listeners: BTreeMap::new(),
        tunnel_listeners: BTreeMap::new(),
        global_shadow: None,
        windows,
        pending: BTreeMap::new(),
        input_owner: None,
        input_revoked: false,
        next_connection,
        managed,
        next_listener: 1,
        update_id: 1,
        sf_created: std::time::Instant::now(),
        sf_first_received: None,
        sf_first_sent: None,
    })
}

impl WindowOwner {
    pub(super) fn watch_once(
        &mut self,
        acquire: impl FnOnce() -> io::Result<u32>,
    ) -> io::Result<()> {
        if self.handle.is_none() {
            self.handle = Some(acquire()?);
        }
        Ok(())
    }
}

impl Listener {
    pub(super) fn authorizes_focus(
        &self,
        owner_pid: u32,
        display: Option<DisplayConfiguration>,
        windows: &WindowList,
    ) -> bool {
        self.pid == owner_pid
            && self.offered.is_none()
            && display.is_some()
            && self.current(display, windows)
    }

    // The retained Arc is the generation of this private input scene. A late
    // acknowledgement for A must not acknowledge A → B → A with equal values.
    pub(super) fn current(
        &self,
        display: Option<DisplayConfiguration>,
        windows: &WindowList,
    ) -> bool {
        self.sent.as_ref().is_some_and(|(config, offered, _)| {
            *config == display && std::sync::Arc::ptr_eq(offered, windows)
        })
    }
}

impl Drop for SurfaceFlinger<'_> {
    fn drop(&mut self) {
        // EOF or loss of the display owner can exit the Binder loop before
        // another idle turn. Never call a disconnected peer from Drop.
        self.preview = None;
        self.offered = None;
        self.windows.revoke();
        for (id, queue) in std::mem::take(&mut self.pending) {
            queue.retire(id, false);
        }
    }
}

impl ShadowSettings {
    pub(super) fn read(request: &mut Reader<'_>) -> io::Result<Self> {
        let float = |r: &mut Reader<'_>| r.i32().map(|bits| f32::from_bits(bits as u32));
        let rgba = |r: &mut Reader<'_>| Ok([float(r)?, float(r)?, float(r)?, float(r)?]);
        let settings = Self {
            ambient_rgba: request.parcelable(rgba)?,
            spot_rgba: request.parcelable(rgba)?,
            light_y: float(request)?,
            light_z: float(request)?,
            light_radius: float(request)?,
        };
        if !request.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(settings)
    }
}

impl Service for SurfaceFlinger<'_> {
    fn drawing(
        &mut self,
        call: &Call<'_>,
        producer: u32,
        size: u64,
        reader: &std::fs::File,
        credit: Option<std::sync::Arc<std::fs::File>>,
    ) -> io::Result<()> {
        self.submit(call, Some((producer, size, reader)), credit)
    }

    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        if let Some(WindowSlot::Ready(manager)) = self.managed.as_mut()
            && manager.owns(call.node)
        {
            let Some(display) = self.display.configuration() else {
                if manager.reply_flags(call.node, call.code) == STATUS_CODE {
                    return Parcel::new((-19i32).to_le_bytes().to_vec(), Vec::new());
                }
                let mut reply = Writer::default();
                reply.i32(EX_ILLEGAL_STATE).string("display gone").i32(0);
                return Parcel::new(reply.bytes, Vec::new());
            };
            let transition = matches!(
                call.code,
                super::super::window_manager::PUSH_ACTIVITY
                    | super::super::window_manager::POP_ACTIVITY
            );
            let presented_base = self.offered.filter(|id| {
                if !matches!(self.preview, Some((_, _, Some(_)))) {
                    return false;
                }
                let Some(queue) = self.pending.get(id) else {
                    return false;
                };
                if !transition {
                    return queue.presented_base();
                }
                // can_switch includes presented_base. Only a switch blocked
                // by the panel can need a lookup of a retiring modal.
                if !queue.can_switch() {
                    return false;
                }
                if self.panel.idle_for_switch() {
                    return true;
                }
                if !self.panel.uses_base(*id) {
                    return false;
                }
                let scene = self.windows.scene();
                // WindowSessions still verifies the originating token,
                // live focus and absence of a modal window. A removed
                // modal's composition may outlive the logical window.
                scene
                    .windows
                    .iter()
                    .find(|w| w.layer == *id)
                    .is_some_and(|base| scene.dialog(base).is_none())
            });
            let before = self.offered;
            let answer = manager.answer(
                call,
                &mut Compositor {
                    presented_base,
                    windows: &mut self.windows,
                    display,
                    next_node: &mut self.next_connection,
                },
            );
            // Only an authenticated, committed change can withdraw the
            // previous offer. Retain each queue with its own Android numbers.
            // The base of an Activity that recreates itself leaves the same way:
            // its last frame drains and the next base takes its place.
            let replaced = before.is_some_and(|id| self.windows.scene().owner(id).is_none())
                && manager.replacing_base();
            if replaced || (transition && answer.parcel.bytes == 0i32.to_le_bytes()) {
                self.withdraw_offer();
            } else if !transition
                && let Some(id) = self.draining
                && self
                    .windows
                    .scene()
                    .windows
                    .iter()
                    .any(|w| w.layer == id && !w.hidden)
                && let Some(queue) = self.pending.get_mut(&id)
                && queue.presented_base()
            {
                // A dialog-themed Activity just restored the underlying base.
                queue.restore();
                self.draining = None;
                self.offered = Some(id);
                self.retry_update = true;
            }
            // A refused change may still have hidden the dialogs of the base.
            // Draw it without them, so that the caller can ask again.
            self.retry_update |= transition
                || matches!(
                    call.code,
                    super::super::window_manager::PUSH_SEE_THROUGH
                        | super::super::window_manager::POP_SEE_THROUGH
                );
            return answer.parcel;
        }
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            let status = self.apply_transaction(call).err().unwrap_or(0);
            if status != 0 {
                eprintln!("surfaceflinger: layer transaction rejected with status {status}");
            }
            return Parcel::new(status.to_le_bytes().to_vec(), Vec::new());
        }
        match self.dispatch(call) {
            Ok(reply) => reply,
            Err(exception) => {
                let mut reply = Writer::default();
                if exception == EX_SERVICE_SPECIFIC {
                    reply.i32(exception).string("").i32(0).i32(NAME_NOT_FOUND);
                } else {
                    reply.i32(exception).string("").i32(0);
                }
                Parcel::new(reply.bytes, Vec::new())
            }
        }
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        if let Some(WindowSlot::Ready(manager)) = &self.managed
            && manager.owns(node)
        {
            return manager.reply_flags(node, code);
        }
        if node == LEGACY_ROOT && code == SET_TRANSACTION_STATE {
            STATUS_CODE
        } else {
            0
        }
    }

    fn released(&mut self, node: u64) {
        if let Some(WindowSlot::Ready(manager)) = &mut self.managed
            && manager.owns(node)
        {
            manager.released(node, &mut self.windows);
            return;
        }
        self.events.remove(&node);
        self.windows.disconnect(node);
        if let Some(id) = scene::LayerId::from_binder(node) {
            // An Activity that recreates itself drops its surface before it
            // removes the window. The process is alive and may add another.
            if self.offered == Some(id)
                && matches!(self.managed, Some(WindowSlot::Ready(_)))
                && self.pending.get(&id).is_some_and(Queue::presented_base)
            {
                self.withdraw_offer();
            } else if self.draining != Some(id) && !self.panel.holds_dialog(id) {
                self.retire(id, false);
            }
            self.windows.released_reference(id);
            self.app_layers.touch();
        }
    }

    fn died(&mut self, cookie: u64) {
        if cookie == WINDOW_DEATH {
            self.input_revoked = true;
            if let Some(handle) = self.input_owner.take().and_then(|owner| owner.handle) {
                let _ = self.binder.forget(handle, WINDOW_DEATH, true);
            }
            self.windows.cancel_focus();
            return;
        }
        if cookie >> 32 == PRODUCER_DEATH >> 32 {
            if let Some(id) = scene::LayerId::from_binder((1 << 32) | u64::from(cookie as u32)) {
                self.retire(id, true);
            }
            return;
        }
        if let Ok(handle) = u32::try_from(cookie ^ TUNNEL_DEATH) {
            if self.tunnel_listeners.remove(&handle).is_some() {
                let _ = self.binder.forget(handle, cookie, true);
            }
            return;
        }
        if let Ok(handle) = u32::try_from(cookie ^ LISTENER_DEATH) {
            self.remove(handle, true);
        } else if let Some(WindowSlot::Ready(manager)) = &mut self.managed {
            manager.died(cookie, &mut self.windows);
        }
    }

    fn active(&self) -> bool {
        self.display.alive()
    }

    fn retry_pending(&self) -> bool {
        // After revocation the pipe stays at EOF. Until the endpoint leaves,
        // keep checking its lifetime and servicing the remaining Binder calls.
        self.disconnect.is_none() || self.retry_update
    }

    fn event_source(&mut self) -> io::Result<Option<HostEvent<'_>>> {
        let Some(fd) = self.disconnect.as_ref() else {
            return Ok(None);
        };
        let mut deadline = self
            .offered
            .and_then(|id| self.pending.get(&id)?.input_deadline());
        // While a listener acknowledgement is pending leave the next host
        // event queued. The local input channel remains independently armed.
        let preview = match &self.preview {
            Some((_, socket, Some(_)))
                if (self.offered.is_some() || self.draining.is_some()) && deadline.is_none() =>
            {
                Some(socket.as_fd())
            }
            _ => None,
        };
        let mut input = [None; super::super::MAX_WINDOWS];
        if let Some(WindowSlot::Ready(manager)) = &mut self.managed {
            let now = std::time::Instant::now();
            for (index, connection) in manager.shown_connections().enumerate() {
                let slot = input
                    .get_mut(index)
                    .ok_or(io::ErrorKind::PermissionDenied)?;
                match connection.monitor(now)? {
                    Some((channel, limit)) => {
                        *slot = Some(channel);
                        deadline = deadline.into_iter().chain(limit).min();
                    }
                    None => self.windows.cancel_focus(),
                }
            }
        }
        let quiet = preview.is_none() && input.iter().all(Option::is_none) && deadline.is_none();
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        if let Some(rest) = self.app_layers.rest_at() {
            if quiet {
                return Ok(Some(HostEvent::DisconnectUntil(fd.as_fd(), rest)));
            }
            deadline = deadline.into_iter().chain([rest]).min();
        }
        if quiet {
            return Ok(Some(HostEvent::Disconnect(fd.as_fd())));
        }
        Ok(Some(HostEvent::Display {
            display: fd.as_fd(),
            preview,
            input,
            deadline,
        }))
    }

    fn idle(&mut self) {
        self.retry_update = false;
        let snapshot = self.display.configuration();
        if snapshot.is_none() {
            if let Some(WindowSlot::Ready(manager)) = &mut self.managed {
                manager.revoke(&mut self.windows);
            } else {
                self.managed = None;
            }
            self.preview = None;
            self.disconnect = None;
            while let Some(&id) = self.pending.keys().next() {
                self.retire(id, false);
            }
            self.windows.revoke();
            if let Some(handle) = self.input_owner.take().and_then(|owner| owner.handle) {
                let _ = self.binder.forget(handle, WINDOW_DEATH, false);
            }
        }
        let mut dead = Vec::new();
        for (&handle, entry) in &mut self.listeners {
            if entry.offered.is_some() || entry.current(snapshot, &self.windows.scene().windows) {
                continue;
            }
            let Ok(timestamp) = clock_ns(Clock::Monotonic) else {
                self.retry_update = true;
                return;
            };
            let id = self.update_id;
            let Some(next) = id.checked_add(1) else {
                self.retry_update = true;
                return;
            };
            match self.binder.notify_parcel(
                handle,
                WINDOW_INFOS_CHANGED,
                encode_update(snapshot, &self.windows.scene().windows, id, timestamp),
            ) {
                Ok(()) => {
                    self.update_id = next;
                    entry.offered = Some(id);
                    entry.sent = Some((snapshot, self.windows.scene().windows.clone(), id));
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::NotConnected
                            | io::ErrorKind::BrokenPipe
                            | io::ErrorKind::ConnectionReset
                    ) =>
                {
                    dead.push(handle)
                }
                Err(_) => self.retry_update = true,
            }
        }
        for handle in dead {
            self.remove(handle, false);
        }
        // Publish this turn's scene before consuming the host socket. A
        // resize arriving with WINDOW_INFOS_CHANGED must bind to the new
        // update and await its acknowledgement. Never carry an input from
        // the previous scene over to its replacement.
        #[cfg(all(target_os = "macos", feature = "zephyr-core"))]
        self.app_layers.rest();
        if let Some(display) = snapshot {
            self.present_visible();
            if let Some(WindowSlot::Ready(manager)) = &mut self.managed
                && manager.waits()
            {
                let presented_base = self
                    .offered
                    .filter(|id| self.pending.get(id).is_some_and(Queue::presented_base));
                if manager.reveal_waiting(&mut Compositor {
                    presented_base,
                    windows: &mut self.windows,
                    display,
                    next_node: &mut self.next_connection,
                }) {
                    self.retry_update = true;
                }
            }
            if let Some(WindowSlot::Ready(manager)) = &mut self.managed
                && manager.unannounced()
                && self.panel.idle_for_switch()
            {
                let presented_base = self
                    .offered
                    .filter(|id| self.pending.get(id).is_some_and(Queue::can_switch));
                manager.announce(&Compositor {
                    presented_base,
                    windows: &mut self.windows,
                    display,
                    next_node: &mut self.next_connection,
                });
            }
            if let Some(id) = self.offered
                && let Some(WindowSlot::Ready(manager)) = &mut self.managed
                && let Some(size) = self.pending.get(&id).and_then(Queue::settled_size)
                && self.wanted.is_none_or(|wanted| wanted == size)
            {
                manager.sized(id, size, self.half_density);
            }
            // A local window may be removed before the last Binder reference
            // to its SurfaceControl. Wait for the overlay receipt, including
            // removal, before returning the last queue credits.
            if matches!(self.managed, Some(WindowSlot::Ready(_))) {
                while let Some(&id) = self.pending.keys().find(|&&id| {
                    Some(id) != self.offered
                        && Some(id) != self.draining
                        && !self.panel.holds_dialog(id)
                        && self.windows.scene().owner(id).is_none()
                }) {
                    self.retire(id, false);
                }
            }
            // The dialogs of a covered Activity draw until the app stops it.
            // Nothing latches those frames, so they go back at once.
            if let Some(WindowSlot::Ready(manager)) = &self.managed {
                for (&id, queue) in &mut self.pending {
                    if !manager.covered_dialog(id) {
                        continue;
                    }
                    // Accepted from now on: a refused one would keep its buffer
                    // and block the app.
                    if !queue.withdrawn() {
                        queue.withdraw();
                    }
                    // The one on screen goes back once the panel let it go.
                    if !self.panel.holds_dialog(id) {
                        if let Err(error) = queue.release_hidden(id, |listener, code, parcel| {
                            self.binder.notify_parcel(listener, code, parcel)
                        }) {
                            eprintln!("surfaceflinger: covered dialog not released: {error}");
                        }
                    }
                }
            }
        }
        if let Some(owner) = &mut self.input_owner {
            let peer = owner.pid;
            let binder = self.binder;
            let listeners = &self.listeners;
            let result = self.windows.deliver_focus(
                |windows| {
                    listeners
                        .values()
                        .any(|entry| entry.authorizes_focus(peer, snapshot, windows))
                },
                |request| {
                    owner.watch_once(|| {
                        let window = binder.lookup("window")?;
                        binder.watch(window.handle(), WINDOW_DEATH)?;
                        eprintln!("surfaceflinger: linked window for acknowledged focus");
                        Ok(window.handle())
                    })?;
                    // The transport owns a submitted one-way parcel. Drop our
                    // lookup reference on success and on every failure path.
                    let input = binder.lookup("inputflinger")?;
                    eprintln!("surfaceflinger: acquired inputflinger for acknowledged focus");
                    binder.notify_parcel(input.handle(), SET_FOCUSED_WINDOW, request.parcel())
                },
            );
            match result {
                Ok(true) => eprintln!("surfaceflinger: submitted focus to inputflinger"),
                Ok(false) => {}
                Err(error) => eprintln!("surfaceflinger: focus submission failed {error}"),
            }
        }
    }
}
