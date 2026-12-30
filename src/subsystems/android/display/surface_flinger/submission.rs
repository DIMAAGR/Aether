//! Check producer authority and keep submitted buffers attached until completion.
use super::*;
use crate::core::constants::android::identity::{
    SYSTEM_APP_CONTEXT, SYSTEM_SERVER_CONTEXT, SYSTEM_UID,
};
use crate::core::constants::android::probe as probe_ids;

impl SurfaceFlinger<'_> {
    /// The last frame of the base stays on screen until the next one.
    pub(super) fn withdraw_offer(&mut self) {
        if let Some(id) = self.offered.take()
            && let Some(queue) = self.pending.get_mut(&id)
        {
            self.draining = Some(id);
            queue.withdraw();
            self.retry_update = true;
        }
    }

    pub(super) fn retire(&mut self, id: scene::LayerId, died: bool) {
        if died && self.pending.contains_key(&id) {
            self.windows.retire_producer(id);
        }
        if self.draining == Some(id) {
            self.preview = None;
            self.draining = None;
        }
        if self.offered == Some(id) {
            self.preview = None;
            self.offered = None;
        }
        if let Some(listener) = self.app_layers.remove(id) {
            let _ = self
                .binder
                .forget(listener, PRODUCER_DEATH | id.sequence() as u64, died);
        }
        if let Some(frame) = self.pending.remove(&id) {
            let _ = self
                .binder
                .forget(frame.listener, PRODUCER_DEATH | id.sequence() as u64, died);
            frame.retire(id, died);
        }
    }

    // A descriptorless transaction must belong to the offered base or its
    // authenticated attached windows. Unrelated panels supply a fresh fd.
    pub(super) fn cached_layers(&self) -> Vec<scene::LayerId> {
        let scene = self.windows.scene();
        // A returning, visible base may reuse its own cached buffer
        // before its first new offer. It has no input grant from that cache.
        let base = self.offered.or_else(|| {
            let (app, _, Some(_)) = self.preview.as_ref()? else {
                return None;
            };
            if !self.announced || !matches!(self.managed, Some(WindowSlot::Ready(_))) {
                return None;
            }
            self.windows
                .presentation_target(app.package(), |id| self.pending.contains_key(&id))
                .map(|w| w.layer)
        });
        let Some(window) = scene.windows.iter().find(|w| Some(w.layer) == base) else {
            return base.into_iter().collect();
        };
        // A dialog under another one is still on screen and still animates.
        // Refusing its buffer would leave its producer without any.
        let dialogs = match self.offered {
            Some(_) => scene.dialogs(window),
            None => Vec::new(),
        };
        (std::iter::once(window))
            .chain(dialogs.iter().map(|(w, _)| *w))
            .flat_map(|w| {
                let over = scene.overlays(w).map(|(w, _)| w.layer);
                std::iter::once(w.layer).chain(over)
            })
            .collect()
    }

    pub(super) fn submit(
        &mut self,
        call: &Call<'_>,
        source: Option<(u32, u64, &std::fs::File)>,
        credit: Option<std::sync::Arc<std::fs::File>>,
    ) -> io::Result<()> {
        if Self::may_draw(call) && self.names_app_layer(call) {
            return self.app_transaction(call, source, credit);
        }
        self.submit_window(call, source, credit)
    }

    fn may_draw(call: &Call<'_>) -> bool {
        call.node == LEGACY_ROOT
            && call.code == SET_TRANSACTION_STATE
            && call.pid == 0
            && super::super::super::graphics_allocator::authorized_producer(
                call.uid,
                call.security_context,
            )
    }

    /// A drawing already known to name no app layer.
    fn submit_window(
        &mut self,
        call: &Call<'_>,
        source: Option<(u32, u64, &std::fs::File)>,
        credit: Option<std::sync::Arc<std::fs::File>>,
    ) -> io::Result<()> {
        if !Self::may_draw(call) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut r = Reader::with_objects(call.parcel, call.objects);
        r.interface(LEGACY)?;
        let (id, mask) = scene_wire::drawing_target(&mut r)?;
        // One listener more for each transaction merged into this one.
        let merged = 0..scene_wire::drawing::MAX_LISTS;
        let (producer, size, reader) = match source {
            Some((pid, size, file)) if merged.contains(&call.objects.len().wrapping_sub(7)) => {
                (pid, Some(size), Some(file))
            }
            None if merged.contains(&call.objects.len().wrapping_sub(6)) => {
                let queue = self.pending.get(&id);
                let withdrawn = queue.is_some_and(Queue::withdrawn);
                if !withdrawn && !self.cached_layers().contains(&id) {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                let window = self
                    .windows
                    .scene()
                    .windows
                    .iter()
                    .find(|w| {
                        w.layer == id
                            && queue.map_or(!w.hidden, |q| q.draws_while(w.hidden))
                            && w.sink.uid == call.uid
                    })
                    .ok_or(io::ErrorKind::PermissionDenied)?;
                (window.sink.pid, None, None)
            }
            _ => return Err(io::ErrorKind::PermissionDenied.into()),
        };
        let permitted = self.windows.scene().may_submit(id, call.uid, producer);
        eprintln!(
            "surfaceflinger: drawing layer={} changes={mask:#x} producer={producer} bytes={size:?} permitted={permitted}",
            id.sequence()
        );
        if !permitted {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if self.display.configuration().is_none()
            || (self.pending.contains_key(&id) && !matches!(self.preview, Some((_, _, Some(_)))))
        {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let frame = scene_wire::drawing::parse(&mut r, mask, producer, size, |buffer| {
            self.pending.get(&id)?.cached(buffer)
        })
        .inspect_err(|_| {
            eprintln!("surfaceflinger: drawing refused at offset {}", r.position());
        })?;
        self.accept_frame(id, call.uid, frame, reader, credit)
    }

    /// Queues one validated frame of a window its producer may draw.
    pub(super) fn accept_frame(
        &mut self,
        id: scene::LayerId,
        uid: u32,
        frame: scene_wire::drawing::Frame,
        reader: Option<&std::fs::File>,
        credit: Option<std::sync::Arc<std::fs::File>>,
    ) -> io::Result<()> {
        let producer = (frame.buffer >> 32) as u32;
        let (number, buffer) = (frame.number, frame.buffer);
        let generation = frame.generation;
        let (format, stride) = (frame.format, frame.stride);
        eprintln!(
            "surfaceflinger: canvas layer={} frame={number} buffer={buffer} extent={}x{}",
            id.sequence(),
            frame.width,
            frame.height
        );
        let channel = (self.windows.scene().windows.iter())
            .find(|w| w.layer == id)
            .and_then(|w| w.sink.endpoint.channel())
            .filter(|_| self.managed.is_some());
        let dialog = channel.is_some_and(|c| c.dialog.is_some());
        let extent = channel.map(|c| c.extent);
        if self.sf_first_received.is_none() {
            self.sf_first_received = Some(std::time::Instant::now());
        }
        #[cfg(all(target_os = "macos", feature = "keystore"))]
        let hub = self.iosurface.clone();
        #[cfg(all(target_os = "macos", feature = "keystore"))]
        let resolve = |f: &scene_wire::drawing::Frame, file: &std::fs::File| match &hub {
            Some(hub) => hub.resolve(file, [f.width, f.height], f.stride),
            None => Ok(None),
        };
        #[cfg(not(all(target_os = "macos", feature = "keystore")))]
        let resolve = |_: &scene_wire::drawing::Frame, _: &std::fs::File| Ok(None);
        let dropped = if let Some(queue) = self.pending.get_mut(&id) {
            queue.dialog = dialog;
            if let Some(extent) = extent {
                queue.authorize(extent);
            }
            let dropped = queue.enqueue_charged(frame, reader, credit, resolve)?;
            if queue.withdrawn() && self.draining != Some(id) {
                queue.release_hidden(id, |listener, code, parcel| {
                    self.binder.notify_parcel(listener, code, parcel)
                })?;
            }
            dropped
        } else {
            let mut queue = Queue::new(&frame, self.managed.is_some(), uid);
            if let Some(size) = self.windows.scene().blast_destination(id) {
                queue.enable_backpressure(&frame, size)?;
            }
            let dropped = queue.enqueue_charged(frame, reader, credit, resolve)?;
            self.binder
                .watch(queue.listener, PRODUCER_DEATH | id.sequence() as u64)?;
            self.pending.insert(id, queue);
            dropped
        };
        for old in dropped {
            self.binder
                .notify_parcel(old.listener, 2, presentation::release(&old))?;
            eprintln!(
                "surfaceflinger: dropped layer={} frame={} buffer={} superseded={number}",
                id.sequence(),
                old.number,
                old.buffer
            );
        }
        eprintln!(
            "surfaceflinger: accepted layer={} generation={generation} pid={producer} frame={number} format={format} stride={stride} acquire=NO_FENCE",
            id.sequence()
        );
        eprintln!(
            "surfaceflinger: queued layer={} number={number} id={buffer}",
            id.sequence()
        );
        presentation::timing("queued", id, ("frame", number), None);
        Ok(())
    }

    /// Whether the transaction concerns the app's own layers, alone or
    /// together with its window.
    pub(super) fn names_app_layer(&self, call: &Call<'_>) -> bool {
        let mut r = Reader::with_objects(call.parcel, call.objects);
        r.interface(LEGACY).is_ok()
            && matches!(
                scene_wire::app_layers::first_target(&mut r),
                Ok((count, Some(id)))
                    if count > 1 || self.windows.scene().app_layer(id, call.uid).is_some()
            )
    }

    pub(super) fn app_transaction(
        &mut self,
        call: &Call<'_>,
        source: Option<(u32, u64, &std::fs::File)>,
        mut credit: Option<std::sync::Arc<std::fs::File>>,
    ) -> io::Result<()> {
        use scene_wire::app_layers::{Target, app_transaction};
        let display = self
            .display
            .configuration()
            .ok_or(io::ErrorKind::NotConnected)?;
        if call.node != LEGACY_ROOT || call.code != SET_TRANSACTION_STATE {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        // A synchronous caller is named by Binder and a buffer by the broker.
        // A one-way call has only the layer handles and the UID.
        let named = source
            .map(|(pid, ..)| pid)
            .or((call.pid != 0).then_some(call.pid));
        let scene = self.windows.scene();
        // The parser asks once for each layer, before it reads any change.
        let kinds = std::cell::RefCell::new(BTreeMap::new());
        let target = |id| {
            let target = match scene.app_layer(id, call.uid) {
                Some((pid, kind)) => {
                    kinds.borrow_mut().insert(id, kind);
                    Target::App(pid)
                }
                None => Target::Window(scene.window_producer(id, call.uid)?),
            };
            let (Target::App(pid) | Target::Window(pid)) = target;
            named.is_none_or(|named| named == pid).then_some(target)
        };
        let mut r = Reader::with_objects(call.parcel, call.objects);
        r.interface(LEGACY)?;
        let transaction = app_transaction(
            &mut r,
            source.map(|(_, size, _)| size),
            target,
            |id, buffer| match self.pending.get(&id) {
                Some(queue) => queue.cached(buffer),
                None => self.app_layers.cached(id, buffer),
            },
        )
        .inspect_err(|_| {
            eprintln!(
                "surfaceflinger: app layers refused at offset {} of {}",
                r.position(),
                call.parcel.len()
            );
        })?;
        // One caller, one process: the first layer names it for all of them.
        let mut owner = None;
        let mut updates = Vec::new();
        let kinds = kinds.into_inner();
        for state in &transaction.states {
            if *owner.get_or_insert(state.pid) != state.pid {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            let Some(frame) = &state.frame else { continue };
            if let Some(&kind) = kinds.get(&state.id) {
                self.app_layers.check(state.id, kind, frame)?;
            } else if let Some(queue) = self.pending.get(&state.id) {
                queue.check(frame)?;
            }
        }
        let owner = owner.ok_or(io::ErrorKind::InvalidData)?;
        let mut unlatched: Vec<(u32, i64, bool, Vec<scene::LayerId>)> = Vec::new();
        let mut frames = Vec::new();
        for state in transaction.states {
            if let Some((listener, ids)) = state.callbacks {
                for (callback, kind) in ids {
                    match unlatched
                        .iter_mut()
                        .find(|(l, c, ..)| (*l, *c) == (listener, callback))
                    {
                        Some((.., surfaces)) => surfaces.push(state.id),
                        None => unlatched.push((listener, callback, kind == 1, vec![state.id])),
                    }
                }
            }
            if !state.window {
                updates.push((state.id, state.update));
            }
            frames.push((state.id, state.content, state.frame, state.inline));
        }
        let moved = self
            .windows
            .apply(self.binder, owner, display, updates, None, false)
            .map_err(|status| match status {
                -1 | -2 => io::Error::from(io::ErrorKind::PermissionDenied),
                -38 => io::ErrorKind::Unsupported.into(),
                _ => io::ErrorKind::InvalidData.into(),
            })?;
        if moved {
            self.app_layers.touch();
        }
        for (id, content, frame, inline) in frames {
            // A callback that a frame carries completes with that frame.
            if let Some(frame) = &frame {
                unlatched.retain(|(listener, callback, ..)| {
                    *listener != frame.listener
                        || !frame.callbacks.iter().any(|(c, _)| c == callback)
                });
            }
            let reader = source.filter(|_| inline).map(|(.., file)| file);
            let credit = if inline { credit.take() } else { None };
            let Some(&kind) = kinds.get(&id) else {
                if let Some(frame) = frame {
                    self.accept_frame(id, call.uid, frame, reader, credit)?;
                }
                continue;
            };
            self.app_layers.change(id, kind, content);
            if let Some(frame) = frame {
                presentation::timing("queued", id, ("frame", frame.number), None);
                #[cfg(all(target_os = "macos", feature = "keystore"))]
                let hub = self.iosurface.clone();
                let resolve = |f: &scene_wire::drawing::Frame, file: &std::fs::File| {
                    #[cfg(all(target_os = "macos", feature = "keystore"))]
                    if let Some(hub) = &hub {
                        return hub.resolve(file, [f.width, f.height], f.stride);
                    }
                    let _ = (f, file);
                    Ok(None)
                };
                let first = (self.app_layers).enqueue(id, kind, frame, reader, credit, resolve)?;
                if let Some(listener) = first {
                    self.binder
                        .watch(listener, PRODUCER_DEATH | id.sequence() as u64)?;
                }
            }
        }
        for (listener, buffer) in transaction.uncached {
            let window = self
                .pending
                .values_mut()
                .any(|q| q.evict(call.uid, listener, buffer));
            if !window {
                self.app_layers.evict(listener, buffer);
            }
        }
        let loose = transaction.loose.into_iter().flat_map(|(listener, ids)| {
            ids.into_iter()
                .map(move |(callback, kind)| (listener, callback, kind == 1, Vec::new()))
        });
        for (listener, callback, commit, surfaces) in unlatched.into_iter().chain(loose) {
            let group = scene_wire::Completion {
                listener,
                callback,
                surfaces,
            };
            self.binder
                .notify_parcel(listener, 1, unlatched_stats(&group, commit))?;
        }
        Ok(())
    }

    pub(super) fn apply_transaction(&mut self, call: &Call<'_>) -> Result<(), i32> {
        if call.uid >= FIRST_APPLICATION_UID
            && super::super::super::graphics_allocator::authorized_producer(
                call.uid,
                call.security_context,
            )
            && self.names_app_layer(call)
        {
            return self.app_transaction(call, None, None).map_err(|error| {
                eprintln!("surfaceflinger: app layer transaction refused {error:?}");
                match error.kind() {
                    io::ErrorKind::PermissionDenied => -1,
                    io::ErrorKind::Unsupported => -38,
                    io::ErrorKind::WouldBlock => -11,
                    _ => -22,
                }
            });
        }
        if call.node == LEGACY_ROOT
            && call.code == SET_TRANSACTION_STATE
            && call.pid != 0
            && (1..=2).contains(&call.objects.len())
            && super::super::super::graphics_allocator::authorized_producer(
                call.uid,
                call.security_context,
            )
            && let Some(manager) = match &self.managed {
                Some(WindowSlot::Ready(manager)) => manager
                    .has_session(call.uid, call.pid)
                    .then_some(Some(manager)),
                Some(_) => None,
                // The windows belong to the system server. The owner of the
                // layer, which it recorded, is checked below.
                None => matches!(self.preview, Some((_, _, Some(_)))).then_some(None),
            }
            && self.display.configuration().is_some()
        {
            let mut r = Reader::with_objects(call.parcel, call.objects);
            r.interface(LEGACY).map_err(|_| -1)?;
            use scene_wire::drawing::Synchronous;
            let request = scene_wire::drawing::synchronous(&mut r).map_err(|_| {
                eprintln!(
                    "surfaceflinger: refused synchronous producer at {} bytes={}",
                    r.position(),
                    call.parcel.len()
                );
                -1
            })?;
            return match request {
                Synchronous::Empty if call.objects.len() == 1 => Ok(()),
                Synchronous::Callback {
                    listener,
                    callback,
                    commit,
                } if call.objects.len() == 2 => {
                    // r1 TransactionCallbackInvoker::addEmptyTransaction.
                    // No layer was latched, so this supplies no present fence.
                    let group = scene_wire::Completion {
                        listener,
                        callback,
                        surfaces: Vec::new(),
                    };
                    let stats = unlatched_stats(&group, commit);
                    self.binder
                        .notify_parcel(listener, 1, stats)
                        .map_err(|error| {
                            eprintln!("surfaceflinger: empty completion failed {error}");
                            -1
                        })?;
                    eprintln!("surfaceflinger: completed bufferless transaction layers=0");
                    Ok(())
                }
                Synchronous::Opacity(id, opaque)
                    if call.objects.len() == 2
                        && self.windows.scene().may_submit(id, call.uid, call.pid)
                        // A base may give up its opacity, over black or
                        // over its own layers. An overlay never gains it.
                        && manager.is_none_or(|manager| {
                            manager
                                .opacity(id, call.uid, call.pid)
                                .is_some_and(|base| base || !opaque)
                        }) =>
                {
                    self.app_layers.window_opacity(id, opaque);
                    eprintln!(
                        "surfaceflinger: verified layer={} opaque={opaque}",
                        id.sequence()
                    );
                    Ok(())
                }
                Synchronous::Hint(id)
                    if call.objects.len() == 2
                        && self.windows.scene().may_submit(id, call.uid, call.pid) =>
                {
                    Ok(())
                }
                _ => Err(-1),
            };
        }
        if call.objects.len() == 2
            && call.node == LEGACY_ROOT
            && call.code == SET_TRANSACTION_STATE
            && call.pid == 0
            && call.uid == probe_ids::APP_UID
            && super::super::super::graphics_allocator::authorized_producer(
                call.uid,
                call.security_context,
            )
            && self.display.configuration().is_some()
        {
            let mut r = Reader::with_objects(call.parcel, call.objects);
            r.interface(LEGACY).map_err(|_| -1)?;
            use scene_wire::drawing::Control;
            let (listener, buffer) = match scene_wire::drawing::control(&mut r).map_err(|err| {
                eprintln!(
                    "surfaceflinger: rejected producer control at {} {err:?}",
                    r.position()
                );
                -1
            })? {
                Control::Evict(listener, buffer) => (listener, buffer),
                Control::Configure(id, size) => {
                    if !matches!(self.preview, Some((_, _, Some(_))))
                        || self.pending.contains_key(&id)
                        || !self.windows.configure_blast(id, call.uid, size)
                    {
                        return Err(-1);
                    }
                    eprintln!(
                        "surfaceflinger: BLAST layer={} destination={size:?} backpressure=true",
                        id.sequence()
                    );
                    return Ok(());
                }
            };
            let producer = (buffer >> 32) as u32;
            // An outgoing surface can release a cached allocation after
            // another one has been offered or the preview has closed.
            // This grants no right to configure, draw or reopen a queue.
            let mut owners = self.pending.iter().filter_map(|(&id, q)| {
                (q.owns_cache(call.uid, listener, buffer)
                    && (self.windows.scene().may_submit(id, call.uid, producer)
                        || self.panel.holds_dialog(id)))
                .then_some(id)
            });
            let Some(id) = owners.next() else {
                drop(owners);
                return if self.app_layers.evict(listener, buffer) {
                    Ok(())
                } else {
                    Err(-1)
                };
            };
            if owners.next().is_some()
                || !self
                    .pending
                    .get_mut(&id)
                    .is_some_and(|q| q.evict(call.uid, listener, buffer))
            {
                return Err(-1);
            }
            eprintln!(
                "surfaceflinger: evicted layer={} buffer={buffer}",
                id.sequence()
            );
            return Ok(());
        }
        if (6..6 + scene_wire::drawing::MAX_LISTS).contains(&call.objects.len())
            && call.uid == probe_ids::APP_UID
            && matches!(self.preview, Some((_, _, Some(_))))
        {
            // The app layers were looked for at the entry.
            return self.submit_window(call, None, None).map_err(|err| {
                eprintln!("surfaceflinger: cached drawing rejected {err:?}");
                -1
            });
        }
        if call.uid != SYSTEM_UID || call.security_context != SYSTEM_SERVER_CONTEXT {
            if call.security_context == SYSTEM_APP_CONTEXT {
                eprintln!(
                    "surfaceflinger: denied app transaction pid={} bytes={} objects={}",
                    call.pid,
                    call.parcel.len(),
                    call.objects.len()
                );
            }
            eprintln!(
                "surfaceflinger: transaction denial stage=caller uid={} pid={} bytes={} objects={}",
                call.uid,
                call.pid,
                call.parcel.len(),
                call.objects.len()
            );
            return Err(-1);
        }
        let display = self.display.configuration().ok_or(-19)?;
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(LEGACY).map_err(|_| {
            eprintln!("surfaceflinger: transaction denial stage=interface");
            -1
        })?;
        let scene_wire::Transaction {
            layers,
            focus,
            completion,
        } = scene_wire::transaction(
            &mut request,
            display,
            self.interactive_schedule,
            self.windows.headless(),
        )
        .inspect_err(|err| {
            eprintln!(
                "surfaceflinger: invalid server transaction {err:?} offset={} size={} objects={:?}",
                request.position(),
                call.parcel.len(),
                call.objects
            )
        })
        .map_err(|error| match error.kind() {
            io::ErrorKind::PermissionDenied => {
                eprintln!("surfaceflinger: transaction denial stage=decode");
                -1
            }
            io::ErrorKind::Unsupported => -38,
            _ => -22,
        })?;
        if let Some(group) = &completion
            && group
                .surfaces
                .iter()
                .any(|id| self.pending.contains_key(id))
        {
            return Err(-38);
        }
        if focus.is_some()
            && self
                .input_owner
                .as_ref()
                .is_none_or(|owner| call.pid != 0 && owner.pid != call.pid)
        {
            return Err(-1);
        }
        self.windows.apply(
            self.binder,
            call.pid,
            display,
            layers,
            focus,
            !self.listeners.is_empty(),
        )?;
        // The receive slot owns the listener until answer returns. The scene
        // is already committed. Losing a listener cannot undo its changes.
        if let Some(group) = completion {
            if let Err(error) =
                self.binder
                    .notify_parcel(group.listener, 1, unlatched_stats(&group, false))
            {
                eprintln!("surfaceflinger: completion delivery failed {error}");
            } else {
                eprintln!(
                    "surfaceflinger: completed bufferless transaction layers={}",
                    group.surfaces.len()
                );
            }
        }
        Ok(())
    }
}
