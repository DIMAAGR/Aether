//! Session-owned control plane for Android 15 r1's native compositor clients.
mod app_layers;
mod picture;
mod presentation;
use super::window_manager::HostedWindows;
use super::{DisplayConfiguration, DisplayView, SharedSlot, scene, scene_wire};
use super::{
    window_authority::WindowAuthority, window_manager::WindowManager, window_session::Compositor,
};
use crate::android::{admission::AdmittedApp, visual_fixture::VisualFixture};
use crate::{
    platforms::process::{Clock, clock_time},
    subsystems::android::binder::{
        Domain, FixturePrincipal, Parcel, STATUS_CODE,
        host_service::{Call, HostEvent, HostService, Service, Stability, push_binder},
        wire::{Reader, Writer},
    },
};
use presentation::Queue;
use std::{collections::BTreeMap, io, os::fd::AsFd, os::unix::net::UnixStream};

pub(super) const NAME: &str = "SurfaceFlingerAIDL";
const COMPOSER: &str = "android.gui.ISurfaceComposer";
const LEGACY: &str = "android.ui.ISurfaceComposer";
const CONNECTION: &str = "android.gui.ISurfaceComposerClient";
const PUBLISHER: &str = "android.gui.IWindowInfosPublisher";
const LISTENER: &str = "android.gui.IWindowInfosListener";
const TUNNEL_LISTENER: &str = "android.gui.ITunnelModeEnabledListener";

const BOOT_FINISHED: u32 = 1;
const WINDOW_DEATH: u64 = 3 << 32;
// Untagged handles are reserved for the window manager's death watches.
const LISTENER_DEATH: u64 = 4 << 32;
const SET_FOCUSED_WINDOW: u32 = 3;
const CREATE_EVENTS: u32 = 2;
const EVENTS: &str = "android.gui.IDisplayEventConnection";
const STEAL_CHANNEL: u32 = 1;
const REQUEST_VSYNC: u32 = 3;
const LATEST_VSYNC: u32 = 4;
const CREATE_CONNECTION: u32 = 3;
const GET_PHYSICAL_DISPLAY_IDS: u32 = 6;
const GET_STATIC_DISPLAY_INFO: u32 = 12;
const GET_DYNAMIC_DISPLAY_INFO_FROM_ID: u32 = 13;
const GET_COMPOSITION_PREFERENCE: u32 = 33;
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
const MAX_LISTENERS: usize = 32;
const FIRST_APPLICATION_UID: u32 = 10000;
const PRODUCER_DEATH: u64 = 2 << 32;
const TUNNEL_DEATH: u64 = 1 << 32;

const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_ARGUMENT: i32 = -3;
const EX_ILLEGAL_STATE: i32 = -5;
const EX_UNSUPPORTED_OPERATION: i32 = -7;
const EX_SERVICE_SPECIFIC: i32 = -8;
const NAME_NOT_FOUND: i32 = -2;

enum WindowSlot<'a> {
    Reserved {
        plans: std::sync::mpsc::Receiver<Box<HostedWindows>>,
        pending: Option<Box<HostedWindows>>,
    },
    Ready(Box<WindowManager<'a, HostService>>),
}

pub(crate) fn serve(
    channel: UnixStream,
    display: DisplayView,
    preview: Option<(AdmittedApp, UnixStream, Option<UnixStream>)>,
    hosted: Option<super::WindowPublication>,
) -> io::Result<()> {
    let domain = Domain::remote(channel, FixturePrincipal::SurfaceFlinger)?;
    let binder = HostService::register_with_security_context(domain, NAME, Stability::System)?;
    binder.add_service("SurfaceFlinger", LEGACY_ROOT, Stability::System, 0x1100)?;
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

type WindowList = std::sync::Arc<Vec<scene::InputWindow>>;

// A validated server listener identifies the input peer. Keep its Binder
// death watch from registration. Acquire the separate WMS watch only on
// acknowledged focus, before publishing input rights for this display.
struct WindowOwner {
    handle: Option<u32>,
    pid: u32,
}

impl WindowOwner {
    fn watch_once(&mut self, acquire: impl FnOnce() -> io::Result<u32>) -> io::Result<()> {
        if self.handle.is_none() {
            self.handle = Some(acquire()?);
        }
        Ok(())
    }
}

struct Listener {
    id: i64,
    pid: u32,
    offered: Option<i64>,
    sent: Option<(Option<DisplayConfiguration>, WindowList, i64)>,
}

impl Listener {
    fn authorizes_focus(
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
    fn current(&self, display: Option<DisplayConfiguration>, windows: &WindowList) -> bool {
        self.sent.as_ref().is_some_and(|(config, offered, _)| {
            *config == display && std::sync::Arc::ptr_eq(offered, windows)
        })
    }
}

struct SurfaceFlinger<'a> {
    binder: &'a HostService,
    display: DisplayView,
    preview: Option<(AdmittedApp, UnixStream, Option<UnixStream>)>,
    // WMS can retire animation leashes after the presenter has gone.
    // This scheduling hint never grants presentation or input rights.
    interactive_schedule: bool,
    offered: Option<scene::LayerId>,
    // One presentation stream, potentially several independent producer queues.
    draining: Option<scene::LayerId>,
    // The finish request was already sent for a preceding base.
    finishing: bool,
    /// The size the window of the Mac asked for last.
    wanted: Option<[i32; 2]>,
    half_density: bool,
    picture: picture::Picture,
    last_serial: u32,
    announced: bool,
    panel: presentation::Panel,
    app_layers: app_layers::AppLayers,
    // Only the reader. This cannot keep a grant or its writer alive.
    disconnect: Option<std::sync::Arc<std::fs::File>>,
    retry_update: bool,
    events: BTreeMap<u64, (u32, u32, super::vsync::Events)>,
    listeners: BTreeMap<u32, Listener>,
    tunnel_listeners: BTreeMap<u32, u32>,
    global_shadow: Option<ShadowSettings>,
    windows: WindowAuthority<'a>,
    managed: Option<WindowSlot<'a>>,
    input_owner: Option<WindowOwner>,
    input_revoked: bool,
    // One bounded queue per layer. Only uncached submissions with an FD.
    // Retain the real read right and callback reference until consumption
    // or revocation, without claiming that presentation happened.
    pending: BTreeMap<scene::LayerId, Queue>,
    next_connection: u64,
    next_listener: i64,
    update_id: i64,
    sf_created: std::time::Instant,
    sf_first_received: Option<std::time::Instant>,
    sf_first_sent: Option<std::time::Instant>,
    #[cfg(all(target_os = "macos", feature = "keystore"))]
    iosurface: Option<std::sync::Arc<crate::platforms::iosurface_hub::IosurfaceHub>>,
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
                super::window_manager::PUSH_ACTIVITY | super::window_manager::POP_ACTIVITY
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
                    super::window_manager::PUSH_SEE_THROUGH | super::window_manager::POP_SEE_THROUGH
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
        let mut input = [None; super::MAX_WINDOWS];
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
            let Ok((seconds, nanos)) = clock_time(Clock::Monotonic) else {
                self.retry_update = true;
                return;
            };
            let timestamp = seconds * 1_000_000_000 + nanos;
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

impl SurfaceFlinger<'_> {
    /// The last frame of the base stays on screen until the next one.
    fn withdraw_offer(&mut self) {
        if let Some(id) = self.offered.take()
            && let Some(queue) = self.pending.get_mut(&id)
        {
            self.draining = Some(id);
            queue.withdraw();
            self.retry_update = true;
        }
    }

    fn retire(&mut self, id: scene::LayerId, died: bool) {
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
    fn cached_layers(&self) -> Vec<scene::LayerId> {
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

    fn submit(
        &mut self,
        call: &Call<'_>,
        source: Option<(u32, u64, &std::fs::File)>,
        credit: Option<std::sync::Arc<std::fs::File>>,
    ) -> io::Result<()> {
        if call.node != LEGACY_ROOT
            || call.code != SET_TRANSACTION_STATE
            || call.pid != 0
            || !super::super::graphics_allocator::authorized_producer(
                call.uid,
                call.security_context,
            )
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if self.names_app_layer(call) {
            return self.app_transaction(call, source, credit);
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
    fn accept_frame(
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
    fn names_app_layer(&self, call: &Call<'_>) -> bool {
        let mut r = Reader::with_objects(call.parcel, call.objects);
        r.interface(LEGACY).is_ok()
            && matches!(
                scene_wire::app_layers::first_target(&mut r),
                Ok((count, Some(id)))
                    if count > 1 || self.windows.scene().app_layer(id, call.uid).is_some()
            )
    }

    fn app_transaction(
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
        let target = |id| {
            let target = match scene.app_layer(id, call.uid) {
                Some((pid, _)) => Target::App(pid),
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
        let mut kinds = BTreeMap::new();
        for state in &transaction.states {
            let pid = match target(state.id).ok_or(io::ErrorKind::PermissionDenied)? {
                Target::App(pid) | Target::Window(pid) => pid,
            };
            if *owner.get_or_insert(pid) != pid {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            if let Some((_, kind)) = scene.app_layer(state.id, call.uid) {
                if let Some(frame) = &state.frame {
                    self.app_layers.check(state.id, kind, frame)?;
                }
                kinds.insert(state.id, kind);
            } else if let (Some(frame), Some(queue)) = (&state.frame, self.pending.get(&state.id)) {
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
        self.windows
            .apply(self.binder, owner, display, updates, None, false)
            .map_err(|status| match status {
                -1 | -2 => io::Error::from(io::ErrorKind::PermissionDenied),
                -38 => io::ErrorKind::Unsupported.into(),
                _ => io::ErrorKind::InvalidData.into(),
            })?;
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

    fn apply_transaction(&mut self, call: &Call<'_>) -> Result<(), i32> {
        if call.uid >= FIRST_APPLICATION_UID
            && super::super::graphics_allocator::authorized_producer(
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
            && super::super::graphics_allocator::authorized_producer(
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
            && call.uid == 10009
            && super::super::graphics_allocator::authorized_producer(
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
            && call.uid == 10009
            && matches!(self.preview, Some((_, _, Some(_))))
        {
            return self.submit(call, None, None).map_err(|err| {
                eprintln!("surfaceflinger: cached drawing rejected {err:?}");
                -1
            });
        }
        if call.uid != 1000 || call.security_context != b"u:r:system_server:s0\0" {
            if call.security_context == b"u:r:system_app:s0\0" {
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

    fn event_call(&mut self, call: &Call<'_>) -> Result<Parcel, i32> {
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
                let events =
                    super::vsync::Events::new(&self.display).map_err(|_| EX_ILLEGAL_STATE)?;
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
        if call.node == ROOT
            && call.code == super::window_manager::OFFER_WINDOW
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
        let home = call.uid == 1000 && call.security_context == b"u:r:system_app:s0\0";
        let server = call.uid == 1000 && call.security_context == b"u:r:system_server:s0\0";
        let probe = call.uid == 10010
            && call.security_context == b"u:r:untrusted_app:s0:c10,c256,c512,c768\0"
            || call.uid == 10009
                && call.security_context == b"u:r:untrusted_app:s0:c9,c256,c512,c768\0";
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
                reply.i32(super::vsync::max_acquired_buffers(config.refresh));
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
                    reply.i32(0x7362_2a85).i32(0).i64(0).i64(0).i32(0);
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

    fn remove(&mut self, handle: u32, died: bool) {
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

fn display_query(node: u64, code: u32, pid: u32) -> bool {
    pid != 0
        && node == ROOT
        && matches!(
            code,
            GET_PHYSICAL_DISPLAY_IDS
                | GET_STATIC_DISPLAY_INFO
                | GET_DYNAMIC_DISPLAY_INFO_FROM_ID
                | GET_COMPOSITION_PREFERENCE
        )
}

// Android 15 r1 android.gui parcelables, matching display_device.cpp.
// One internal, non-secure display. No HDR, wide gamut or panel timings.
// Android 15 r1 ITransactionCompletedListener.cpp, Layer::setTransactionCompletedListeners
// (willPresent=false). These are CallbackHandle defaults for a transaction
// without a buffer, latch, release or present fence. The pinned libgui
// serializes both frame numbers (frametimestamps_previousrelease).
fn unlatched_stats(group: &scene_wire::Completion, commit: bool) -> Parcel {
    let period = super::vsync::Refresh::DEFAULT.period();
    let mut w = Writer::default();
    let mut offsets = Vec::new();
    w.interface("android.gui.ITransactionComposerListener");
    w.i32(1) // SafeInterface ListenerStats present
        .i32(1)
        .i32(1) // one TransactionStats
        .i32(1)
        .i32(1)
        .i64(group.callback)
        .i32(i32::from(commit)) // one ON_COMPLETE or ON_COMMIT
        .i64(-1)
        .i32(0) // no latch or present fence
        .i32(group.surfaces.len() as i32);
    for id in &group.surfaces {
        w.i32(1);
        push_binder(&mut w, &mut offsets, id.binder());
        w.i32(0)
            .i64(-1) // no acquire fence or time
            .i32(0)
            .i32(0)
            .i32(0) // no release fence, transform hint or acquired buffers
            .i32(1)
            .i64(0)
            .i64(0)
            .i32(0) // frame history, no GPU fence
            .i64(0)
            .i64(period)
            .i64(period) // CompositorTiming defaults
            .i64(0)
            .i64(0)
            .i32(0) // refresh, dequeue, jank count
            .i32(1)
            .i64(0)
            .i64(0); // ReleaseCallbackId::INVALID_ID
    }
    Parcel::new(w.bytes, offsets)
}

#[test]
fn empty_completion_names_no_layer_or_fence() {
    for commit in [false, true] {
        let parcel = unlatched_stats(
            &scene_wire::Completion {
                listener: 4,
                callback: 73,
                surfaces: Vec::new(),
            },
            commit,
        );
        assert!(parcel.offsets.is_empty());
        let mut r = Reader::new(&parcel.bytes);
        r.interface("android.gui.ITransactionComposerListener")
            .unwrap();
        for _ in 0..5 {
            assert_eq!(r.i32().unwrap(), 1);
        }
        assert_eq!(r.i64().unwrap(), 73);
        assert_eq!(r.i32().unwrap(), i32::from(commit));
        assert_eq!(r.i64().unwrap(), -1);
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 0);
        assert!(r.is_empty());
    }
}

#[test]
fn completion_reports_no_latch_or_fences_and_preserves_layer_identity() {
    let group = scene_wire::Completion {
        listener: 4,
        callback: 73,
        surfaces: [47u64, 50]
            .map(|n| scene::LayerId::from_binder((1u64 << 32) + n).unwrap())
            .to_vec(),
    };
    let parcel = unlatched_stats(&group, false);
    assert_eq!(parcel.offsets.len(), 2);
    let mut r = Reader::with_objects(&parcel.bytes, &parcel.offsets);
    r.interface("android.gui.ITransactionComposerListener")
        .unwrap();
    for _ in 0..5 {
        assert_eq!(r.i32().unwrap(), 1);
    }
    assert_eq!(r.i64().unwrap(), 73);
    assert_eq!(r.i32().unwrap(), 0);
    assert_eq!(r.i64().unwrap(), -1);
    assert_eq!(r.i32().unwrap(), 0);
    assert_eq!(r.i32().unwrap(), 2);
    for id in group.surfaces {
        assert_eq!(r.i32().unwrap(), 1);
        assert_eq!(r.nullable_local_binder().unwrap(), Some(id.binder()));
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i64().unwrap(), -1);
        for expected in [0, 0, 0, 1] {
            assert_eq!(r.i32().unwrap(), expected);
        }
        assert_eq!(r.i64().unwrap(), 0);
        assert_eq!(r.i64().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 0);
        for expected in [0, 16_666_667, 16_666_667, 0, 0] {
            assert_eq!(r.i64().unwrap(), expected);
        }
        assert_eq!(r.i32().unwrap(), 0);
        assert_eq!(r.i32().unwrap(), 1);
        assert_eq!(r.i64().unwrap(), 0);
        assert_eq!(r.i64().unwrap(), 0);
    }
    assert!(r.is_empty());
}

fn write_display_query(reply: &mut Writer, code: u32, config: DisplayConfiguration) {
    let dpi = config.density_dpi as f32;
    let hz = config.refresh.hz().to_bits() as i32;
    reply.parcelable(|info| match code {
        GET_STATIC_DISPLAY_INFO => {
            info.i32(0)
                .i32((dpi / 160.0).to_bits() as i32)
                .i32(0)
                .i32(0)
                .i32(0);
        }
        GET_DYNAMIC_DISPLAY_INFO_FROM_ID => {
            info.i32(1).parcelable(|mode| {
                mode.i32(0).parcelable(|size| {
                    size.i32(config.width as i32).i32(config.height as i32);
                });
                mode.i32(dpi.to_bits() as i32)
                    .i32(dpi.to_bits() as i32)
                    .i32(0)
                    .i32(hz)
                    .i32(hz)
                    .i64(0)
                    .i64(0)
                    .i64(0)
                    .i32(0);
            });
            info.i32(0).i32(hz).i32(1).i32(0).i32(0);
            info.parcelable(|hdr| {
                let unknown = (-1.0f32).to_bits() as i32;
                hdr.i32(0).i32(unknown).i32(unknown).i32(unknown);
            });
            info.i32(0).i32(0).i32(-1);
        }
        GET_COMPOSITION_PREFERENCE => {
            const SRGB: i32 = 0x0881_0000;
            const RGBA_8888: i32 = 1;
            info.i32(SRGB).i32(RGBA_8888).i32(SRGB).i32(RGBA_8888);
        }
        _ => unreachable!(),
    });
}

#[test]
fn native_display_mode_tracks_the_session_configuration() -> io::Result<()> {
    let config = DisplayConfiguration::new(1080, 2220, 320)?;
    let mut bytes = Writer::default();
    for code in [
        GET_STATIC_DISPLAY_INFO,
        GET_DYNAMIC_DISPLAY_INFO_FROM_ID,
        GET_COMPOSITION_PREFERENCE,
    ] {
        write_display_query(&mut bytes, code, config);
    }
    let mut r = Reader::new(&bytes.bytes);
    r.parcelable(|info| {
        assert_eq!(info.i32()?, 0);
        assert_eq!(info.i32()?, 2f32.to_bits() as i32);
        assert_eq!(info.take(12)?, [0; 12]);
        assert!(info.is_empty());
        Ok(())
    })?;
    r.parcelable(|info| {
        assert_eq!(info.i32()?, 1);
        info.parcelable(|mode| {
            assert_eq!(mode.i32()?, 0);
            mode.parcelable(|size| {
                assert_eq!((size.i32()?, size.i32()?), (1080, 2220));
                assert!(size.is_empty());
                Ok(())
            })?;
            for expected in [320f32, 320., 0., 60., 60.] {
                assert_eq!(mode.i32()?, expected.to_bits() as i32);
            }
            assert_eq!(mode.take(28)?, [0; 28]);
            assert!(mode.is_empty());
            Ok(())
        })?;
        assert_eq!(info.i32()?, 0);
        assert_eq!(info.i32()?, 60f32.to_bits() as i32);
        assert_eq!(info.i32()?, 1);
        assert_eq!(info.i64()?, 0);
        info.parcelable(|hdr| {
            assert_eq!(hdr.i32()?, 0);
            for _ in 0..3 {
                assert_eq!(hdr.i32()?, (-1f32).to_bits() as i32);
            }
            assert!(hdr.is_empty());
            Ok(())
        })?;
        assert_eq!((info.i64()?, info.i32()?), (0, -1));
        assert!(info.is_empty());
        Ok(())
    })?;
    r.parcelable(|info| {
        for _ in 0..2 {
            assert_eq!((info.i32()?, info.i32()?), (0x0881_0000, 1));
        }
        assert!(info.is_empty());
        Ok(())
    })?;
    assert!(r.is_empty());
    Ok(())
}

#[test]
fn probe_display_queries_exclude_display_token_and_mutations() {
    for code in 1..=64 {
        assert_eq!(
            display_query(ROOT, code, 101),
            matches!(code, 6 | 12 | 13 | 33)
        );
        assert!(!display_query(LEGACY_ROOT, code, 101));
        assert!(!display_query(ROOT, code, 0));
    }
}

fn surface_client_call(call: &Call<'_>, windows: &WindowAuthority<'_>) -> bool {
    call.pid != 0
        && ((call.node == ROOT
            && matches!(call.code, CREATE_CONNECTION | GET_MAX_ACQUIRED_BUFFER_COUNT))
            || ((matches!(call.code, PING | INTERFACE)
                // Only an application anchors layers below its own window.
                || (call.code == CREATE_SURFACE && call.uid >= FIRST_APPLICATION_UID))
                && windows.owns(call.node, call.pid, call.uid)))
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
) -> Parcel {
    let mut offsets = Vec::new();
    let mut payload = Writer::default();
    payload.interface(LISTENER).i32(1);
    // Container and no-fill layers have no input window unless one is supplied.
    payload.i32(windows.len() as i32);
    for window in windows {
        scene_wire::write_window(&mut payload, &mut offsets, window);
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
    Parcel::new(payload.bytes, offsets)
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_watch_is_local_and_retryable_without_boot_notification() {
        let mut owner = WindowOwner {
            pid: 7,
            handle: None,
        };
        assert!(
            owner
                .watch_once(|| Err(io::ErrorKind::PermissionDenied.into()))
                .is_err()
        );
        assert_eq!(owner.handle, None);
        owner.watch_once(|| Ok(3)).unwrap();
        owner.watch_once(|| panic!("reacquired watch")).unwrap();
        assert_eq!(owner.handle, Some(3));
        let mut another = WindowOwner {
            pid: 7,
            handle: None,
        };
        another.watch_once(|| Ok(5)).unwrap();
        assert_eq!(another.handle, Some(5));
    }

    #[test]
    fn equal_window_contents_do_not_transfer_an_ack_between_generations() {
        let display = super::DisplayConfiguration::new(1080, 2400, 420).unwrap();
        let initial = super::WindowList::default();
        let listener = super::Listener {
            id: 1,
            pid: 7,
            offered: None,
            sent: Some((Some(display), initial.clone(), 1)),
        };
        let owner = 7;
        assert!(listener.authorizes_focus(owner, Some(display), &initial));
        assert!(!listener.authorizes_focus(8, Some(display), &initial));
        assert!(!listener.authorizes_focus(owner, None, &initial));
        assert!(!listener.authorizes_focus(owner, Some(display), &WindowList::default()));
        let mut listener = listener;
        listener.offered = Some(1);
        assert!(!listener.authorizes_focus(owner, Some(display), &initial));
        assert!(listener.current(Some(display), &initial));
        assert!(!listener.current(None, &initial));
        assert!(!listener.current(Some(display), &super::WindowList::default()));
    }

    use super::*;

    #[test]
    fn home_session_cannot_modify_the_scene_or_inspect_a_peer() {
        let mut owners = WindowAuthority::default();
        assert!(owners.connect(9, 42, 1000));
        let mut call = Call {
            node: ROOT,
            pid: 42,
            code: CREATE_CONNECTION,
            uid: 1000,
            security_context: b"u:r:system_app:s0\0",
            parcel: &[],
            objects: &[],
        };
        assert!(surface_client_call(&call, &owners));
        call.code = GET_MAX_ACQUIRED_BUFFER_COUNT;
        assert!(surface_client_call(&call, &owners));
        call.pid = 0;
        assert!(!surface_client_call(&call, &owners));
        call.pid = 42;
        call.code = SET_GLOBAL_SHADOW_SETTINGS;
        assert!(!surface_client_call(&call, &owners));
        call.node = 9;
        call.code = CREATE_SURFACE;
        assert!(!surface_client_call(&call, &owners));
        call.code = INTERFACE;
        assert!(surface_client_call(&call, &owners));
        call.pid = 43;
        assert!(!surface_client_call(&call, &owners));
        owners.disconnect(9);
        call.pid = 42;
        assert!(!surface_client_call(&call, &owners));
    }

    #[test]
    fn only_the_application_of_a_session_creates_layers_in_it() {
        let mut owners = WindowAuthority::default();
        assert!(owners.connect(9, 42, 10009));
        let mut call = Call {
            node: 9,
            pid: 42,
            code: CREATE_SURFACE,
            uid: 10009,
            security_context: b"u:r:untrusted_app:s0\0",
            parcel: &[],
            objects: &[],
        };
        assert!(surface_client_call(&call, &owners));
        call.uid = 10010;
        assert!(!surface_client_call(&call, &owners));
        call.uid = 10009;
        call.pid = 43;
        assert!(!surface_client_call(&call, &owners));
        call.pid = 42;
        call.code = SET_GLOBAL_SHADOW_SETTINGS;
        assert!(!surface_client_call(&call, &owners));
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
