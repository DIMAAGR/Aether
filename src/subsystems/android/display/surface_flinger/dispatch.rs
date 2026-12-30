//! Route Binder objects and events to the corresponding session resource.
use super::*;
use crate::core::constants::android::identity::{
    SYSTEM_APP_CONTEXT, SYSTEM_SERVER_CONTEXT, SYSTEM_UID,
};
use crate::core::constants::android::probe as probe_ids;

impl SurfaceFlinger<'_> {
    pub(super) fn event_call(&mut self, call: &Call<'_>) -> Result<Parcel, i32> {
        // Each process receives timing events on a separate capability from
        // its SurfaceSession connection.
        let root = call.node == ROOT;
        // Binder masks the sender PID on oneway calls. Only the owner of
        // the strong capability in the admitted endpoint may
        // request a pulse. Creation and descriptor transfer stay synchronous.
        let pulse = !root && call.code == REQUEST_VSYNC;
        if self.display.configuration().is_none()
            || (call.pid == 0) != pulse
            || (!root
                && !self
                    .events
                    .get(&call.node)
                    .is_some_and(|(uid, pid, _)| *uid == call.uid && (pulse || *pid == call.pid)))
        {
            return Err(EX_SECURITY);
        }
        let descriptor = if root { COMPOSER } else { EVENTS };
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        if call.code == INTERFACE {
            reply.string(descriptor);
        } else if call.code != PING {
            let mut request = Reader::with_objects(call.parcel, call.objects);
            request.interface(descriptor).map_err(|_| EX_SECURITY)?;
            reply.i32(0);
            if root {
                if call.code != CREATE_EVENTS {
                    return Err(EX_SECURITY);
                }
                if request.i32().ok() != Some(0)
                    || request.i32().ok() != Some(0)
                    || request.nullable_local_binder().ok() != Some(None)
                    || !request.is_empty()
                    || !call.objects.is_empty()
                {
                    return Err(EX_BAD_PARCELABLE);
                }
                let events = super::super::vsync::Events::new(&self.display)
                    .map_err(|_| EX_ILLEGAL_STATE)?;
                let node = self.next_connection;
                self.next_connection = node.checked_add(1).ok_or(EX_ILLEGAL_STATE)?;
                self.events.insert(node, (call.uid, call.pid, events));
                eprintln!(
                    "surfaceflinger: display event connection uid={} pid={}",
                    call.uid, call.pid
                );
                push_binder(&mut reply, &mut offsets, node);
            } else {
                if !request.is_empty() || !call.objects.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                let (_, _, events) = self.events.get_mut(&call.node).ok_or(EX_SECURITY)?;
                match call.code {
                    STEAL_CHANNEL => {
                        return events.steal().map(Parcel::bit_tube).ok_or(EX_ILLEGAL_STATE);
                    }
                    LATEST_VSYNC => super::super::vsync::latest(&self.display, &mut reply)
                        .map_err(|_| EX_ILLEGAL_STATE)?,
                    REQUEST_VSYNC => events.request().map_err(|_| EX_ILLEGAL_STATE)?,
                    _ => return Err(EX_UNSUPPORTED_OPERATION),
                }
            }
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }

    pub(super) fn dispatch(&mut self, call: &Call<'_>) -> Result<Parcel, i32> {
        if call.node == ROOT
            && call.code == super::super::window_manager::OFFER_WINDOW
            && let Some(slot) = &mut self.managed
        {
            let screen = self.display.configuration().ok_or(EX_ILLEGAL_STATE)?;
            // The owner sends the projection before offering its activity
            // token. Never block other compositor clients on a missing PID.
            let WindowSlot::Reserved { plans, pending } = slot else {
                return Err(EX_SECURITY);
            };
            if pending.is_none() {
                *pending = Some(plans.try_recv().map_err(|_| EX_ILLEGAL_STATE)?);
            }
            let root = self.next_connection;
            let next = root.checked_add(1).ok_or(EX_ILLEGAL_STATE)?;
            let (manager, reply) = WindowManager::offer(self.binder, root, call, pending, screen)
                .map_err(|_| EX_SECURITY)?;
            *slot = WindowSlot::Ready(Box::new(manager));
            self.next_connection = next;
            return Ok(reply);
        }
        let home = call.uid == SYSTEM_UID && call.security_context == SYSTEM_APP_CONTEXT;
        let server = call.uid == SYSTEM_UID && call.security_context == SYSTEM_SERVER_CONTEXT;
        let probe = call.uid == probe_ids::HOME_UID
            && call.security_context == probe_ids::HOME_CONTEXT
            || call.uid == probe_ids::APP_UID && call.security_context == probe_ids::APP_CONTEXT;
        if !server && !home && !probe {
            return Err(EX_SECURITY);
        }
        // ADisplay_acquirePhysicalDisplays reads the mode and composition
        // preference before HWUI creates its Skia context. No display token.
        if probe
            && !display_query(call.node, call.code, call.pid)
            && !surface_client_call(call, &self.windows)
        {
            let result = self.event_call(call);
            if let Err(error) = &result {
                eprintln!(
                    "surfaceflinger: probe node={} code={} rejected {error}",
                    call.node, call.code
                );
            }
            return result;
        }
        // SurfaceSession acquires its own client on first reference.
        // Possessing this node does not authorize any layer operation.
        if home && !surface_client_call(call, &self.windows) {
            let result = self.event_call(call);
            if let Err(error) = &result {
                eprintln!(
                    "surfaceflinger: system_app node={} code={} bytes={} rejected {error}",
                    call.node,
                    call.code,
                    call.parcel.len()
                );
            }
            return result;
        }
        let descriptor = match call.node {
            ROOT => COMPOSER,
            LEGACY_ROOT => LEGACY,
            UPDATE_PUBLISHER => PUBLISHER,
            node if self.display.configuration().is_some()
                && self.windows.owns(node, call.pid, call.uid) =>
            {
                CONNECTION
            }
            node if self.display.configuration().is_some()
                && scene::LayerId::from_binder(node)
                    .is_some_and(|id| self.windows.scene().name(call.pid, id).is_ok()) =>
            {
                "android.Layer.LayerHandle"
            }
            _ => return Err(EX_SECURITY),
        };
        let mut reply = Writer::default();
        if call.code == PING || call.code == INTERFACE {
            if call.code == INTERFACE {
                reply.string(descriptor);
            }
            return Ok(Parcel::new(reply.bytes, Vec::new()));
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(descriptor).map_err(|_| EX_SECURITY)?;
        reply.i32(0);
        let mut offsets = Vec::new();
        match (call.node, call.code) {
            (ROOT, BOOT_FINISHED) => {
                if !server || call.pid == 0 || !self.listeners.values().any(|l| l.pid == call.pid) {
                    return Err(EX_SECURITY);
                }
                if !request.is_empty() || !call.objects.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                if self.display.configuration().is_none() {
                    return Err(EX_ILLEGAL_STATE);
                }
                if self
                    .input_owner
                    .as_ref()
                    .is_none_or(|owner| owner.pid != call.pid)
                {
                    return Err(EX_SECURITY);
                }
                // A real Android notification, independent of scene admission.
                eprintln!("surfaceflinger: bootFinished observed");
            }
            (ROOT, ADD_TUNNEL_LISTENER | REMOVE_TUNNEL_LISTENER) => {
                let handle = request.handle().map_err(|_| EX_BAD_PARCELABLE)?;
                if !request.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                self.update_tunnel_listener(call, handle)?;
            }
            (ROOT, NOTIFY_POWER_BOOST) => {
                let config = self.display.configuration().ok_or(EX_ILLEGAL_STATE)?;
                let boost = read_boost(&mut request, call.objects)?;
                // r1 Scheduler::onTouchHint resets timers only when a touch
                // timer exists. This display has one fixed cadence, no idle
                // selector or kernel timer. A hint must never synthesize vsync.
                if boost == 0 {
                    eprintln!(
                        "surfaceflinger: interaction hint on fixed {} Hz display",
                        config.refresh.hz()
                    );
                }
            }
            (ROOT, SET_GLOBAL_SHADOW_SETTINGS) => {
                if self.display.configuration().is_none() {
                    return Err(EX_ILLEGAL_STATE);
                }
                if !call.objects.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                let settings = ShadowSettings::read(&mut request).map_err(|_| EX_BAD_PARCELABLE)?;
                if self.global_shadow.as_ref() != Some(&settings) {
                    self.global_shadow = Some(settings);
                    eprintln!("surfaceflinger: stored session global shadow settings");
                }
            }
            (ROOT, GET_MAX_ACQUIRED_BUFFER_COUNT) => {
                if !request.is_empty() || !call.objects.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                let config = self.display.configuration().ok_or(EX_ILLEGAL_STATE)?;
                reply.i32(super::super::vsync::max_acquired_buffers(config.refresh));
            }
            (
                ROOT,
                GET_STATIC_DISPLAY_INFO
                | GET_DYNAMIC_DISPLAY_INFO_FROM_ID
                | GET_COMPOSITION_PREFERENCE,
            ) => {
                let config = self.display.configuration().ok_or(EX_ILLEGAL_STATE)?;
                if call.code != GET_COMPOSITION_PREFERENCE
                    && request.i64().map_err(|_| EX_BAD_PARCELABLE)? != 0
                {
                    return Err(EX_ILLEGAL_ARGUMENT);
                }
                if !request.is_empty() || !call.objects.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                write_display_query(&mut reply, call.code, config);
            }
            (ROOT, GET_PHYSICAL_DISPLAY_IDS) => {
                if !request.is_empty() || !call.objects.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                if self.display.configuration().is_some() {
                    reply.i32(1).i64(0);
                } else {
                    reply.i32(0);
                }
            }
            (ROOT, GET_PHYSICAL_DISPLAY_TOKEN) => {
                let port = request.i64().map_err(|_| EX_BAD_PARCELABLE)?;
                if !request.is_empty() || !call.objects.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                if port == 0 && self.display.configuration().is_some() {
                    push_binder(&mut reply, &mut offsets, DISPLAY_TOKEN);
                } else {
                    // Nullable IBinder, no object offset for a null reference.
                    reply
                        .i32(crate::core::constants::android::binder::TYPE_BINDER as i32)
                        .i32(0)
                        .i64(0)
                        .i64(0)
                        .i32(0);
                }
            }
            (ROOT, CREATE_CONNECTION) => {
                if !request.is_empty() || !call.objects.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                let connection = self.next_connection;
                let next = connection.checked_add(1).ok_or(EX_ILLEGAL_STATE)?;
                if self.display.configuration().is_none()
                    || !self.windows.connect(connection, call.pid, call.uid)
                {
                    return Err(EX_ILLEGAL_STATE);
                }
                self.next_connection = next;
                push_binder(&mut reply, &mut offsets, connection);
            }
            (node, CREATE_SURFACE) if self.windows.owns(node, call.pid, call.uid) => {
                if self.display.configuration().is_none() {
                    return Err(EX_ILLEGAL_STATE);
                }
                let create = read_creation(&mut request).map_err(|_| EX_BAD_PARCELABLE)?;
                let parent = create.parent.map(scene::LayerId::sequence);
                let requested = create.flags;
                let id = self.windows.create(node, call.pid, call.uid, create).map_err(|err|{
                    eprintln!("surfaceflinger: rejected creation flags={requested:#x} parent={parent:?} reason={err:?}");
                    scene_exception(err)
                })?;
                let name = self
                    .windows
                    .scene()
                    .name(call.pid, id)
                    .map_err(scene_exception)?;
                let (flags, metadata) = self
                    .windows
                    .scene()
                    .layer_metadata(call.pid, id)
                    .map_err(scene_exception)?;
                eprintln!(
                    "surfaceflinger: created layer {name:?} parent={parent:?} flags={flags:#x} metadata={metadata}"
                );
                reply.parcelable(|parcel| {
                    push_binder(parcel, &mut offsets, id.binder());
                    // Identity rotation for the immutable logical display.
                    parcel.i32(id.sequence()).string(name).i32(0);
                });
            }
            (ROOT, ADD_LISTENER) => {
                if self.input_revoked
                    || !server
                    || call.pid == 0
                    || self
                        .input_owner
                        .as_ref()
                        .is_some_and(|owner| owner.pid != call.pid)
                {
                    return Err(EX_SECURITY);
                }
                let handle = request.handle().map_err(|_| EX_BAD_PARCELABLE)?;
                let id = if let Some(listener) = self.listeners.get(&handle) {
                    if listener.pid != call.pid {
                        return Err(EX_SECURITY);
                    }
                    listener.id
                } else {
                    if self.display.configuration().is_none()
                        || call.pid == 0
                        || self.listeners.len() >= MAX_LISTENERS
                    {
                        return Err(EX_ILLEGAL_STATE);
                    }
                    let id = self.next_listener;
                    let next = id.checked_add(1).ok_or(EX_ILLEGAL_STATE)?;
                    self.binder
                        .watch(handle, LISTENER_DEATH | u64::from(handle))
                        .map_err(|_| EX_ILLEGAL_STATE)?;
                    if self.input_owner.is_none() {
                        self.input_owner = Some(WindowOwner {
                            pid: call.pid,
                            handle: None,
                        });
                        eprintln!("surfaceflinger: accepted server input listener");
                    }
                    self.next_listener = next;
                    self.listeners.insert(
                        handle,
                        Listener {
                            id,
                            pid: call.pid,
                            offered: None,
                            sent: None,
                        },
                    );
                    id
                };
                // writeParcelable includes a presence word and the size of the body.
                reply.parcelable(|p| {
                    p.i64(id);
                    push_binder(p, &mut offsets, UPDATE_PUBLISHER);
                });
            }
            (ROOT, REMOVE_LISTENER) => {
                let handle = request.handle().map_err(|_| EX_BAD_PARCELABLE)?;
                if self
                    .listeners
                    .get(&handle)
                    .is_some_and(|listener| listener.pid != call.pid)
                {
                    return Err(EX_SECURITY);
                }
                self.remove(handle, false);
            }
            (UPDATE_PUBLISHER, ACK_UPDATE) => {
                // Binder can mask the pid on a one-way ACK. Require the
                // server domain and the live registered listener generation.
                if !server
                    || self
                        .input_owner
                        .as_ref()
                        .is_none_or(|owner| call.pid != 0 && owner.pid != call.pid)
                {
                    return Err(EX_SECURITY);
                }
                let update = request.i64().map_err(|_| EX_BAD_PARCELABLE)?;
                let id = request.i64().map_err(|_| EX_BAD_PARCELABLE)?;
                if let Some(listener) = self
                    .listeners
                    .values_mut()
                    .find(|listener| listener.id == id)
                {
                    if listener.offered == Some(update) {
                        if let Some((_, windows, _)) = &listener.sent {
                            for window in windows.iter() {
                                eprintln!(
                                    "surfaceflinger: acknowledged update={update} listener={id} layer={} owner={} config={} hidden={} region={:?}",
                                    window.layer.sequence(),
                                    window.sink.pid,
                                    window.sink.config,
                                    window.hidden,
                                    window.region
                                );
                            }
                        }
                        listener.offered = None;
                    }
                }
            }
            _ => {
                eprintln!(
                    "surfaceflinger: unsupported server node={} code={}",
                    call.node, call.code
                );
                return Err(EX_UNSUPPORTED_OPERATION);
            }
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }

    pub(super) fn remove(&mut self, handle: u32, died: bool) {
        if self.listeners.remove(&handle).is_some() {
            let _ = self
                .binder
                .forget(handle, LISTENER_DEATH | u64::from(handle), died);
            if self.listeners.is_empty() {
                self.windows.cancel_focus();
            }
        } else if died {
            let _ = self.binder.domain().death_notification(
                false,
                None,
                LISTENER_DEATH | u64::from(handle),
            );
        }
    }

    pub(super) fn update_tunnel_listener(
        &mut self,
        call: &Call<'_>,
        handle: u32,
    ) -> Result<(), i32> {
        let owner = self.tunnel_listeners.get(&handle).copied();
        if owner.is_some_and(|pid| pid != call.pid) {
            return Err(EX_SECURITY);
        }
        let cookie = TUNNEL_DEATH | u64::from(handle);
        if call.code == REMOVE_TUNNEL_LISTENER {
            if self.tunnel_listeners.remove(&handle).is_some() {
                self.binder
                    .forget(handle, cookie, false)
                    .map_err(|_| EX_ILLEGAL_STATE)?;
            }
            return Ok(());
        }
        if self.display.configuration().is_none() || call.pid == 0 {
            return Err(EX_ILLEGAL_STATE);
        }
        if owner.is_none() {
            if self.tunnel_listeners.len() >= MAX_LISTENERS {
                return Err(EX_ILLEGAL_STATE);
            }
            self.binder
                .watch(handle, cookie)
                .map_err(|_| EX_ILLEGAL_STATE)?;
            self.tunnel_listeners.insert(handle, call.pid);
        }
        let mut update = Writer::default();
        // Tunnel mode is enabled by a sideband stream on a layer. The
        // private headless scene owns no layers or sideband streams.
        update.interface(TUNNEL_LISTENER).i32(0);
        self.binder.notify(handle, 1, update.bytes).map_err(|_| {
            self.tunnel_listeners.remove(&handle);
            let _ = self.binder.forget(handle, cookie, false);
            EX_ILLEGAL_STATE
        })?;
        eprintln!("surfaceflinger: registered tunnel listener for headless scene");
        Ok(())
    }
}
