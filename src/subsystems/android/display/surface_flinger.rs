//! Session-owned control plane for Android 15 r1's native compositor clients.
use super::{DisplayConfiguration, DisplayView};
use crate::{
    platforms::process::{Clock, clock_time},
    subsystems::android::binder::{
        Domain, FixturePrincipal, Parcel,
        host_service::{Call, HostService, Service, Stability},
        wire::{Reader, Writer},
    },
};
use std::{collections::BTreeMap, io, os::unix::net::UnixStream};

const NAME: &str = "SurfaceFlingerAIDL";
const COMPOSER: &str = "android.gui.ISurfaceComposer";
const CONNECTION: &str = "android.gui.ISurfaceComposerClient";
const PUBLISHER: &str = "android.gui.IWindowInfosPublisher";
const LISTENER: &str = "android.gui.IWindowInfosListener";
const TUNNEL_LISTENER: &str = "android.gui.ITunnelModeEnabledListener";

const CREATE_CONNECTION: u32 = 3;
const ADD_TUNNEL_LISTENER: u32 = 43;
const REMOVE_TUNNEL_LISTENER: u32 = 44;
const SET_GLOBAL_SHADOW_SETTINGS: u32 = 52;
const ADD_LISTENER: u32 = 65;
const REMOVE_LISTENER: u32 = 66;
const ACK_UPDATE: u32 = 1;
const WINDOW_INFOS_CHANGED: u32 = 1;
const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;
const ROOT: u64 = 1;
const UPDATE_PUBLISHER: u64 = 2;
const MAX_CONNECTIONS: usize = 32;
const MAX_LISTENERS: usize = 32;
const TUNNEL_DEATH: u64 = 1 << 32;

const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_STATE: i32 = -5;
const EX_UNSUPPORTED_OPERATION: i32 = -7;

pub(crate) fn serve(channel: UnixStream, display: DisplayView) -> io::Result<()> {
    let domain = Domain::remote(channel, FixturePrincipal::SurfaceFlinger)?;
    let binder = HostService::register_with_security_context(domain, NAME, Stability::System)?;
    eprintln!("surfaceflinger: registered private session compositor");
    binder.run(&mut SurfaceFlinger {
        binder: &binder,
        display,
        connections: BTreeMap::new(),
        listeners: BTreeMap::new(),
        tunnel_listeners: BTreeMap::new(),
        global_shadow: None,
        next_connection: UPDATE_PUBLISHER + 1,
        next_listener: 1,
        update_id: 1,
    })
}

struct Listener {
    id: i64,
    pid: u32,
    offered: Option<i64>,
    sent: Option<Option<DisplayConfiguration>>,
}

struct SurfaceFlinger<'a> {
    binder: &'a HostService,
    display: DisplayView,
    connections: BTreeMap<u64, u32>,
    listeners: BTreeMap<u32, Listener>,
    tunnel_listeners: BTreeMap<u32, u32>,
    global_shadow: Option<ShadowSettings>,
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
        match self.dispatch(call) {
            Ok(reply) => reply,
            Err(exception) => {
                let mut reply = Writer::default();
                reply.i32(exception).string("").i32(0);
                Parcel::new(reply.bytes, Vec::new())
            }
        }
    }

    fn released(&mut self, node: u64) {
        self.connections.remove(&node);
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
        let mut dead = Vec::new();
        for (&handle, entry) in &mut self.listeners {
            if entry.offered.is_some() || entry.sent == Some(snapshot) {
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
                encode_update(snapshot, id, timestamp),
            ) {
                Ok(()) => {
                    self.update_id = next;
                    entry.offered = Some(id);
                    entry.sent = Some(snapshot);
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
    fn dispatch(&mut self, call: &Call<'_>) -> Result<Parcel, i32> {
        if call.uid != 1000 || call.security_context != b"u:r:system_server:s0\0" {
            return Err(EX_SECURITY);
        }
        let descriptor = match call.node {
            ROOT => COMPOSER,
            UPDATE_PUBLISHER => PUBLISHER,
            node if self.connections.get(&node) == Some(&call.pid) => CONNECTION,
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
            (ROOT, CREATE_CONNECTION) => {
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

fn push_binder(reply: &mut Writer, offsets: &mut Vec<u64>, node: u64) {
    offsets.push(reply.bytes.len() as u64);
    reply
        .i32(0x7362_2a85)
        .i32(0x1000)
        .i64(node as i64)
        .i64(node as i64)
        .i32(Stability::System as i32);
}

fn encode_update(display: Option<DisplayConfiguration>, id: i64, timestamp: i64) -> Vec<u8> {
    let mut payload = Writer::default();
    payload.interface(LISTENER).i32(1);
    // No surfaces have been created in the headless profile.
    payload.i32(0).i32(i32::from(display.is_some()));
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
