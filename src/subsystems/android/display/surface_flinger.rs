//! Session-owned control plane for Android 15 r1's native compositor clients.
use super::{DisplayConfiguration, DisplayView, scene, scene_wire};
use crate::{
    platforms::process::{Clock, clock_time},
    subsystems::android::binder::{
        Domain, FixturePrincipal, Parcel, STATUS_CODE,
        host_service::{Call, HostService, Service, Stability, push_binder},
        wire::{Reader, Writer},
    },
};
use std::{collections::BTreeMap, io, os::unix::net::UnixStream};

const NAME: &str = "SurfaceFlingerAIDL";
const COMPOSER: &str = "android.gui.ISurfaceComposer";
const LEGACY: &str = "android.ui.ISurfaceComposer";
const CONNECTION: &str = "android.gui.ISurfaceComposerClient";
const PUBLISHER: &str = "android.gui.IWindowInfosPublisher";
const LISTENER: &str = "android.gui.IWindowInfosListener";
const TUNNEL_LISTENER: &str = "android.gui.ITunnelModeEnabledListener";

const CREATE_EVENTS: u32 = 2;
const EVENTS: &str = "android.gui.IDisplayEventConnection";
const STEAL_CHANNEL: u32 = 1;
const REQUEST_VSYNC: u32 = 3;
const LATEST_VSYNC: u32 = 4;
const CREATE_CONNECTION: u32 = 3;
const GET_PHYSICAL_DISPLAY_IDS: u32 = 6;
const GET_PHYSICAL_DISPLAY_TOKEN: u32 = 7;
const GET_MAX_ACQUIRED_BUFFER_COUNT: u32 = 64;
const CREATE_SURFACE: u32 = 1;
const SET_TRANSACTION_STATE: u32 = 8;
const ADD_TUNNEL_LISTENER: u32 = 43;
const REMOVE_TUNNEL_LISTENER: u32 = 44;
const NOTIFY_POWER_BOOST: u32 = 51;
const SET_GLOBAL_SHADOW_SETTINGS: u32 = 52;
const ADD_LISTENER: u32 = 65;
const REMOVE_LISTENER: u32 = 66;
const ACK_UPDATE: u32 = 1;
const WINDOW_INFOS_CHANGED: u32 = 1;
const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;
const ROOT: u64 = 1;
const UPDATE_PUBLISHER: u64 = 2;
const LEGACY_ROOT: u64 = 3;
pub(super) const DISPLAY_TOKEN: u64 = LEGACY_ROOT + 1;
const MAX_CONNECTIONS: usize = 32;
const MAX_LISTENERS: usize = 32;
const TUNNEL_DEATH: u64 = 1 << 32;

const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_STATE: i32 = -5;
const EX_UNSUPPORTED_OPERATION: i32 = -7;
const EX_SERVICE_SPECIFIC: i32 = -8;
const NAME_NOT_FOUND: i32 = -2;

pub(crate) fn serve(channel: UnixStream, display: DisplayView) -> io::Result<()> {
    let domain = Domain::remote(channel, FixturePrincipal::SurfaceFlinger)?;
    let binder = HostService::register_with_security_context(domain, NAME, Stability::System)?;
    binder.add_service("SurfaceFlinger", LEGACY_ROOT, Stability::System, 0x1000)?;
    eprintln!("surfaceflinger: registered private session compositor");
    binder.run(&mut SurfaceFlinger {
        binder: &binder,
        display,
        connections: BTreeMap::new(),
        events: BTreeMap::new(),
        listeners: BTreeMap::new(),
        tunnel_listeners: BTreeMap::new(),
        global_shadow: None,
        scene: scene::Scene::default(),
        next_connection: DISPLAY_TOKEN + 1,
        next_listener: 1,
        update_id: 1,
    })
}

type WindowList = std::sync::Arc<Vec<scene::InputWindow>>;

struct Listener {
    id: i64,
    pid: u32,
    offered: Option<i64>,
    sent: Option<(Option<DisplayConfiguration>, WindowList)>,
}

struct SurfaceFlinger<'a> {
    binder: &'a HostService,
    display: DisplayView,
    connections: BTreeMap<u64, u32>,
    events: BTreeMap<u64, (u32, super::vsync::Events)>,
    listeners: BTreeMap<u32, Listener>,
    tunnel_listeners: BTreeMap<u32, u32>,
    global_shadow: Option<ShadowSettings>,
    scene: scene::Scene,
    next_connection: u64,
    next_listener: i64,
    update_id: i64,
}

/// Display-independent scene settings. An eventual renderer can consume
/// these values when a layer actually needs a shadow.
#[derive(PartialEq)]
struct ShadowSettings {
    ambient_rgba: [f32; 4],
    spot_rgba: [f32; 4],
    light_y: f32,
    light_z: f32,
    light_radius: f32,
}

impl ShadowSettings {
    fn read(request: &mut Reader<'_>) -> io::Result<Self> {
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
    fn answer(&mut self, call: &Call<'_>) -> Parcel {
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
        if node == LEGACY_ROOT && code == SET_TRANSACTION_STATE {
            STATUS_CODE
        } else {
            0
        }
    }

    fn released(&mut self, node: u64) {
        self.events.remove(&node);
        self.connections.remove(&node);
        if let Some(id) = scene::LayerId::from_binder(node) {
            self.scene.release(id);
        }
    }

    fn died(&mut self, cookie: u64) {
        if let Ok(handle) = u32::try_from(cookie ^ TUNNEL_DEATH) {
            if self.tunnel_listeners.remove(&handle).is_some() {
                let _ = self.binder.forget(handle, cookie, true);
            }
            return;
        }
        if let Ok(handle) = u32::try_from(cookie) {
            self.remove(handle, true);
        }
    }

    fn active(&self) -> bool {
        self.display.alive()
    }

    fn idle(&mut self) {
        let snapshot = self.display.configuration();
        if snapshot.is_none() {
            self.scene.revoke();
        }
        let mut dead = Vec::new();
        for (&handle, entry) in &mut self.listeners {
            if entry.offered.is_some()
                || entry.sent.as_ref().is_some_and(|(config, windows)| {
                    *config == snapshot && *windows == self.scene.windows
                })
            {
                continue;
            }
            let Ok((seconds, nanos)) = clock_time(Clock::Monotonic) else {
                return;
            };
            let timestamp = seconds * 1_000_000_000 + nanos;
            let id = self.update_id;
            let Some(next) = id.checked_add(1) else {
                return;
            };
            match self.binder.notify(
                handle,
                WINDOW_INFOS_CHANGED,
                encode_update(snapshot, &self.scene.windows, id, timestamp),
            ) {
                Ok(()) => {
                    self.update_id = next;
                    entry.offered = Some(id);
                    entry.sent = Some((snapshot, self.scene.windows.clone()));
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
                Err(_) => {}
            }
        }
        for handle in dead {
            self.remove(handle, false);
        }
    }
}

impl SurfaceFlinger<'_> {
    fn apply_transaction(&mut self, call: &Call<'_>) -> Result<(), i32> {
        if call.uid != 1000 || call.security_context != b"u:r:system_server:s0\0" {
            if call.security_context == b"u:r:system_app:s0\0" {
                eprintln!(
                    "surfaceflinger: denied app transaction pid={} bytes={} objects={}",
                    call.pid,
                    call.parcel.len(),
                    call.objects.len()
                );
            }
            return Err(-1);
        }
        let display = self.display.configuration().ok_or(-19)?;
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(LEGACY).map_err(|_| -1)?;
        let layers =
            scene_wire::transaction(&mut request, display).map_err(|error| match error.kind() {
                io::ErrorKind::PermissionDenied => -1,
                io::ErrorKind::Unsupported => -38,
                _ => -22,
            })?;
        self.scene
            .apply(call.pid, layers, display)
            .map_err(|error| match error {
                scene::Error::Owner => -1,
                scene::Error::Missing => -2,
                scene::Error::Invalid => -22,
                scene::Error::Unsupported => -38,
                scene::Error::Capacity => -12,
            })
    }

    fn event_call(&mut self, call: &Call<'_>) -> Result<Parcel, i32> {
        // The HOME receives timing events on a separate capability from
        // its SurfaceSession connection.
        let root = call.node == ROOT;
        // Binder masks the sender PID on oneway calls. Only the owner of
        // the strong capability in the admitted system_app endpoint may
        // request a pulse. Creation and descriptor transfer stay synchronous.
        let pulse = !root && call.code == REQUEST_VSYNC;
        if self.display.configuration().is_none()
            || (call.pid == 0) != pulse
            || (!root
                && !self
                    .events
                    .get(&call.node)
                    .is_some_and(|(pid, _)| pulse || *pid == call.pid))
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
                let events =
                    super::vsync::Events::new(&self.display).map_err(|_| EX_ILLEGAL_STATE)?;
                let node = self.next_connection;
                self.next_connection = node.checked_add(1).ok_or(EX_ILLEGAL_STATE)?;
                self.events.insert(node, (call.pid, events));
                push_binder(&mut reply, &mut offsets, node);
            } else {
                if !request.is_empty() || !call.objects.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                let (_, events) = self.events.get_mut(&call.node).ok_or(EX_SECURITY)?;
                match call.code {
                    STEAL_CHANNEL => {
                        return events.steal().map(Parcel::bit_tube).ok_or(EX_ILLEGAL_STATE);
                    }
                    LATEST_VSYNC => super::vsync::latest(&self.display, &mut reply)
                        .map_err(|_| EX_ILLEGAL_STATE)?,
                    REQUEST_VSYNC => events.request().map_err(|_| EX_ILLEGAL_STATE)?,
                    _ => return Err(EX_UNSUPPORTED_OPERATION),
                }
            }
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }

    fn dispatch(&mut self, call: &Call<'_>) -> Result<Parcel, i32> {
        let home = call.uid == 1000 && call.security_context == b"u:r:system_app:s0\0";
        let server = call.uid == 1000 && call.security_context == b"u:r:system_server:s0\0";
        if !server && !home {
            return Err(EX_SECURITY);
        }
        // SurfaceSession acquires its own client on first reference.
        // Possessing this node does not authorize any layer operation.
        if home && !home_client_call(call, &self.connections) {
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
                && self.connections.get(&node) == Some(&call.pid) =>
            {
                CONNECTION
            }
            node if self.display.configuration().is_some()
                && scene::LayerId::from_binder(node)
                    .is_some_and(|id| self.scene.name(call.pid, id).is_ok()) =>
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
                        config.refresh_hz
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
                reply.i32(super::vsync::max_acquired_buffers(config.refresh_hz as u64));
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
                    reply.i32(0x7362_2a85).i32(0).i64(0).i64(0).i32(0);
                }
            }
            (ROOT, CREATE_CONNECTION) => {
                if !request.is_empty() || !call.objects.is_empty() {
                    return Err(EX_BAD_PARCELABLE);
                }
                if self.display.configuration().is_none()
                    || call.pid == 0
                    || self.connections.len() >= MAX_CONNECTIONS
                {
                    return Err(EX_ILLEGAL_STATE);
                }
                let connection = self.next_connection;
                self.next_connection = connection.checked_add(1).ok_or(EX_ILLEGAL_STATE)?;
                self.connections.insert(connection, call.pid);
                push_binder(&mut reply, &mut offsets, connection);
            }
            (node, CREATE_SURFACE) if self.connections.get(&node) == Some(&call.pid) => {
                if self.display.configuration().is_none() {
                    return Err(EX_ILLEGAL_STATE);
                }
                let create = read_creation(&mut request).map_err(|_| EX_BAD_PARCELABLE)?;
                let parent = create.parent.map(scene::LayerId::sequence);
                let requested = create.flags;
                let id = self.scene.create(call.pid,create).map_err(|err|{
                    eprintln!("surfaceflinger: rejected creation flags={requested:#x} parent={parent:?} reason={err:?}");
                    scene_exception(err)
                })?;
                let name = self.scene.name(call.pid, id).map_err(scene_exception)?;
                let (flags, metadata) = self
                    .scene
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
                        .watch(handle, u64::from(handle))
                        .map_err(|_| EX_ILLEGAL_STATE)?;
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
                let update = request.i64().map_err(|_| EX_BAD_PARCELABLE)?;
                let id = request.i64().map_err(|_| EX_BAD_PARCELABLE)?;
                if let Some(listener) = self
                    .listeners
                    .values_mut()
                    .find(|listener| listener.id == id)
                {
                    if listener.offered == Some(update) {
                        if let Some((_, windows)) = &listener.sent {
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
            _ => return Err(EX_UNSUPPORTED_OPERATION),
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }

    fn remove(&mut self, handle: u32, died: bool) {
        if self.listeners.remove(&handle).is_some() {
            let _ = self.binder.forget(handle, u64::from(handle), died);
        } else if died {
            let _ = self
                .binder
                .domain()
                .death_notification(false, None, u64::from(handle));
        }
    }

    fn update_tunnel_listener(&mut self, call: &Call<'_>, handle: u32) -> Result<(), i32> {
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

fn home_client_call(call: &Call<'_>, owners: &BTreeMap<u64, u32>) -> bool {
    call.pid != 0
        && ((call.node == ROOT
            && matches!(call.code, CREATE_CONNECTION | GET_MAX_ACQUIRED_BUFFER_COUNT))
            || (matches!(call.code, PING | INTERFACE) && owners.get(&call.node) == Some(&call.pid)))
}

fn read_boost(request: &mut Reader<'_>, objects: &[u64]) -> Result<i32, i32> {
    let boost = request.i32().map_err(|_| EX_BAD_PARCELABLE)?;
    if !objects.is_empty() || !request.is_empty() {
        return Err(EX_BAD_PARCELABLE);
    }
    Ok(boost)
}

fn scene_exception(error: scene::Error) -> i32 {
    match error {
        scene::Error::Missing => EX_SERVICE_SPECIFIC,
        scene::Error::Owner => EX_SECURITY,
        scene::Error::Unsupported => EX_UNSUPPORTED_OPERATION,
        scene::Error::Invalid => EX_BAD_PARCELABLE,
        scene::Error::Capacity => EX_ILLEGAL_STATE,
    }
}

fn read_creation(request: &mut Reader<'_>) -> io::Result<scene::Creation> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let name = request.string()?;
    let flags = request.i32()? as u32;
    let parent = request
        .nullable_local_binder()?
        .map(|node| scene::LayerId::from_binder(node).ok_or_else(invalid))
        .transpose()?;
    // LayerMetadata is a C++ parcelable. Its payload is the map as written
    // by gui::LayerMetadata, preceded by the AIDL non-null marker.
    if request.i32()? != 1 || name.len() > 1024 {
        return Err(invalid());
    }
    let entries = request.list(|reader| {
        let key = reader.i32()? as u32;
        let len = usize::try_from(reader.i32()?).map_err(|_| invalid())?;
        Ok((key, reader.take(len)?.to_vec()))
    })?;
    let count = entries.len();
    let metadata: BTreeMap<_, _> = entries.into_iter().collect();
    if !request.is_empty() || metadata.len() != count {
        return Err(invalid());
    }
    Ok(scene::Creation {
        name,
        flags,
        parent,
        metadata,
    })
}

fn encode_update(
    display: Option<DisplayConfiguration>,
    windows: &[scene::InputWindow],
    id: i64,
    timestamp: i64,
) -> Vec<u8> {
    let mut payload = Writer::default();
    payload.interface(LISTENER).i32(1);
    // Container and no-fill layers have no input window unless one is supplied.
    payload.i32(windows.len() as i32);
    for window in windows {
        scene_wire::write_window(&mut payload, window);
    }
    payload.i32(i32::from(display.is_some()));
    if let Some(display) = display {
        payload
            .i32(0)
            .i32(display.width as i32)
            .i32(display.height as i32);
        for value in [1.0_f32, 0.0, 0.0, 0.0, 1.0, 0.0] {
            payload.i32(value.to_bits() as i32);
        }
    }
    // This wire field correlates acknowledgement of logical updates. The
    // headless implementation does not issue presentation or vsync events.
    payload.i64(id).i64(timestamp);
    payload.bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_session_cannot_modify_the_scene_or_inspect_a_peer() {
        let mut owners = BTreeMap::from([(9, 42)]);
        let mut call = Call {
            node: ROOT,
            pid: 42,
            code: CREATE_CONNECTION,
            uid: 1000,
            security_context: b"u:r:system_app:s0\0",
            parcel: &[],
            objects: &[],
        };
        assert!(home_client_call(&call, &owners));
        call.code = GET_MAX_ACQUIRED_BUFFER_COUNT;
        assert!(home_client_call(&call, &owners));
        call.pid = 0;
        assert!(!home_client_call(&call, &owners));
        call.pid = 42;
        call.code = SET_GLOBAL_SHADOW_SETTINGS;
        assert!(!home_client_call(&call, &owners));
        call.node = 9;
        call.code = CREATE_SURFACE;
        assert!(!home_client_call(&call, &owners));
        call.code = INTERFACE;
        assert!(home_client_call(&call, &owners));
        call.pid = 43;
        assert!(!home_client_call(&call, &owners));
        owners.remove(&9);
        call.pid = 42;
        assert!(!home_client_call(&call, &owners));
    }

    #[test]
    fn composer_boost_requires_one_scalar_and_no_binder_objects() {
        let decode = |bytes: &[u8], objects: &[u64]| read_boost(&mut Reader::new(bytes), objects);
        assert_eq!(decode(&0i32.to_le_bytes(), &[]), Ok(0));
        assert_eq!(decode(&3i32.to_le_bytes(), &[]), Ok(3));
        assert_eq!(decode(&[0; 3], &[]), Err(EX_BAD_PARCELABLE));
        assert_eq!(decode(&[0; 8], &[]), Err(EX_BAD_PARCELABLE));
        assert_eq!(decode(&[0; 4], &[0]), Err(EX_BAD_PARCELABLE));
    }

    #[test]
    fn shadow_settings_decode_the_two_colors_and_light_geometry() {
        let ambient = [0.0f32, 0.0, 0.0, 0.125];
        let spot = [0.25f32, 0.5, 0.75, 1.0];
        let mut request = Writer::default();
        for rgba in [ambient, spot] {
            request.parcelable(|color| {
                for value in rgba {
                    color.i32(value.to_bits() as i32);
                }
            });
        }
        for scalar in [26.0f32, 18.0, 5.0] {
            request.i32(scalar.to_bits() as i32);
        }
        let settings = ShadowSettings::read(&mut Reader::new(&request.bytes)).unwrap();
        assert_eq!(settings.ambient_rgba, ambient);
        assert_eq!(settings.spot_rgba, spot);
        assert_eq!(
            [settings.light_y, settings.light_z, settings.light_radius],
            [26.0, 18.0, 5.0]
        );
        assert!(ShadowSettings::read(&mut Reader::new(&request.bytes[..56])).is_err());
        request.i32(0);
        assert!(ShadowSettings::read(&mut Reader::new(&request.bytes)).is_err());
    }
}
