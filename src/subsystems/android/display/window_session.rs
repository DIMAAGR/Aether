//! The window authority of an `IWindowSession` (AET-169 G9.9.3b.4): the
//! app windows a session adds, lays out, draws and removes, as r1
//! `WindowManagerService` keeps them.
//!
//! Decision (b) of G9.9.3b: the session shares the host service with the
//! compositor. It works on the compositor's [`WindowAuthority`] directly, and
//! its nodes (the input token and the app's composer client) come from the
//! compositor's own counter. The composition (G12) routes the session codes
//! of a [`super::window_manager`] session here and tells the activity
//! authority when a window drew its first frame.
//!
//! - `addToDisplayAsUser` (2): the base application window of the process's
//!   activity or one centered modal over its confirmed interactive frame,
//!   on display 0 and the process's user. The authority opens the
//!   window (hidden, with the app's compat factor), makes the input channel
//!   pair, keeps the server end and answers the client end with r1
//!   `ADD_FLAG_APP_VISIBLE` and the current display touch mode.
//! - `relayoutAsync` (7) updates an existing layout without returning a surface.
//! - `relayout` (6): a stopped base gets no surface. The first one reports
//!   `RELAYOUT_RES_FIRST_TIME | RELAYOUT_RES_SURFACE_CHANGED`; every one
//!   answers the frames seen through the app's inverse scale, the
//!   configurations, the surface and the insets.
//! - `finishDrawing` (10, oneway): with a post-draw transaction that changes
//!   nothing, the first one shows the window and gives it its input channel.
//! - `setOnBackInvokedCallbackInfo` (40, oneway): the window's back callback
//!   is recorded; dispatching back comes with the input path (stage D).
//! - `remove` (4): closes the window. An unknown token is ignored, as r1
//!   `removeClientToken` does.
//!
//! Errors r1 reports as negative results (`ADD_BAD_APP_TOKEN`,
//! `ADD_DUPLICATE_ADD`…) are refused with an exception here: no observed
//! case needs the result code, and its out parameters have no reference
//! capture.
mod dialog;

use super::{
    DisplayConfiguration,
    fullscreen::{Fullscreen, process_configuration, task_configuration},
    input_dispatcher::Connection,
    scene,
    window_authority::{AppWindow, WindowAuthority},
    window_parcels::{
        BackCallback, ClientWindowFrames, InputChannel, InsetsState, LayoutParams, Relayout,
        SESSION, SurfaceControl, add_to_display_reply, post_draw_transaction, scaled,
    },
};
use crate::{
    platforms::packet_stream::PacketStream,
    subsystems::android::{
        activity::{authority::App, configuration::Rect},
        binder::{
            Parcel,
            host_service::Call,
            wire::{Binder, Reader, Writer},
        },
    },
};
use std::{io, sync::Arc};

pub(super) const ADD_TO_DISPLAY_AS_USER: u32 = 2;
pub(super) const REMOVE: u32 = 4;
pub(super) const RELAYOUT: u32 = 6;
pub(super) const RELAYOUT_ASYNC: u32 = 7;
pub(super) const FINISH_DRAWING: u32 = 10;
pub(super) const GET_WINDOW_ID: u32 = 27;
pub(super) const UPDATE_REQUESTED_VISIBLE_TYPES: u32 = 32;
pub(super) const ON_RECTANGLE_ON_SCREEN_REQUESTED: u32 = 26;
pub(super) const REPORT_SYSTEM_GESTURE_EXCLUSION_CHANGED: u32 = 33;
pub(super) const SET_ON_BACK_INVOKED_CALLBACK_INFO: u32 = 40;

/// `WindowInsets.Type.statusBars` and `navigationBars`.
const SYSTEM_BARS: i32 = 3;

// r1 `WindowManagerGlobal`.
const ADD_FLAG_IN_TOUCH_MODE: i32 = 0x1;
const ADD_FLAG_APP_VISIBLE: i32 = 0x2;
const RELAYOUT_RES_FIRST_TIME: i32 = 0x1;
const RELAYOUT_RES_SURFACE_CHANGED: i32 = 0x2;
// r1 `WindowManager.LayoutParams` and `View`.
pub(super) const TYPE_BASE_APPLICATION: i32 = 1;
const FLAG_HARDWARE_ACCELERATED: i32 = 0x0100_0000;
const VISIBLE: i32 = 0;
// r1 `PixelFormat.TRANSLUCENT`: what `WindowStateAnimator` asks for a
// hardware accelerated window.
const TRANSLUCENT: i32 = -3;
const PER_USER_RANGE: u32 = 100_000;
/// Global session budget for foreground, retained bases and dialogs.
pub(crate) const MAX_WINDOWS: usize = 8;

const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_ARGUMENT: i32 = -3;
const EX_ILLEGAL_STATE: i32 = -5;
const EX_UNSUPPORTED_OPERATION: i32 = -7;

/// A process the composition started, with what its windows need: the
/// activity token as seen by this endpoint, the compat factor of
/// its `CompatibilityInfo`, its configurations (global, override and
/// merged) and the activity's window info.
pub(crate) struct Process {
    pub(crate) uid: u32,
    pub(crate) pid: u32,
    pub(crate) activity_token: Binder,
    pub(crate) factor: f32,
    pub(crate) layout: Fullscreen,
    /// The last size on screen that the activity owner heard of.
    pub(super) told: Option<([i32; 2], bool)>,
    /// This Activity had a base window at some point.
    pub(super) opened: bool,
    /// The theme of this Activity leaves the one below on screen.
    pub(super) see_through: bool,
}

/// How the Activity on top changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Switch {
    /// `see_through` leaves the one below as it is on screen.
    Over { see_through: bool },
    /// `stayed` is the way back from one that did.
    Back { stayed: bool },
}

impl Process {
    /// The area of the windows of the Activity, in pixels of the app: the
    /// size that its configuration has, or the whole display.
    fn extent(&self, display: DisplayConfiguration) -> Option<[i32; 2]> {
        let full = scene::app_extent(display, 1. / self.factor)?;
        let bounds = &self.layout.activity.window.bounds;
        let own = [bounds.right, bounds.bottom];
        let smaller = *bounds != self.layout.global.window.bounds
            && (0..2).all(|i| (1..=full[i]).contains(&own[i]));
        Some(if smaller { own } else { full })
    }

    /// A pending process cannot be admitted until the activity endpoint
    /// supplies its translated handle. Keep no references to the launch plan.
    pub(super) fn from_start(
        start: &crate::android::activity::authority::Start,
        display: DisplayConfiguration,
    ) -> io::Result<Self> {
        if !start.valid_target() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let bind = &start.bind;
        let launch = &start.launch;
        let compat = &bind.compat;
        let layout = display.initial_layout(bind.config.clone(), launch.override_config.seq)?;
        if layout.global != bind.config
            || layout.global != launch.config
            || layout.activity != launch.override_config
            || layout.window_info() != launch.window
            || scene::compat_factor(compat.application_inverted_scale)
                != Some(compat.application_scale)
            || compat.application_density_scale != compat.application_scale
            || compat.application_density_inverted_scale != compat.application_inverted_scale
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self {
            uid: start.uid,
            pid: start.pid,
            activity_token: Binder::Null,
            factor: compat.application_scale,
            layout,
            told: None,
            opened: false,
            see_through: false,
        })
    }
}

/// What the session shares with the compositor in its host service.
pub(super) struct Compositor<'s, 'a> {
    /// Borrowed from the interactive presenter's last confirmed base.
    pub(super) presented_base: Option<scene::LayerId>,
    pub(super) windows: &'s mut WindowAuthority<'a>,
    pub(super) display: DisplayConfiguration,
    /// The host service's next free node, the compositor's own counter.
    pub(super) next_node: &'s mut u64,
}

impl Compositor<'_, '_> {
    pub(super) fn node(&mut self) -> Result<u64, Refusal> {
        let node = *self.next_node;
        *self.next_node = node
            .checked_add(1)
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "no node left"))?;
        Ok(node)
    }
}

/// The session's answer, and the process whose activity window drew its
/// first frame: the composition tells the activity authority
/// (`ActivityAuthority::window_drawn`).
pub(super) struct Answer {
    pub(super) parcel: Parcel,
    pub(super) drawn: Option<u32>,
}

struct Window {
    session: u64,
    /// The app's `IWindow`, watched for its death.
    client: u32,
    uid: u32,
    pid: u32,
    title: String,
    package: String,
    flags: i32,
    format: i32,
    factor: f32,
    app: AppWindow,
    dialog: Option<scene::Dialog>,
    dialog_params: Option<Box<LayoutParams>>,
    /// The server end of the input channel.
    connection: Connection,
    /// The input channel's token.
    token: u64,
    /// The app's composer client, given with the surface.
    composer: u64,
    layout: Option<Layout>,
    shown: bool,
    /// The inactive base owns its original Activity watch until restored or removed.
    background: Option<u32>,
    /// A dialog drawn before its base was on screen. r1 orders both by
    /// layer, so it only becomes visible above the presented base.
    waiting: bool,
    /// The activity authority knows that this base is on screen.
    announced: bool,
    returning: bool,
    /// The app asked for no surface: `View.INVISIBLE` or `GONE`.
    concealed: bool,
    /// A `TYPE_BASE_APPLICATION` that asked for dialog/floating layout on its
    /// own without a parent base window underneath.
    floating: bool,
    /// It floated until another Activity covered it. Its frames go back to
    /// the app, which draws until it is stopped.
    leaves: bool,
    /// `WindowInsets.Type` of what the app wants to see.
    bars: i32,
    back: Option<BackCallback>,
}

#[derive(Clone, Copy)]
struct Layout {
    frame: Rect,
    seq: i32,
    extent: [i32; 2],
}

impl Window {
    /// A base that its app keeps hidden, as one that opens another Activity
    /// when it returns. It never draws, so nothing waits for it.
    fn yields(&self) -> bool {
        self.concealed
            && !self.shown
            && self.background.is_none()
            && (self.dialog.is_none() || self.is_floating_activity())
    }

    /// A base on top that has shown nothing yet. r1 `completePause` resumes the
    /// next Activity without waiting for a frame of the one that paused.
    fn undrawn(&self) -> bool {
        !self.shown && self.dialog.is_none() && self.background.is_none()
    }

    fn is_popup(&self) -> bool {
        !self.is_overlay()
            && self
                .dialog_params
                .as_ref()
                .is_some_and(|attrs| dialog::is_panel(attrs))
    }

    fn is_floating_activity(&self) -> bool {
        self.dialog.is_some()
            && self
                .dialog_params
                .as_ref()
                .is_some_and(|attrs| attrs.kind == TYPE_BASE_APPLICATION)
    }

    fn is_overlay(&self) -> bool {
        self.dialog.is_some_and(|dialog| dialog.overlay.is_some())
    }

    fn is_subwindow_overlay(&self) -> bool {
        self.dialog_params.as_deref().is_some_and(dialog::is_overlay)
    }

    fn is_inert_app(&self) -> bool {
        self.dialog_params
            .as_deref()
            .is_some_and(dialog::is_inert_app)
    }

    fn dialog_parent_frame(&self) -> Option<Rect> {
        let layout = self.layout?;
        (self.shown
            && self.background.is_none()
            && self.dialog.is_none()
            && layout.frame == whole(layout.extent))
        .then_some(layout.frame)
    }

    fn renew_surface(&mut self, compositor: &mut Compositor<'_, '_>) -> Result<(), Refusal> {
        let composer = compositor.node()?;
        let windows = &mut compositor.windows;
        let app = windows
            .open_app_window(
                &self.title,
                self.dialog_params
                    .as_ref()
                    .map_or(TYPE_BASE_APPLICATION, |attrs| attrs.kind),
                self.uid,
                self.pid,
                self.factor,
                compositor.display,
            )
            .map_err(|err| refused(EX_ILLEGAL_STATE, format!("returning window: {err:?}")))?;
        if !windows.connect(composer, self.pid, self.uid) {
            windows.close_app_window(app);
            return Err(refused(EX_ILLEGAL_STATE, "returning composer"));
        }
        windows.close_app_window(self.app);
        windows.disconnect(self.composer);
        self.app = app;
        self.composer = composer;
        Ok(())
    }

    fn show(&self, extent: [i32; 2], compositor: &mut Compositor<'_, '_>) -> Result<(), Refusal> {
        let sink = scene::InputSink {
            uid: self.uid,
            pid: self.pid,
            name: self.name(),
            config: 0,
            scale: 1. / self.factor,
            endpoint: scene::Endpoint::Channel(scene::Channel {
                flags: self.flags,
                extent,
                panel: self.dialog.is_some(),
                dialog: self.dialog,
                home_application: false,
                managed_popup: None,
                package: self.package.clone(),
                occlusion: 0,
                // No WindowInfo listener holds handles in this regime: the
                // dispatcher is in the same host service.
                handles: [0; 3],
                application: self.title.clone(),
                crop: self.app.container,
            }),
        };
        compositor
            .windows
            .show_app_window(self.app, sink, compositor.display)
            .map_err(|error| refused(EX_ILLEGAL_STATE, format!("show: {error:?}")))?;
        Ok(())
    }

    // The presenter requests top-left Canvas sizes inside the original
    // app bounds. No change of origin, display, compatibility scale or focus.
    fn frame_extent(
        &self,
        params: Option<&LayoutParams>,
        requested: [i32; 2],
        bounds: [i32; 2],
        full: [i32; 2],
    ) -> Result<[i32; 2], Refusal> {
        let Some(attrs) = params else {
            return Ok(self.layout.map_or(bounds, |layout| layout.extent));
        };
        // r1 WindowLayout: MATCH_PARENT fills the bounds of the task, which
        // are the ones that the Activity has in its configuration.
        if [attrs.width, attrs.height] == [-1, -1] {
            return Ok(bounds);
        }
        const TOP_LEFT: i32 = 0x30 | 0x03;
        const FLAG_SCALED: i32 = 0x4000;
        // A returning window keeps the size it had when it was covered.
        if (self.layout.is_none() && !self.returning)
            || attrs.gravity != TOP_LEFT
            || attrs.x != 0
            || attrs.y != 0
            || attrs.horizontal_margin != 0.
            || attrs.vertical_margin != 0.
            || attrs.flags & FLAG_SCALED != 0
            || [attrs.width, attrs.height] != requested
            || !requested
                .into_iter()
                .zip(full)
                .all(|(length, limit)| (1..=limit).contains(&length))
        {
            // Only numeric policy inputs, as in `add`.
            return Err(refused(
                EX_UNSUPPORTED_OPERATION,
                format!(
                    "unsupported window bounds: size={}x{} at {},{} gravity={:#x} flags={:#x} requested={requested:?} limit={full:?} first={}",
                    attrs.width,
                    attrs.height,
                    attrs.x,
                    attrs.y,
                    attrs.gravity,
                    attrs.flags,
                    self.layout.is_none(),
                ),
            ));
        }
        Ok(requested)
    }

    /// r1 `WindowState` names: the identity hash, then the title.
    fn name(&self) -> String {
        format!("{:x} {}", self.token, self.title)
    }
}

pub(super) struct Refusal {
    exception: i32,
    reason: String,
}

fn refused(exception: i32, reason: impl Into<String>) -> Refusal {
    Refusal {
        exception,
        reason: reason.into(),
    }
}

fn malformed(error: io::Error) -> Refusal {
    if error.kind() == io::ErrorKind::Unsupported {
        refused(EX_UNSUPPORTED_OPERATION, "unsupported parcel content")
    } else {
        refused(EX_BAD_PARCELABLE, "malformed request")
    }
}

fn finish(request: &Reader<'_>) -> Result<(), Refusal> {
    if request.is_empty() {
        Ok(())
    } else {
        Err(malformed(io::ErrorKind::InvalidData.into()))
    }
}

fn client(request: &mut Reader<'_>) -> Result<u32, Refusal> {
    match request.binder().map_err(malformed)? {
        Binder::Handle(handle) => Ok(handle),
        _ => Err(refused(EX_ILLEGAL_ARGUMENT, "window is not the app's")),
    }
}

fn layout_params(request: &mut Reader<'_>) -> Result<Option<LayoutParams>, Refusal> {
    match request.i32().map_err(malformed)? {
        0 => Ok(None),
        1 => LayoutParams::read(request).map(Some).map_err(malformed),
        _ => Err(malformed(io::ErrorKind::InvalidData.into())),
    }
}

fn whole(extent: [i32; 2]) -> Rect {
    Rect {
        left: 0,
        top: 0,
        right: extent[0],
        bottom: extent[1],
    }
}

pub(super) struct WindowSessions<'a, A: App> {
    app: &'a A,
    processes: Vec<Process>,
    windows: Vec<Window>,
    vacant: Vec<Vacant>,
    in_touch_mode: bool,
}

/// The place of a covered Activity that removed its window. It may add
/// another one while covered, when it recreates itself, and that one stays
/// hidden until the Activity returns.
struct Vacant {
    token: u32,
    session: u64,
    owner: (u32, u32),
    /// The window that covers it.
    above: u32,
}

impl<'a, A: App> WindowSessions<'a, A> {
    pub(super) fn new(app: &'a A) -> Self {
        Self {
            app,
            processes: Vec::new(),
            windows: Vec::new(),
            vacant: Vec::new(),
            // Initial state of the admitted display (r1 add reply 54).
            in_touch_mode: true,
        }
    }

    /// Only the composition admits a process. A handle belongs to this
    /// endpoint and must be kept alive independently of the request parcel.
    pub(super) fn admit(&mut self, process: Process) -> io::Result<()> {
        if process.pid == 0
            || matches!(
                process.activity_token,
                Binder::Null | Binder::Local(0) | Binder::Handle(0)
            )
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if self
            .processes
            .iter()
            .any(|p| p.pid == process.pid || p.activity_token == process.activity_token)
        {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if let Binder::Handle(handle) = process.activity_token {
            if self.owns_handle(handle) {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            self.app.watch(handle)?;
        }
        self.processes.push(process);
        Ok(())
    }

    /// One fullscreen Activity per process. Never reassign a live input
    /// channel or a surface. A replacement cannot borrow a client handle.
    pub(super) fn replace_activity(&mut self, previous: u32, next: u32) -> io::Result<()> {
        if next == 0 || self.owns_handle(next) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let process = self
            .processes
            .iter_mut()
            .find(|p| p.activity_token == Binder::Handle(previous))
            .ok_or(io::ErrorKind::PermissionDenied)?;
        if self
            .windows
            .iter()
            .any(|w| (w.uid, w.pid) == (process.uid, process.pid))
        {
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        self.app.watch(next)?;
        if let Err(error) = self.app.forget(previous, false) {
            self.app.forget(next, false)?;
            return Err(error);
        }
        process.activity_token = Binder::Handle(next);
        process.opened = false;
        Ok(())
    }

    /// The next relayout reports the new configurations. Windows, channels
    /// and surfaces stay as they are until the client replaces them.
    pub(super) fn change_language(
        &mut self,
        activity: u32,
        locales: String,
        direction: i32,
        [global, sequence]: [i32; 2],
    ) -> io::Result<()> {
        use crate::android::activity::configuration::LAYOUT_DIRECTION;
        let process = self
            .processes
            .iter_mut()
            .find(|p| p.activity_token == Binder::Handle(activity))
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let layout = &mut process.layout;
        if direction & !LAYOUT_DIRECTION != 0
            || global <= layout.global.seq
            || sequence <= layout.activity.seq
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        for (config, seq) in [
            (&mut layout.global, global),
            (&mut layout.activity, sequence),
        ] {
            config.locales.clone_from(&locales);
            config.screen_layout = (config.screen_layout & !LAYOUT_DIRECTION) | direction;
            config.seq = seq;
        }
        Ok(())
    }

    /// The next relayout reports the configuration of an Activity that has
    /// this size. The windows already have it.
    pub(super) fn change_size(
        &mut self,
        activity: u32,
        size: [i32; 2],
        sequence: i32,
        half: bool,
    ) -> io::Result<()> {
        let process = self
            .processes
            .iter_mut()
            .find(|p| p.activity_token == Binder::Handle(activity))
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let layout = &mut process.layout;
        let display = layout.global.window.bounds;
        if sequence <= layout.activity.seq || size[0] > display.right || size[1] > display.bottom {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        layout.activity = task_configuration(&layout.global, size, sequence, half)?;
        Ok(())
    }

    /// The Activity whose base window is on screen with a size that nobody
    /// told its owner yet.
    pub(super) fn immersive(&self, layer: scene::LayerId) -> bool {
        (self.windows.iter()).any(|w| w.app.surface == layer && w.bars & SYSTEM_BARS != SYSTEM_BARS)
    }

    pub(super) fn sized(&mut self, layer: scene::LayerId, size: [i32; 2], half: bool) -> Option<(u32, u32)> {
        let window = self.windows.iter().find(|w| {
            w.app.surface == layer
                && w.shown
                && w.dialog.is_none()
                && !w.floating
                && w.background.is_none()
        })?;
        if window.layout?.extent != size {
            return None;
        }
        let owner = (window.uid, window.pid);
        let process = (self.processes.iter_mut()).find(|p| (p.uid, p.pid) == owner)?;
        let bounds = process.layout.activity.window.bounds;
        if process.told.unwrap_or(([bounds.right, bounds.bottom], false)) == (size, half) {
            return None;
        }
        process.told = Some((size, half));
        match process.activity_token {
            Binder::Handle(token) => Some((token, owner.1)),
            _ => None,
        }
    }

    /// Whether the base that just went away belongs to a live process that
    /// has no other. `Activity.recreate` removes it before adding the next.
    pub(super) fn replacing_base(&self) -> bool {
        self.processes.iter().any(|p| {
            !self.windows.iter().any(|w| {
                (w.uid, w.pid) == (p.uid, p.pid) && w.background.is_none() && w.dialog.is_none()
            })
        })
    }

    /// Base windows are appended in launch order and removed without swapping.
    /// Never rebind a channel or a layer to another token.
    pub(super) fn switch_activity(
        &mut self,
        previous: u32,
        next: u32,
        change: Switch,
        compositor: &mut Compositor<'_, '_>,
    ) -> io::Result<()> {
        use io::ErrorKind::{PermissionDenied, ResourceBusy};
        let returning = matches!(change, Switch::Back { .. });
        if next == 0 || next == previous || (!returning && self.owns_handle(next)) {
            return Err(PermissionDenied.into());
        }
        let process = self
            .processes
            .iter_mut()
            .find(|p| p.activity_token == Binder::Handle(previous))
            .ok_or(PermissionDenied)?;
        let owner = (process.pid, process.uid);
        // One that leaves the Activity below on screen is not a base window.
        let floating = self.windows.iter().rposition(|w| {
            (w.pid, w.uid) == owner && w.background.is_none() && w.is_floating_activity()
        });
        if let Some(at) = floating.filter(|_| !returning) {
            return self.cover_floating(at, previous, next, compositor);
        }
        if change == (Switch::Back { stayed: true }) {
            return self.leave_floating(owner, previous, next, compositor);
        }
        let bases: Vec<usize> = (0..self.windows.len())
            .rev()
            .filter(|&at| {
                let window = &self.windows[at];
                (window.pid, window.uid) == owner && window.dialog.is_none()
            })
            .collect();
        // One that finishes in `onCreate` never adds a window. Nothing of it is
        // on screen, so only the owner changes.
        if !process.opened
            && (bases.first()).is_some_and(|&at| self.windows[at].background.is_some())
        {
            if returning {
                let parent = bases[0];
                let window = &self.windows[parent];
                if window.background != Some(next) || window.connection.broken() {
                    return Err(PermissionDenied.into());
                }
                self.app.forget(previous, false)?;
                process.activity_token = Binder::Handle(next);
                process.see_through = change == Switch::Over { see_through: true };
                process.opened = true;
                self.uncover(parent, next);
            } else {
                self.app.watch(next)?;
                if let Err(error) = self.app.forget(previous, false) {
                    self.app.forget(next, false)?;
                    return Err(error);
                }
                process.activity_token = Binder::Handle(next);
                process.see_through = change == Switch::Over { see_through: true };
            }
            return Ok(());
        }
        let &source = bases.first().ok_or(ResourceBusy)?;
        let session = self.windows[source].session;
        let target = if returning {
            let &parent = bases.get(1).ok_or(ResourceBusy)?;
            let window = &self.windows[parent];
            if window.background != Some(next)
                || window.session != session
                || window.connection.broken()
            {
                return Err(PermissionDenied.into());
            }
            Some(parent)
        } else {
            None
        };
        let below = &bases[1..];
        if below
            .iter()
            .any(|&at| self.windows[at].background.is_none() || self.windows[at].session != session)
            || self.windows[source].background.is_some()
        {
            self.windows[source].announced = false;
            return Err(ResourceBusy.into());
        }
        let (layer, app) = (self.windows[source].app.surface, self.windows[source].app);
        // r1 keeps the dialogs of a covered Activity and hides them with it.
        // The presenter withdraws the modal first, so the caller asks again.
        let belongs = |w: &Window, base| {
            !w.is_overlay() && w.dialog.is_some_and(|dialog| dialog.base == base)
        };
        let covers =
            |w: &Window| (w.pid, w.uid) == owner && w.background.is_none() && belongs(w, layer);
        if self.windows[source].undrawn() {
            // Nothing of it is on screen or has the focus.
            if !returning {
                self.app.watch(next)?;
            }
            for window in self.windows.iter_mut().filter(|w| covers(w)) {
                window.background = Some(previous);
                window.waiting = false;
            }
            self.windows[source].background = Some(previous);
            process.activity_token = Binder::Handle(next);
            process.see_through = change == Switch::Over { see_through: true };
            process.opened = returning;
            if let Some(parent) = target {
                self.uncover(parent, next);
            }
            return Ok(());
        }
        let see_through = change == Switch::Over { see_through: true };
        if self.windows.iter().any(covers) {
            for window in self.windows.iter_mut().filter(|w| covers(w)) {
                if window.shown {
                    (compositor.windows).hide_base(window.app, compositor.display)?;
                    window.connection.focus(false)?;
                }
                window.background = Some(previous);
            }
            // The base holds the focus of the scene until it is covered. Its
            // Activity is paused, so the app is not told.
            (compositor.windows).focus_app_window(app, || Ok(()))?;
        }
        if compositor.presented_base != Some(layer)
            || compositor.windows.scene().latched != Some(layer)
            || !compositor
                .windows
                .scene()
                .windows
                .iter()
                .any(|w| w.layer == layer && compositor.windows.permits_input(w))
        {
            // The owner may be waiting to cover it. Report it once more.
            self.windows[source].announced = false;
            return Err(ResourceBusy.into());
        }
        if !returning {
            self.app.watch(next)?;
        }
        let switch = if see_through {
            Ok(())
        } else {
            compositor.windows.hide_base(app, compositor.display)
        };
        if let Err(e) = switch {
            if !returning {
                self.app.forget(next, false)?;
            }
            return Err(e);
        }
        // After scene commit the watches must follow the committed owners,
        // including on a channel failure. No grant survives a failed focus send.
        self.windows[source].background = Some(previous);
        process.activity_token = Binder::Handle(next);
        process.see_through = change == Switch::Over { see_through: true };
        process.opened = returning;
        if let Some(parent) = target {
            self.uncover(parent, next);
        }
        self.windows[source].connection.focus(false)
    }

    /// Another Activity covers a floating one. The two below it leave the
    /// screen, and it waits like any base: when it comes back it has the
    /// window for itself, without the one below.
    fn cover_floating(
        &mut self,
        at: usize,
        previous: u32,
        next: u32,
        compositor: &mut Compositor<'_, '_>,
    ) -> io::Result<()> {
        let window = &mut self.windows[at];
        let owner = (window.pid, window.uid);
        let under = window.dialog.map(|dialog| dialog.base);
        let layer = window.app.surface;
        if window.shown && compositor.presented_base != under {
            // The base is what the host changes, and it has to be alone there.
            // Like a dialog, this one goes first and the owner asks again.
            window.announced = false;
            window.leaves = true;
            let hidden = |scene: &scene::Scene, layer| {
                !scene.windows.iter().any(|w| w.layer == layer && !w.hidden)
            };
            if !hidden(compositor.windows.scene(), layer) {
                for window in &self.windows {
                    if (window.pid, window.uid) == owner
                        && window.background.is_none()
                        && window.shown
                        && !hidden(compositor.windows.scene(), window.app.surface)
                    {
                        (compositor.windows).hide_base(window.app, compositor.display)?;
                    }
                }
                self.windows[at].connection.focus(false)?;
            }
            return Err(io::ErrorKind::ResourceBusy.into());
        }
        self.app.watch(next)?;
        let mut hidden = Ok(());
        for window in &mut self.windows {
            let below = Some(window.app.surface) == under;
            let on_top = window.background.is_none() && !window.is_overlay();
            if (window.pid, window.uid) != owner || !(below || on_top) {
                continue;
            }
            if window.shown && hidden.is_ok() {
                hidden = (compositor.windows).hide_base(window.app, compositor.display);
            }
        }
        if let Err(error) = hidden {
            self.app.forget(next, false)?;
            return Err(error);
        }
        let floating = self.windows[at].client;
        for window in &mut self.windows {
            if (window.pid, window.uid) != owner
                || window.background.is_some()
                || window.is_overlay()
            {
                continue;
            }
            window.background = Some(previous);
            window.waiting = false;
            if window.client == floating {
                window.leaves = true;
                window.dialog = None;
                window.dialog_params = None;
            }
        }
        if let Some(process) = (self.processes.iter_mut()).find(|p| (p.pid, p.uid) == owner) {
            process.activity_token = Binder::Handle(next);
            process.opened = false;
            // The one that would show below it is this one, which has no
            // base of its own.
            process.see_through = false;
        }
        let window = &mut self.windows[at];
        if window.shown { window.connection.focus(false) } else { Ok(()) }
    }

    /// The floating Activity on top leaves, or never had a window, and the one
    /// that stayed on screen below it takes the input again.
    fn leave_floating(
        &mut self,
        owner: (u32, u32),
        previous: u32,
        next: u32,
        compositor: &mut Compositor<'_, '_>,
    ) -> io::Result<()> {
        let ours = |w: &Window| (w.pid, w.uid) == owner;
        let parent = (self.windows.iter())
            .rposition(|w| ours(w) && w.dialog.is_none())
            .filter(|&at| {
                let window = &self.windows[at];
                window.shown && window.background == Some(next) && !window.connection.broken()
            })
            .ok_or(io::ErrorKind::PermissionDenied)?;
        for window in self.windows.iter_mut().filter(|w| ours(w)) {
            if window.background.is_none() {
                // Its Activity still removes it. Until then it draws unseen.
                if window.shown {
                    (compositor.windows).hide_base(window.app, compositor.display)?;
                    window.connection.focus(false)?;
                }
                window.background = Some(previous);
                window.waiting = false;
            }
        }
        self.app.forget(previous, false)?;
        let base = self.windows[parent].app.surface;
        for window in self.windows.iter_mut().filter(|w| {
            ours(w)
                && w.background == Some(next)
                && (w.app.surface == base || w.dialog.is_some_and(|d| d.base == base))
        }) {
            window.background = None;
            window.announced = false;
            if window.shown {
                (compositor.windows).show_base(window.app, compositor.display)?;
            }
        }
        if let Some(process) = (self.processes.iter_mut()).find(|p| (p.pid, p.uid) == owner) {
            process.activity_token = Binder::Handle(next);
            process.opened = true;
            process.see_through = false;
        }
        let holder = self.holder(base).unwrap_or(parent);
        let window = &mut self.windows[holder];
        let scene = compositor.windows.scene();
        if (scene.windows.iter())
            .any(|w| w.layer == window.app.surface && compositor.windows.permits_input(w))
        {
            // The one above never took the focus of the scene.
            return window.connection.focus(true);
        }
        (compositor.windows).focus_app_window(window.app, || window.connection.focus(true))
    }

    /// The covered base and its dialogs belong to the Activity on top again.
    fn uncover(&mut self, parent: usize, activity: u32) {
        let base = self.windows[parent].app.surface;
        for (at, window) in self.windows.iter_mut().enumerate() {
            let belongs = !window.is_overlay()
                && window.background == Some(activity)
                && window.dialog.is_some_and(|dialog| dialog.base == base);
            if at != parent && !belongs {
                continue;
            }
            window.background = None;
            // ViewRootImpl.setWindowStopped destroys its surface. Keep
            // polling the same channel, and renew the producer on relayout.
            window.layout = None;
            window.returning = true;
            window.leaves = false;
            window.concealed = false;
            window.shown = false;
            window.waiting = false;
            window.announced = false;
        }
    }

    pub(super) fn in_touch_mode(&self) -> bool {
        self.in_touch_mode
    }

    pub(super) fn set_touch_mode(
        &mut self,
        authority: &WindowAuthority<'_>,
        uid: u32,
        pid: u32,
        enabled: bool,
    ) -> io::Result<()> {
        if enabled == self.in_touch_mode {
            return Ok(());
        }
        // The direct profile has no privileged caller or secondary display.
        // r1 WMS leaves the mode unchanged if the dispatcher denies focus.
        let Some(target) = authority
            .scene()
            .windows
            .iter()
            .find(|w| (w.sink.uid, w.sink.pid) == (uid, pid) && authority.permits_input(w))
        else {
            return Ok(());
        };
        self.target_connection(target)?.touch_mode(enabled)?;
        self.in_touch_mode = enabled;
        // `InputDispatcher.dispatchTouchModeChangeLocked` tells every window
        // of the display, so one under a dialog does not keep the old mode.
        // A covered Activity has no surface there, and hears nothing.
        let layer = target.layer;
        for window in &mut self.windows {
            if window.shown
                && window.background.is_none()
                && window.app.surface != layer
                && !window.connection.broken()
                && let Err(error) = window.connection.touch_mode(enabled)
            {
                eprintln!("window-session: touch mode not told: {error}");
            }
        }
        Ok(())
    }

    /// A window losing focus can still owe a finished or timeline message.
    /// Poll both channels without granting either one input authority.
    pub(super) fn shown_connections(&mut self) -> impl Iterator<Item = &mut Connection> {
        self.windows
            .iter_mut()
            .filter(|w| w.shown || w.returning)
            .map(|w| &mut w.connection)
    }

    pub(super) fn target_connection(
        &mut self,
        target: &scene::InputWindow,
    ) -> io::Result<&mut Connection> {
        let sink = &target.sink;
        let channel = sink
            .endpoint
            .channel()
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let window = self
            .windows
            .iter_mut()
            .find(|w| w.shown && w.background.is_none() && w.app.surface == target.layer)
            .ok_or(io::ErrorKind::PermissionDenied)?;
        if window.dialog != channel.dialog
            || window.app.container != channel.crop
            || window
                .layout
                .is_none_or(|layout| layout.extent != channel.extent)
            || window.pid != sink.pid
            || window.uid != sink.uid
            || window.package != channel.package
            || channel.handles != [0; 3]
            || channel.panel != window.dialog.is_some()
            || window.connection.broken()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(&mut window.connection)
    }

    pub(super) fn owns_handle(&self, handle: u32) -> bool {
        self.processes
            .iter()
            .any(|p| p.activity_token == Binder::Handle(handle))
            || self
                .windows
                .iter()
                .any(|w| w.client == handle || w.background == Some(handle))
            || self.vacant.iter().any(|place| place.token == handle)
    }

    pub(super) fn revoke_process(&mut self, uid: u32, pid: u32, cookie: u64) {
        let Some(index) = self
            .processes
            .iter()
            .position(|p| (p.uid, p.pid) == (uid, pid))
        else {
            return;
        };
        if let Binder::Handle(handle) = self.processes.swap_remove(index).activity_token
            && let Err(error) = self.app.forget(handle, u64::from(handle) == cookie)
        {
            eprintln!("window-session: release activity token failed: {error}");
        }
    }

    // The local compositor admits RGBX bases and RGBA overlays only.
    // A producer cannot use setOpaque to change either composition path.
    pub(super) fn opacity(&self, id: scene::LayerId, uid: u32, pid: u32) -> Option<bool> {
        self.windows
            .iter()
            .find(|w| {
                w.app.surface == id
                    && w.uid == uid
                    && w.pid == pid
                    && w.layout.is_some()
                    && w.background.is_none()
            })
            .map(|w| w.dialog.is_none())
    }

    pub(super) fn process(&self, uid: u32, pid: u32) -> Option<&Process> {
        self.processes
            .iter()
            .find(|process| (process.uid, process.pid) == (uid, pid))
    }

    /// Whether an open window has the focus of the keyboard.
    pub(super) fn focused(&self, session: u64, client: u32) -> Option<bool> {
        self.windows
            .iter()
            .find(|window| (window.session, window.client) == (session, client))
            .map(|window| window.connection.focused())
    }

    fn window(&mut self, session: u64, client: u32) -> Option<&mut Window> {
        self.windows
            .iter_mut()
            .find(|window| (window.session, window.client) == (session, client))
    }

    /// The manager resolved the owner of call.node. context_transport
    /// supplies pid zero only for one-way calls. Keep the owner's pid for
    /// the actual window operations, including the drawn notification.
    pub(super) fn answer(
        &mut self,
        owner: (u32, u32),
        call: &Call<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Answer {
        let session = call.node;
        let one_way = matches!(
            call.code,
            FINISH_DRAWING
                | SET_ON_BACK_INVOKED_CALLBACK_INFO
                | RELAYOUT_ASYNC
                | UPDATE_REQUESTED_VISIBLE_TYPES
                | ON_RECTANGLE_ON_SCREEN_REQUESTED
                | REPORT_SYSTEM_GESTURE_EXCLUSION_CHANGED
        );
        let expected_pid = if one_way { 0 } else { owner.1 };
        let result = if owner.1 == 0 || call.uid != owner.0 || call.pid != expected_pid {
            Err(refused(EX_SECURITY, "not the session's process"))
        } else {
            self.dispatch(session, owner, call, compositor)
        };
        result.unwrap_or_else(|Refusal { exception, reason }| {
            eprintln!(
                "window-session: unanswered node={session} code={} uid={} exception={exception} reason={reason:?}",
                call.code, call.uid
            );
            let mut reply = Writer::default();
            reply.i32(exception).string(&reason).i32(0);
            Answer {
                parcel: Parcel::new(reply.bytes, Vec::new()),
                drawn: None,
            }
        })
    }

    fn dispatch(
        &mut self,
        session: u64,
        owner: (u32, u32),
        call: &Call<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Answer, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request
            .interface(SESSION)
            .map_err(|_| refused(EX_SECURITY, "interface"))?;
        let mut drawn = None;
        let parcel = match call.code {
            ADD_TO_DISPLAY_AS_USER => self.add(session, owner, &mut request, compositor)?,
            RELAYOUT | RELAYOUT_ASYNC => self.relayout(
                session,
                &mut request,
                compositor,
                call.code == RELAYOUT_ASYNC,
            )?,
            FINISH_DRAWING => {
                drawn = self.finish_drawing(session, &mut request, compositor)?;
                Parcel::new(Vec::new(), Vec::new())
            }
            // No system bar is drawn over a window. A player hides them.
            UPDATE_REQUESTED_VISIBLE_TYPES => {
                let client = client(&mut request)?;
                let bars = request.i32().map_err(malformed)?;
                finish(&request)?;
                match self.window(session, client) {
                    Some(window) => window.bars = bars,
                    // r1 ignores one that is not there yet.
                    None => eprintln!("window-session: bars of an unknown window"),
                }
                Parcel::new(Vec::new(), Vec::new())
            }
            // r1 only tells the magnification of accessibility, which the
            // session does not have.
            ON_RECTANGLE_ON_SCREEN_REQUESTED => {
                client(&mut request)?;
                if request.i32().map_err(malformed)? != 0 {
                    for _ in 0..4 {
                        request.i32().map_err(malformed)?;
                    }
                }
                finish(&request)?;
                Parcel::new(Vec::new(), Vec::new())
            }
            // The Mac has no gesture on the edges of a window to give way to
            // these areas.
            REPORT_SYSTEM_GESTURE_EXCLUSION_CHANGED => {
                client(&mut request)?;
                for _ in 0..request.i32().map_err(malformed)?.max(0) {
                    if request.i32().map_err(malformed)? != 0 {
                        for _ in 0..4 {
                            request.i32().map_err(malformed)?;
                        }
                    }
                }
                finish(&request)?;
                Parcel::new(Vec::new(), Vec::new())
            }
            SET_ON_BACK_INVOKED_CALLBACK_INFO => {
                let client = client(&mut request)?;
                let back = BackCallback::read(&mut request).map_err(malformed)?;
                finish(&request)?;
                let window = self
                    .window(session, client)
                    .ok_or_else(|| refused(EX_ILLEGAL_ARGUMENT, "unknown window"))?;
                window.back = back;
                Parcel::new(Vec::new(), Vec::new())
            }
            REMOVE => {
                let client = client(&mut request)?;
                finish(&request)?;
                if let Some(at) = self
                    .windows
                    .iter()
                    .position(|window| (window.session, window.client) == (session, client))
                {
                    let mut window = self.windows.remove(at);
                    // Only the dialog on top hands the focus over. A dialog-themed
                    // Activity leaves its covered parent paused until POP_ACTIVITY.
                    let restore = if window.is_floating_activity() {
                        None
                    } else {
                        window.dialog.filter(|dialog| {
                            window.shown
                                && !window.is_overlay()
                                && self.holder(dialog.base).is_none_or(|next| next < at)
                        })
                    };
                    let mut parents = vec![window.app.surface];
                    while let Some(i) = self
                        .windows
                        .iter()
                        .position(|w| w.dialog.is_some_and(|d| parents.contains(&d.base)))
                    {
                        let child = self.windows.remove(i);
                        parents.push(child.app.surface);
                        self.close(child, compositor.windows, false);
                    }
                    self.vacate(&mut window, at);
                    self.close(window, compositor.windows, false);
                    self.sweep_vacant();
                    if let Some(dialog) = restore {
                        self.focus_holder(dialog.base, compositor)?;
                    }
                }
                Parcel::new(0i32.to_le_bytes().to_vec(), Vec::new())
            }
            code => return Err(refused(EX_UNSUPPORTED_OPERATION, format!("code {code}"))),
        };
        Ok(Answer { parcel, drawn })
    }

    /// Keep the place of a covered base, and with it the watch of its token.
    fn vacate(&mut self, window: &mut Window, at: usize) {
        let owner = (window.uid, window.pid);
        let above = self.windows[at..]
            .iter()
            .find(|w| (w.uid, w.pid) == owner && w.dialog.is_none());
        if window.dialog.is_none()
            && self.vacant.len() < MAX_WINDOWS
            && let Some(above) = above.map(|w| w.client)
            && let Some(token) = window.background.take()
        {
            self.vacant.push(Vacant {
                token,
                session: window.session,
                owner,
                above,
            });
        }
    }

    /// Release the places that no longer have a window above them.
    fn sweep_vacant(&mut self) {
        let windows = &self.windows;
        let (kept, gone) = std::mem::take(&mut self.vacant)
            .into_iter()
            .partition(|place| windows.iter().any(|w| w.client == place.above));
        self.vacant = kept;
        for place in gone {
            if let Err(error) = self.app.forget(place.token, false) {
                eprintln!("window-session: release inactive token failed: {error}");
            }
        }
    }

    fn add(
        &mut self,
        session: u64,
        (uid, pid): (u32, u32),
        request: &mut Reader<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Parcel, Refusal> {
        let client = client(request)?;
        let params = layout_params(request)?
            .ok_or_else(|| refused(EX_ILLEGAL_ARGUMENT, "no layout parameters"))?;
        let [_visibility, display, user, bars, scales] = [(); 5].map(|()| request.i32());
        finish(request)?;
        let (display, user, scales) = (
            display.map_err(malformed)?,
            user.map_err(malformed)?,
            scales.map_err(malformed)?,
        );
        let process = self
            .process(uid, pid)
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "process not started by the composition"))?;
        if display != 0 || user as u32 != uid / PER_USER_RANGE || scales != 1 {
            return Err(refused(EX_ILLEGAL_ARGUMENT, "display, user or out array"));
        }
        let overlay = dialog::is_overlay(&params);
        let attached = dialog::is_panel(&params);
        let place = (self.vacant.iter()).position(|place| {
            !attached
                && params.kind == TYPE_BASE_APPLICATION
                && params.token == Binder::Handle(place.token)
                && (place.session, place.owner) == (session, (uid, pid))
        });
        // r1 refuses a sub-window as the parent of another.
        let of_window = params.kind == dialog::TYPE_APPLICATION_ATTACHED_DIALOG;
        let owned = of_window
            && self.windows.iter().any(|w| {
                params.token == Binder::Handle(w.client)
                    && (w.session, w.uid, w.pid) == (session, uid, pid)
                    && w.shown
                    && w.background.is_none()
                    && (w.dialog_params.as_ref())
                        .is_none_or(|attrs| attrs.kind == dialog::TYPE_APPLICATION)
            });
        if (!attached
            && place.is_none()
            && !owned
            && (of_window || params.token != process.activity_token))
            || self.windows.iter().any(|w| w.background == Some(client))
            || self
                .processes
                .iter()
                .any(|p| p.activity_token == Binder::Handle(client))
        {
            return Err(refused(EX_ILLEGAL_ARGUMENT, "bad app token"));
        }
        // An Activity can show a dialog from onCreate or onResume, before its
        // own window is added, laid out or on screen. A menu item can show
        // one before its own popup is dismissed.
        let early = (!attached
            && params.kind != TYPE_BASE_APPLICATION
            && params
                .package_name
                .as_deref()
                .is_some_and(|name| !name.is_empty())
            && dialog::supported(&params))
        .then(|| {
            let base = self.windows.iter().find(|w| {
                (w.session, w.uid, w.pid) == (session, uid, pid)
                    && w.background.is_none()
                    && w.dialog.is_none()
            });
            if base.is_some_and(|w| {
                params.package_name.as_deref() != Some(&w.package)
                    || self.ready(w.app.surface, compositor)
            }) {
                return None;
            }
            let full = match base.filter(|w| w.shown) {
                Some(base) => base.dialog_parent_frame()?,
                None => whole(process.extent(compositor.display)?),
            };
            let geometry = dialog::geometry(
                &params,
                compositor.display,
                process.factor,
                Some(full),
                None,
            )?;
            Some((geometry, base.map(|w| w.app.surface)))
        })
        .flatten();
        let dialog = self
            .windows
            .iter()
            .find(|w| {
                !overlay
                    && (w.session, w.uid, w.pid) == (session, uid, pid)
                    && w.shown
                    && w.background.is_none()
                    && w.dialog.is_none()
                    && params.package_name.as_deref() == Some(&w.package)
                    && !w.package.is_empty()
                    && self.ready(w.app.surface, compositor)
            })
            .and_then(|base| {
                let parent = base.dialog_parent_frame()?;
                if !dialog::supported(&params) {
                    return None;
                }
                if attached && params.token != Binder::Handle(base.client) {
                    // A menu of a dialog, placed from the frame of its owner.
                    let owner = self.windows.iter().find(|w| {
                        params.token == Binder::Handle(w.client)
                            && w.shown
                            && !w.is_overlay()
                            && w.dialog.is_some_and(|d| d.base == base.app.surface)
                    })?;
                    let frame = owner.layout?.frame;
                    let geometry = dialog::menu_geometry(
                        &params,
                        compositor.display,
                        process.factor,
                        frame,
                        None,
                    )?;
                    return Some((geometry.projection(base.app.surface), frame));
                }
                let geometry = dialog::geometry(
                    &params,
                    compositor.display,
                    process.factor,
                    Some(parent),
                    None,
                )?;
                Some((geometry.projection(base.app.surface), parent))
            })
            .or_else(|| {
                let parent = self.windows.iter().find(|w| {
                    // r1 `addWindow` asks for a parent, not for one that has
                    // already drawn: the Activity may be new after a resize.
                    overlay
                        && params.token == Binder::Handle(w.client)
                        && (w.session, w.uid, w.pid) == (session, uid, pid)
                        && w.background.is_none()
                        && !w.is_overlay()
                        && params.package_name.as_deref() == Some(&w.package)
                        && !w.package.is_empty()
                })?;
                let frame = match parent.layout {
                    Some(layout) => layout.frame,
                    None => whole(process.extent(compositor.display)?),
                };
                if !dialog::supported(&params) {
                    return None;
                }
                let geometry = dialog::overlay_geometry(
                    &params,
                    compositor.display,
                    process.factor,
                    frame,
                    None,
                )?;
                Some((geometry.projection(parent.app.surface), frame))
            });
        if params.kind != TYPE_BASE_APPLICATION && dialog.is_none() && early.is_none() {
            // Only numeric policy inputs. Never echo a window title, app
            // package, Binder handle or another session's window state.
            return Err(refused(
                EX_UNSUPPORTED_OPERATION,
                format!(
                    "window type={} size={}x{} at {},{} parents={:?} gravity={:#x} flags={:#x} format={} dim={} surface_insets={:?} preliminary={:?}",
                    params.kind,
                    params.width,
                    params.height,
                    params.x,
                    params.y,
                    self.windows
                        .iter()
                        .filter(|w| (w.session, w.uid, w.pid) == (session, uid, pid))
                        .map(|w| (
                            params.token == Binder::Handle(w.client),
                            w.shown,
                            w.layout.is_some_and(|l| l.frame.right > 0),
                            w.background.is_some(),
                            w.is_overlay(),
                        ))
                        .collect::<Vec<_>>(),
                    params.gravity,
                    params.flags,
                    params.format,
                    params.dim_amount,
                    params.surface_insets,
                    dialog::geometry(&params, compositor.display, process.factor, None, None),
                ),
            ));
        }
        let floating_base = (params.kind == TYPE_BASE_APPLICATION
            && place.is_none()
            && (process.see_through || dialog::is_dialog_activity(&params))
            && dialog::supported_activity(&params))
        .then(|| {
            let base = self.windows.iter().rev().find(|w| {
                (w.session, w.uid, w.pid) == (session, uid, pid)
                    && w.dialog.is_none()
                    && w.background.is_some()
                    && w.shown
                    && !w.connection.broken()
                    && params.package_name.as_deref() == Some(&w.package)
                    && !w.package.is_empty()
            })?;
            let parent = base.layout.map(|layout| whole(layout.extent))?;
            let geometry = dialog::activity_geometry(
                &params,
                compositor.display,
                process.factor,
                Some(parent),
                None,
            )?;
            Some((base.app, geometry.projection(base.app.surface)))
        })
        .flatten();
        if process.see_through && floating_base.is_none() && params.kind == TYPE_BASE_APPLICATION {
            // The one below is on screen, and two bases never are.
            return Err(refused(
                EX_UNSUPPORTED_OPERATION,
                format!(
                    "see-through window flags={:#x} alpha={} features={:#x} size={}x{}",
                    params.flags,
                    params.alpha,
                    params.input_features,
                    params.width,
                    params.height
                ),
            ));
        }
        let attached_frame = if attached {
            dialog.map(|(_, parent)| parent)
        } else {
            None
        };
        let floating_parent_app = floating_base.map(|(app, _)| app);
        let dialog = dialog
            .map(|(dialog, _)| dialog)
            .or_else(|| floating_base.map(|(_, dialog)| dialog));
        let modal = dialog.is_some() || early.is_some();
        if self.windows.iter().any(|window| {
            window.client == client
                || (window.pid == pid
                    && !overlay
                    && !modal
                    && place.is_none()
                    && window.background.is_none()
                    && window.dialog.is_none())
        }) {
            return Err(refused(EX_ILLEGAL_STATE, "duplicate add"));
        }
        if self.windows.len() == MAX_WINDOWS {
            return Err(refused(EX_ILLEGAL_STATE, "too many windows"));
        }
        let title = params.title.clone().unwrap_or_default();
        let factor = process.factor;
        let inverse = 1. / factor;
        let screen = compositor.display;
        if !process.layout.matches(screen) {
            return Err(refused(EX_ILLEGAL_STATE, "display changed before add"));
        }
        let window_kind = if floating_parent_app.is_some() {
            dialog::TYPE_APPLICATION
        } else {
            params.kind
        };
        let app = compositor
            .windows
            .open_app_window(&title, window_kind, uid, pid, factor, screen)
            .map_err(|error| refused(EX_ILLEGAL_STATE, format!("window: {error:?}")))?;
        let opened = (|| {
            let [server, client_end] =
                PacketStream::pair().map_err(|_| refused(EX_ILLEGAL_STATE, "input channel"))?;
            let socket = client_end
                .export_channel()
                .map_err(|_| refused(EX_ILLEGAL_STATE, "input channel"))?;
            let token = compositor.node()?;
            let composer = compositor.node()?;
            if !compositor.windows.connect(composer, pid, uid) {
                return Err(refused(EX_ILLEGAL_STATE, "composer client"));
            }
            if let Err(error) = self.app.watch(client) {
                eprintln!("window-session: window watch failed: {error}");
                compositor.windows.disconnect(composer);
                return Err(refused(EX_ILLEGAL_STATE, "window not watched"));
            }
            Ok((Connection::new(server), socket, token, composer))
        })();
        let (connection, socket, token, composer) = match opened {
            Ok(opened) => opened,
            Err(refusal) => {
                compositor.windows.close_app_window(app);
                return Err(refusal);
            }
        };
        // Until the base exists, the dialog names its own surface as base.
        let dialog = dialog.or_else(|| {
            let (geometry, base) = early?;
            Some(geometry.projection(base.unwrap_or(app.surface)))
        });
        if let Some(parent_app) = floating_parent_app {
            let restored = compositor
                .windows
                .show_base(parent_app, screen)
                .and_then(|()| {
                    let windows = &compositor.windows;
                    if (windows.scene().windows.iter())
                        .any(|w| w.layer == parent_app.surface && windows.permits_input(w))
                    {
                        // It never left the screen.
                        return Ok(());
                    }
                    // Keep scene focus on the paused base until the floating
                    // Activity draws its first frame, without notifying the app.
                    compositor.windows.focus_app_window(parent_app, || Ok(()))
                });
            restored.map_err(|error| {
                compositor.windows.close_app_window(app);
                compositor.windows.disconnect(composer);
                let _ = self.app.forget(client, false);
                refused(EX_ILLEGAL_STATE, format!("restore base: {error}"))
            })?;
        }
        let window = Window {
            session,
            client,
            uid,
            pid,
            package: params.package_name.clone().unwrap_or_default(),
            flags: params.flags,
            format: if params.flags & FLAG_HARDWARE_ACCELERATED != 0 {
                TRANSLUCENT
            } else {
                params.format
            },
            factor,
            title,
            app,
            dialog,
            dialog_params: dialog.map(|_| Box::new(params)),
            connection,
            token,
            composer,
            layout: None,
            shown: false,
            background: None,
            waiting: false,
            announced: false,
            returning: false,
            concealed: false,
            floating: false,
            leaves: false,
            bars: bars.map_err(malformed)?,
            back: None,
        };
        let channel = InputChannel {
            name: format!("{} (client)", window.name()),
            token,
        };
        let insets = InsetsState::for_display(screen.width as i32, screen.height as i32, inverse);
        let (bytes, offsets) = add_to_display_reply(
            // Stopping the Activity hides this window, not a message of its own.
            ADD_FLAG_APP_VISIBLE
                | if self.in_touch_mode {
                    ADD_FLAG_IN_TOUCH_MODE
                } else {
                    0
                },
            &channel,
            &insets,
            attached_frame,
            1.0,
        );
        if let Some(at) = place {
            let place = self.vacant.remove(at);
            let at = (self.windows.iter())
                .position(|w| w.client == place.above)
                .unwrap_or(self.windows.len());
            let background = Some(place.token);
            self.windows.insert(
                at,
                Window {
                    background,
                    ..window
                },
            );
        } else if window.dialog.is_some() {
            self.windows.push(window);
        } else {
            // Adopt a dialog that arrived first, and stay below it.
            let orphan = self.windows.iter().position(|w| {
                (w.session, w.uid, w.pid) == (session, uid, pid)
                    && w.background.is_none()
                    && w.dialog.is_some_and(|d| d.base == w.app.surface)
                    && w.package == window.package
            });
            let at = orphan.unwrap_or(self.windows.len());
            if let Some(dialog) = orphan.and_then(|i| self.windows[i].dialog.as_mut()) {
                dialog.base = window.app.surface;
            }
            self.windows.insert(at, window);
            if let Some(process) = self
                .processes
                .iter_mut()
                .find(|p| (p.uid, p.pid) == (uid, pid))
            {
                process.opened = true;
            }
        }
        let mut parcel = Parcel::new(bytes, offsets);
        parcel.file = Some(Arc::new(socket));
        parcel.input_channel = true;
        Ok(parcel)
    }

    fn relayout(
        &mut self,
        session: u64,
        request: &mut Reader<'_>,
        compositor: &mut Compositor<'_, '_>,
        asynchronous: bool,
    ) -> Result<Parcel, Refusal> {
        let client = client(request)?;
        let mut params = layout_params(request)?;
        let requested = [
            request.i32().map_err(malformed)?,
            request.i32().map_err(malformed)?,
        ];
        let visibility = request.i32().map_err(malformed)?;
        let _flags = request.i32().map_err(malformed)?;
        let seq = request.i32().map_err(malformed)?;
        let _last_sync = request.i32().map_err(malformed)?;
        finish(request)?;
        let screen = compositor.display;
        let index = self
            .windows
            .iter()
            .position(|w| w.session == session && w.client == client)
            .ok_or_else(|| refused(EX_ILLEGAL_ARGUMENT, "unknown window"))?;
        let window = &self.windows[index];
        let process = self
            .processes
            .iter()
            .find(|p| (p.uid, p.pid) == (window.uid, window.pid))
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "process gone"))?;
        let parent_frame = window
            .dialog
            .map(|dialog| {
                if window.is_subwindow_overlay() {
                    return self
                        .windows
                        .iter()
                        .find(|parent| parent.app.surface == dialog.base)
                        .and_then(|parent| match parent.layout {
                            Some(layout) => Some(layout.frame),
                            None => process.extent(screen).map(whole),
                        })
                        .ok_or_else(|| refused(EX_ILLEGAL_STATE, "overlay without parent"));
                }
                if let Some(owner) = self.menu_owner(window) {
                    return (owner.layout.map(|layout| layout.frame))
                        .ok_or_else(|| refused(EX_ILLEGAL_STATE, "menu without its dialog"));
                }
                let base = self.windows.iter().find(|base| {
                    base.app.surface == dialog.base
                        && (base.session, base.uid, base.pid)
                            == (window.session, window.uid, window.pid)
                });
                let frame = match base {
                    // A base starts with the area of its Activity.
                    Some(_) if window.background.is_some() => process.extent(screen).map(whole),
                    Some(base) if window.is_floating_activity() && base.shown => {
                        base.layout.map(|layout| whole(layout.extent))
                    }
                    Some(base)
                        if !window.shown
                            && (base.dialog.is_some()
                                || (!base.shown && base.background.is_none())) =>
                    {
                        process.extent(screen).map(whole)
                    }
                    base => base.and_then(Window::dialog_parent_frame),
                };
                frame.ok_or_else(|| refused(EX_ILLEGAL_STATE, "inactive parent layout"))
            })
            .transpose()?;
        let nested = self.menu_owner(&self.windows[index]).is_some();
        let window = &mut self.windows[index];
        let overlay = window.is_overlay();
        let subwindow_overlay = window.is_subwindow_overlay();
        let inert_app = window.is_inert_app();
        let stopped = window.background.is_some();
        let covered_dialog = stopped && window.dialog.is_some();
        if stopped && !matches!(visibility, VISIBLE | 4 | 8) {
            return Err(refused(EX_ILLEGAL_STATE, "inactive Activity layout"));
        }
        let attached = subwindow_overlay || window.is_popup();
        // r1 PopupWindow.dismiss gives up focus and touch while the window
        // fades. It stays the modal, inert, until the app removes it.
        let leaving = !overlay
            && !inert_app
            && window.dialog_params.is_some()
            && params.as_ref().is_some_and(dialog::is_leaving);
        if leaving && let Some(attrs) = &mut params {
            attrs.flags &= !dialog::INERT;
        }
        if let Some(attrs) = &params {
            // The token of a dialog of another window is compared below.
            let of_window = (window.dialog_params.as_ref())
                .is_some_and(|initial| initial.kind == dialog::TYPE_APPLICATION_ATTACHED_DIALOG);
            if !attached
                && !of_window
                && attrs.token
                    != window
                        .background
                        .map_or(process.activity_token, Binder::Handle)
            {
                return Err(refused(EX_ILLEGAL_ARGUMENT, "changed activity token"));
            }
            if let Some(initial) = &window.dialog_params {
                let policy_ok = if initial.kind == TYPE_BASE_APPLICATION {
                    dialog::supported_activity(attrs)
                } else {
                    dialog::supported(attrs)
                };
                if !policy_ok
                    || attrs.kind != initial.kind
                    || attrs.token != initial.token
                    || attrs.package_name != initial.package_name
                    || dialog::is_overlay(attrs) != subwindow_overlay
                    || dialog::is_inert_app(attrs) != inert_app
                    || attrs.format != initial.format
                {
                    return Err(refused(
                        EX_UNSUPPORTED_OPERATION,
                        format!(
                            "dialog policy change: ok={policy_ok} kind={}->{} fmt={}->{} overlay={}->{} flags={:#x}->{:#x} alpha={} blur={} feat={}",
                            initial.kind,
                            attrs.kind,
                            initial.format,
                            attrs.format,
                            overlay,
                            dialog::is_overlay(attrs),
                            initial.flags,
                            attrs.flags,
                            attrs.alpha,
                            attrs.blur_behind_radius,
                            attrs.input_features,
                        ),
                    ));
                }
            } else if attrs.kind != TYPE_BASE_APPLICATION {
                return Err(refused(EX_UNSUPPORTED_OPERATION, "window type change"));
            }
        }
        let layout = &process.layout;
        if !layout.matches(screen) {
            return Err(refused(EX_ILLEGAL_STATE, "display changed before relayout"));
        }
        if asynchronous && window.layout.is_none() {
            return Err(refused(EX_ILLEGAL_STATE, "async before first layout"));
        }
        let stale = window.layout.is_some_and(|previous| previous.seq > seq);
        // r1 relayoutWindow: a window that is not VISIBLE loses its surface and
        // its focus, and gets no other surface until it is VISIBLE again.
        let conceal = !stale && !stopped && visibility != VISIBLE;
        if conceal && !matches!(visibility, 4 | 8) {
            return Err(refused(EX_ILLEGAL_ARGUMENT, "window visibility"));
        }
        if conceal && window.shown && window.dialog.is_none() {
            // The presented base is also what the host window shows.
            return Err(refused(
                EX_UNSUPPORTED_OPERATION,
                format!(
                    "hidden base window: visibility={visibility} title={} layout={}",
                    window.title,
                    window.layout.is_some(),
                ),
            ));
        }
        let inverse = 1. / window.factor;
        let full = scene::app_extent(screen, inverse)
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "compat factor"))?;
        let bounds = process
            .extent(screen)
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "compat factor"))?;
        // r1 WindowManagerService.relayoutWindow: a paused client can
        // finish drawing on its old surface until it handles invisibility.
        // Do not change the hidden placement or create another producer.
        let export = if conceal {
            false
        } else if stopped {
            if visibility != VISIBLE {
                compositor.windows.retire_producer(window.app.surface);
                false
            } else if covered_dialog {
                compositor
                    .windows
                    .scene()
                    .may_submit(window.app.surface, window.uid, window.pid)
            } else if window.layout.is_none() {
                // Added while covered. It is measured and has no surface.
                false
            } else {
                // A size asked just before the pause can arrive here. It is
                // checked, and applied by the first layout after the return.
                window.frame_extent(params.as_ref(), requested, bounds, full)?;
                // `relayoutWindowInner` refuses another type, checked above, and
                // copies the rest. No flag has effect on the hidden base.
                if params.as_ref().is_some_and(|a| {
                    a.package_name.as_deref().unwrap_or_default() != window.package
                }) {
                    return Err(refused(EX_ILLEGAL_ARGUMENT, "inactive window changed"));
                }
                compositor
                    .windows
                    .scene()
                    .may_submit(window.app.surface, window.uid, window.pid)
            }
        } else {
            true
        };
        let result = if conceal && window.layout.is_some() {
            RELAYOUT_RES_SURFACE_CHANGED
        } else if window.layout.is_some() || !export {
            0
        } else {
            RELAYOUT_RES_FIRST_TIME | RELAYOUT_RES_SURFACE_CHANGED
        };
        if !conceal && !stopped && !stale {
            window.concealed = false;
        }
        let mut renewed = None;
        let frame = match window.layout {
            Some(previous) if stale || stopped || conceal => previous.frame,
            None if conceal => whole(bounds),
            previous => {
                let (extent, frame) = if let Some(dialog) = window.dialog {
                    let attrs = params
                        .as_ref()
                        .or(window.dialog_params.as_deref())
                        .ok_or_else(|| refused(EX_ILLEGAL_STATE, "missing dialog parameters"))?;
                    let geometry = if let (true, Some(parent)) = (subwindow_overlay, parent_frame) {
                        dialog::overlay_geometry(
                            attrs,
                            screen,
                            window.factor,
                            parent,
                            Some(requested),
                        )
                    } else if let (true, Some(parent)) = (nested, parent_frame) {
                        dialog::menu_geometry(attrs, screen, window.factor, parent, Some(requested))
                    } else if attrs.kind == TYPE_BASE_APPLICATION {
                        dialog::activity_geometry(
                            attrs,
                            screen,
                            window.factor,
                            parent_frame,
                            Some(requested),
                        )
                    } else {
                        dialog::geometry(
                            attrs,
                            screen,
                            window.factor,
                            parent_frame,
                            Some(requested),
                        )
                    }
                    .ok_or_else(|| {
                        refused(
                            EX_UNSUPPORTED_OPERATION,
                            format!(
                                "dialog bounds: type={} size={}x{} at {},{} gravity={:#x} flags={:#x} requested={requested:?} parent={parent_frame:?}",
                                attrs.kind,
                                attrs.width,
                                attrs.height,
                                attrs.x,
                                attrs.y,
                                attrs.gravity,
                                attrs.flags,
                            ),
                        )
                    })?;
                    let projected = geometry.projection(dialog.base);
                    let [w, h] = geometry.buffer_size;
                    if !(1..=16384).contains(&w)
                        || !(1..=16384).contains(&h)
                        || i64::from((w + 3) & !3) * i64::from(h) * 4 > scene::MAX_MODAL_BYTES
                    {
                        return Err(refused(
                            EX_UNSUPPORTED_OPERATION,
                            format!("dialog surface of {w}x{h}"),
                        ));
                    }
                    window.dialog = Some(projected);
                    if window.returning && previous.is_none() {
                        window.renew_surface(compositor)?;
                    }
                    if let Some(attrs) = params {
                        window.flags = attrs.flags | if leaving { dialog::INERT } else { 0 };
                        window.dialog_params = Some(Box::new(attrs));
                    }
                    // A shown overlay moves with every layout. A dialog
                    // changes size with its content.
                    let changed = projected != dialog
                        || leaving
                        || previous.is_none_or(|old| old.extent != geometry.buffer_size);
                    if window.shown && (overlay || changed) {
                        window.show(geometry.buffer_size, compositor)?;
                    }
                    (geometry.buffer_size, geometry.client_frame)
                } else if let Some(attrs) = params
                    .as_ref()
                    .filter(|attrs| dialog::is_dialog_activity(attrs) || window.floating)
                {
                    let geometry = dialog::activity_geometry(
                        attrs,
                        screen,
                        window.factor,
                        Some(whole(bounds)),
                        Some(requested),
                    )
                    .ok_or_else(|| {
                        refused(
                            EX_UNSUPPORTED_OPERATION,
                            format!(
                                "unsupported window bounds: size={}x{} at {},{} gravity={:#x} flags={:#x} requested={requested:?} limit={bounds:?} first={}",
                                attrs.width,
                                attrs.height,
                                attrs.x,
                                attrs.y,
                                attrs.gravity,
                                attrs.flags,
                                window.layout.is_none(),
                            ),
                        )
                    })?;
                    let [w, h] = geometry.buffer_size;
                    if !(1..=16384).contains(&w)
                        || !(1..=16384).contains(&h)
                        || i64::from((w + 3) & !3) * i64::from(h) * 4 > scene::MAX_MODAL_BYTES
                    {
                        return Err(refused(
                            EX_UNSUPPORTED_OPERATION,
                            format!("dialog surface of {w}x{h}"),
                        ));
                    }
                    window.floating = true;
                    window.flags = attrs.flags;
                    if window.returning && previous.is_none() {
                        let old = window.app.surface;
                        window.renew_surface(compositor)?;
                        renewed = Some((old, window.app.surface));
                    }
                    if window.shown && previous.is_some_and(|old| old.extent != geometry.buffer_size)
                    {
                        window.show(geometry.buffer_size, compositor)?;
                    }
                    (geometry.buffer_size, geometry.client_frame)
                } else {
                    let extent = window.frame_extent(params.as_ref(), requested, bounds, full)?;
                    if window.returning && previous.is_none() {
                        let old = window.app.surface;
                        window.renew_surface(compositor)?;
                        renewed = Some((old, window.app.surface));
                    }
                    if window.shown && previous.is_some_and(|old| old.extent != extent) {
                        window.show(extent, compositor)?;
                    }
                    let frame = if window.floating {
                        previous.map_or_else(|| whole(extent), |layout| layout.frame)
                    } else {
                        whole(extent)
                    };
                    (extent, frame)
                };
                // A base added while covered has no surface yet. Its first
                // layout is the one after the Activity returns.
                if !stopped || covered_dialog {
                    window.layout = Some(Layout { seq, extent, frame });
                }
                frame
            }
        };
        // A dialog added while its Activity was coming back still
        // names the surface that this layout replaced.
        if let Some((old, new)) = renewed {
            for dialog in self.windows.iter_mut().filter_map(|w| w.dialog.as_mut()) {
                if dialog.base == old {
                    dialog.base = new;
                }
            }
        }
        let mut uncovered = None;
        if conceal {
            let window = &self.windows[index];
            // A dialog-themed Activity leaves its covered parent paused.
            let base = (window.dialog)
                .filter(|_| window.shown && !window.is_overlay() && !window.is_floating_activity())
                .map(|dialog| dialog.base)
                .filter(|&base| self.holder(base) == Some(index));
            let window = &mut self.windows[index];
            if window.shown {
                (compositor.windows)
                    .hide_base(window.app, compositor.display)
                    .map_err(|e| refused(EX_ILLEGAL_STATE, format!("hide window: {e}")))?;
            }
            // The client releases its surface. The next one is another.
            window.returning |= window.layout.is_some();
            if !window.concealed {
                window.concealed = true;
                window.announced = false;
            }
            window.layout = None;
            window.shown = false;
            window.waiting = false;
            if base.is_some() {
                // A client that is gone is found by the watch of its channel.
                let told = window.connection.focus(false);
                if let Err(error) = told {
                    eprintln!("window-session: hidden window not told: {error}");
                }
                uncovered = base;
            }
        }
        let window = &mut self.windows[index];
        if asynchronous {
            if let Some(base) = uncovered {
                self.focus_holder(base, compositor)?;
            }
            return Ok(Parcel::new(Vec::new(), Vec::new()));
        }
        let surface = SurfaceControl {
            client: window.composer,
            layer: window.app.surface.binder(),
            layer_id: window.app.surface.sequence(),
            name: window.title.clone(),
            transform_hint: 0,
            width: 0,
            height: 0,
            format: window.format,
        };
        // Keep the window's merged global bounds aligned with the task so
        // apps calling Resources.updateConfiguration(appConfig) do not
        // resize BLASTBufferQueue to the desktop coordinate reservation
        // during relayoutAsync (ViewRootImpl.relayoutWindow).
        let window_global = process_configuration(&layout.global, &layout.activity);
        let (bytes, offsets) = Relayout {
            result,
            frames: ClientWindowFrames {
                frame,
                // r1 WindowLayout: the bounds of the task, by which an app
                // measures its menus. With FLAG_LAYOUT_NO_LIMITS a popup gets
                // MIN_X/Y and MAX_X/Y instead.
                display_frame: if attached && window.flags & dialog::FLAG_LAYOUT_NO_LIMITS != 0 {
                    scaled(
                        Rect {
                            left: -100_000,
                            top: -100_000,
                            right: 100_000,
                            bottom: 100_000,
                        },
                        inverse,
                    )
                } else {
                    whole(bounds)
                },
                attached_frame: if attached { parent_frame } else { None },
                parent_frame: Rect::default(),
                compat_scale: 1.0,
            },
            configurations: [&window_global, &layout.activity, &layout.activity],
            surface: export.then_some(&surface),
            insets: InsetsState::for_display(screen.width as i32, screen.height as i32, inverse),
            sync_seq_id: -1,
            window: &layout.window_info(),
        }
        .write();
        if let Some(base) = uncovered {
            self.focus_holder(base, compositor)?;
        }
        Ok(Parcel::new(bytes, offsets))
    }

    /// The pid whose window drew its first frame.
    fn finish_drawing(
        &mut self,
        session: u64,
        request: &mut Reader<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Option<u32>, Refusal> {
        let client = client(request)?;
        post_draw_transaction(request).map_err(malformed)?;
        let _seq = request.i32().map_err(malformed)?;
        finish(request)?;
        let index = self
            .windows
            .iter()
            .position(|w| (w.session, w.client) == (session, client))
            .ok_or_else(|| refused(EX_ILLEGAL_ARGUMENT, "unknown window"))?;
        let window = &self.windows[index];
        if window.background.is_some() && (window.dialog.is_some() || !window.shown) {
            // It draws again when its Activity comes back.
            return Ok(None);
        }
        if window.returning && window.layout.is_none() {
            // The last frame of a window hidden meanwhile.
            return Ok(None);
        }
        if self.awaits_parent(window) {
            if window.layout.is_none() {
                return Err(refused(EX_ILLEGAL_STATE, "drawn before its surface"));
            }
            self.windows[index].waiting = true;
            return Ok(None);
        }
        if let Some(dialog) = window.dialog
            && !window.shown
            && !window.is_overlay()
            && !self
                .windows
                .iter()
                .any(|w| w.app.surface == dialog.base && w.background.is_some())
            && !self.ready(dialog.base, compositor)
        {
            if window.layout.is_none() {
                return Err(refused(EX_ILLEGAL_STATE, "drawn before its surface"));
            }
            self.windows[index].waiting = true;
            return Ok(None);
        }
        self.reveal(index, compositor)
    }

    /// The window over `base` that has the focus: the last dialog shown, or
    /// the base itself.
    fn holder(&self, base: scene::LayerId) -> Option<usize> {
        let dialog = |w: &Window| {
            w.shown
                && w.background.is_none()
                && !w.is_overlay()
                && w.dialog.is_some_and(|dialog| dialog.base == base)
        };
        (self.windows.iter())
            .rposition(dialog)
            .or_else(|| self.windows.iter().position(|w| w.app.surface == base))
    }

    /// The window under a dialog that went away takes the focus.
    fn focus_holder(
        &mut self,
        base: scene::LayerId,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<(), Refusal> {
        if compositor.presented_base == Some(base)
            && compositor.windows.scene().latched == Some(base)
            && let Some(next) = self.holder(base)
            && let parent = &mut self.windows[next]
            && (compositor.windows.scene()).may_submit(parent.app.surface, parent.uid, parent.pid)
        {
            compositor
                .windows
                .focus_app_window(parent.app, || parent.connection.focus(true))
                .map_err(|e| refused(EX_ILLEGAL_STATE, format!("parent focus: {e}")))?;
        }
        Ok(())
    }

    /// The dialog a menu was opened from, when it was not the base window.
    fn menu_owner(&self, window: &Window) -> Option<&Window> {
        let attrs = window.dialog_params.as_ref()?;
        self.windows.iter().find(|w| {
            window.is_popup() && w.dialog.is_some() && attrs.token == Binder::Handle(w.client)
        })
    }

    /// Whether `base` is a covered Activity currently kept visible underneath
    /// a dialog-themed Activity.
    fn has_floating_child(&self, base: &Window) -> bool {
        base.dialog.is_none()
            && base.background.is_some()
            && self.windows.iter().any(|child| {
                child.is_floating_activity()
                    && child.dialog.is_some_and(|d| d.base == base.app.surface)
            })
    }

    fn active_parent_frame(&self, base: &Window) -> Option<Rect> {
        base.dialog_parent_frame().or_else(|| {
            let layout = base.layout?;
            (base.shown && self.has_floating_child(base) && layout.frame == whole(layout.extent))
                .then_some(layout.frame)
        })
    }

    /// A sub-window drawn before the window it is attached to.
    fn awaits_parent(&self, window: &Window) -> bool {
        window.is_subwindow_overlay()
            && !window.shown
            && window.dialog.is_some_and(|dialog| {
                (self.windows.iter()).any(|w| w.app.surface == dialog.base && !w.shown)
            })
    }

    /// `base` is on screen and it, or a dialog over it, takes the input.
    fn ready(&self, base: scene::LayerId, compositor: &Compositor<'_, '_>) -> bool {
        let scene = compositor.windows.scene();
        compositor.presented_base == Some(base)
            && scene.latched == Some(base)
            && self.holder(base).is_some_and(|at| {
                let layer = self.windows[at].app.surface;
                (scene.windows.iter())
                    .any(|item| item.layer == layer && compositor.windows.permits_input(item))
            })
            && (self.windows.iter())
                .any(|w| w.app.surface == base && self.active_parent_frame(w).is_some())
    }

    fn on_screen(&self, base: scene::LayerId, compositor: &Compositor<'_, '_>) -> bool {
        let scene = compositor.windows.scene();
        compositor.presented_base == Some(base)
            && scene.latched == Some(base)
            && scene
                .windows
                .iter()
                .any(|item| item.layer == base && compositor.windows.permits_input(item))
            && self
                .windows
                .iter()
                .any(|w| w.app.surface == base && w.dialog_parent_frame().is_some())
    }

    fn floats_on_screen(&self, window: &Window, compositor: &Compositor<'_, '_>) -> bool {
        window.is_floating_activity()
            && window.shown
            && window.background.is_none()
            && window.dialog.is_some_and(|dialog| {
                compositor.presented_base == Some(dialog.base)
                    && compositor.windows.scene().latched == Some(dialog.base)
            })
    }

    /// Show the dialog that was drawn first, once its base is presented.
    pub(super) fn reveal_waiting(&mut self, compositor: &mut Compositor<'_, '_>) -> bool {
        let Some(index) = self.windows.iter().position(|w| {
            w.waiting
                && if w.is_subwindow_overlay() {
                    !self.awaits_parent(w)
                } else {
                    w.dialog
                        .is_some_and(|dialog| self.ready(dialog.base, compositor))
                }
        }) else {
            return false;
        };
        self.windows[index].waiting = false;
        if let Err(error) = self.reveal(index, compositor) {
            eprintln!("window-session: early dialog not shown: {}", error.reason);
        }
        true
    }

    /// The Activity token and process of a base that just got on screen, or
    /// that its app hid, and can be covered from now on. Each one is returned once.
    pub(super) fn announce(&mut self, compositor: &Compositor<'_, '_>) -> Option<(u32, u32)> {
        let index = self
            .windows
            .iter()
            .position(|w| {
                !w.announced
                    && (w.yields()
                        || self.on_screen(w.app.surface, compositor)
                        || self.floats_on_screen(w, compositor))
            })?;
        let window = &mut self.windows[index];
        window.announced = true;
        let (uid, pid) = (window.uid, window.pid);
        match self.process(uid, pid)?.activity_token {
            Binder::Handle(token) => Some((token, pid)),
            _ => None,
        }
    }

    pub(super) fn covered_dialog(&self, layer: scene::LayerId) -> bool {
        (self.windows.iter())
            .any(|w| {
                w.app.surface == layer
                    && (w.leaves || w.dialog.is_some() && w.background.is_some())
            })
    }

    pub(super) fn unannounced(&self) -> bool {
        self.windows
            .iter()
            .any(|w| {
                let activity = w.dialog.is_none() || w.is_floating_activity();
                !w.announced
                    && (w.yields() || w.shown && activity && w.background.is_none())
            })
    }

    pub(super) fn waits(&self) -> bool {
        self.windows.iter().any(|w| w.waiting)
    }

    fn reveal(
        &mut self,
        index: usize,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Option<u32>, Refusal> {
        let window = &self.windows[index];
        let layout = window
            .layout
            .ok_or_else(|| refused(EX_ILLEGAL_STATE, "drawn before its surface"))?;
        if window.shown {
            return Ok(None);
        }
        if window.is_overlay() {
            // Its parent keeps the focus and the keyboard.
            window.show(layout.extent, compositor)?;
            self.windows[index].shown = true;
            return Ok(None);
        }
        let holder = if let Some(dialog) = window.dialog {
            let owner = (window.session, window.uid, window.pid);
            let allow_no_limits = window
                .dialog_params
                .as_ref()
                .is_some_and(|a| a.flags & 0x200 != 0);
            let inside = self.windows.iter().any(|w| {
                w.app.surface == dialog.base
                    && (w.session, w.uid, w.pid) == owner
                    && self.active_parent_frame(w).is_some_and(|parent| {
                        allow_no_limits
                            || (layout.frame.left >= parent.left
                                && layout.frame.top >= parent.top
                                && layout.frame.right <= parent.right
                                && layout.frame.bottom <= parent.bottom)
                    })
            });
            if !inside || !self.ready(dialog.base, compositor) {
                return Err(refused(EX_ILLEGAL_STATE, "inactive parent"));
            }
            self.holder(dialog.base)
        } else {
            None
        };
        let (window, parent) = match holder {
            Some(at) if at < index => {
                let (below, above) = self.windows.split_at_mut(index);
                (&mut above[0], Some(&mut below[at]))
            }
            Some(at) if at > index => {
                let (below, above) = self.windows.split_at_mut(at);
                (&mut below[index], Some(&mut above[0]))
            }
            Some(_) => return Err(refused(EX_ILLEGAL_STATE, "inactive parent")),
            None => (&mut self.windows[index], None),
        };
        window.show(layout.extent, compositor)?;
        if let Err(error) = compositor.windows.focus_app_window(window.app, || {
            if let Some(parent) = parent {
                parent.connection.focus(false)?;
                let gained = if window.returning {
                    window.connection.focus(true)
                } else {
                    window.connection.initial_focus()
                };
                if let Err(error) = gained {
                    parent.connection.focus(true)?;
                    return Err(error);
                }
                Ok(())
            } else if window.returning {
                window.connection.focus(true)
            } else {
                window.connection.initial_focus()
            }
        }) {
            let failed = self.windows.remove(index);
            self.close(failed, compositor.windows, false);
            return Err(refused(EX_ILLEGAL_STATE, format!("focus: {error}")));
        }
        window.shown = true;
        window.returning = false;
        let (floating, pid) = (window.is_floating_activity(), window.pid);
        let base = window.dialog.is_none();
        // One that only its window makes float was pushed over a hidden base.
        let see_through = floating
            && (self.processes.iter()).any(|p| p.pid == pid && p.see_through);
        Ok((base || see_through).then_some(pid))
    }

    fn close(&self, window: Window, windows: &mut WindowAuthority<'_>, died: bool) {
        // The base owns the watch of its covered Activity, not its dialogs.
        if let Some(handle) = window.background
            && window.dialog.is_none()
            && let Err(error) = self.app.forget(handle, false)
        {
            eprintln!("window-session: release inactive token failed: {error}");
        }
        windows.close_app_window(window.app);
        windows.disconnect(window.composer);
        // Dropping the connection closes the server end of the channel.
        drop(window.connection);
        if let Err(error) = self.app.forget(window.client, died) {
            eprintln!("window-session: release client failed: {error}");
        }
    }

    /// The session node was released: its windows go, as r1 `Session.binderDied`.
    pub(super) fn released(&mut self, session: u64, windows: &mut WindowAuthority<'_>) {
        let (gone, kept) = std::mem::take(&mut self.windows)
            .into_iter()
            .partition(|window| window.session == session);
        self.windows = kept;
        for window in gone {
            self.close(window, windows, false);
        }
        self.sweep_vacant();
    }

    pub(super) fn revoke_all(&mut self, windows: &mut WindowAuthority<'_>) {
        while let Some(window) = self.windows.pop() {
            self.close(window, windows, false);
        }
        self.sweep_vacant();
        while let Some(p) = self.processes.last() {
            self.revoke_process(p.uid, p.pid, 0);
        }
    }

    /// A client or the remote activity token died. Close the window even
    /// if the other binder and the session callback are still alive.
    pub(super) fn died(&mut self, cookie: u64, windows: &mut WindowAuthority<'_>) {
        let Ok(handle) = u32::try_from(cookie) else {
            return;
        };
        let owner = self
            .processes
            .iter()
            .find(|p| p.activity_token == Binder::Handle(handle))
            .map(|p| (p.uid, p.pid))
            .or_else(|| {
                self.windows
                    .iter()
                    .find(|w| w.client == handle || w.background == Some(handle))
                    .map(|w| (w.uid, w.pid))
            });
        let Some((uid, pid)) = owner else {
            return;
        };
        self.revoke_process(uid, pid, cookie);
        while let Some(index) = self
            .windows
            .iter()
            .rposition(|w| (w.uid, w.pid) == (uid, pid))
        {
            let mut window = self.windows.remove(index);
            if window.background == Some(handle) {
                window.background = None;
                if window.dialog.is_none()
                    && let Err(error) = self.app.forget(handle, true)
                {
                    eprintln!("window-session: inactive token death: {error}");
                }
            }
            let died = window.client == handle;
            self.close(window, windows, died);
        }
        self.sweep_vacant();
    }
}

#[cfg(test)]
pub(super) mod tests;
