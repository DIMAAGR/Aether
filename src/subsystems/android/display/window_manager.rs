//! The QuickCore `window` service (AET-169 G9.9.2): r1
//! `WindowManagerService` as an app reaches it while it starts.
//!
//! - `openSession` gives a process the composition started its own
//!   `IWindowSession` node, as r1 `Session` does for a process ATMS knows.
//!   The session keeps the `IWindowSessionCallback` until it is released or
//!   its process dies. Its window codes belong to
//!   [`super::window_session`], borrowing the compositor for one call.
//!   Only the root and its live session nodes route here.
//! - `getCurrentAnimatorScale` is the animator duration scale setting.
//! - `IWindowSession.getWindowId` names a window (`window_id`).
//! - `hasNavigationBar` is false: this runtime shows no system bars.
//!
//! The rest of the interface is refused with
//! `UnsupportedOperationException` and logged as `unanswered`.
use super::{
    window_authority::WindowAuthority,
    window_parcels::SESSION,
    window_session::{self, Answer, Compositor, Process, Switch, WindowSessions},
};
use crate::subsystems::android::{
    activity::authority::App,
    binder::{
        Parcel, STATUS_CODE,
        host_service::{Call, HeldHandle, HostService, push_binder},
        wire::{Reader, Writer},
    },
};
use std::io;

mod window_id;

// Private, synchronous composition call on the compositor root. The
// original Service Manager authorizes the publisher of the returned node.
pub(super) const OFFER_WINDOW: u32 = u32::from_be_bytes(*b"_AWW");
pub(crate) const REPLACE_ACTIVITY: u32 = u32::from_be_bytes(*b"_AWR");
pub(crate) const PUSH_ACTIVITY: u32 = u32::from_be_bytes(*b"_AWP");
/// The same, of one that leaves the Activity below on screen.
pub(crate) const PUSH_SEE_THROUGH: u32 = u32::from_be_bytes(*b"_AWT");
/// The way back from it.
pub(crate) const POP_SEE_THROUGH: u32 = u32::from_be_bytes(*b"_AWU");
pub(crate) const POP_ACTIVITY: u32 = u32::from_be_bytes(*b"_AWB");
pub(crate) const CHANGE_LANGUAGE: u32 = u32::from_be_bytes(*b"_AWL");
/// The size of the window reached the configuration of its Activity.
pub(crate) const CHANGE_SIZE: u32 = u32::from_be_bytes(*b"_AWC");
pub(crate) const OFFER_DESCRIPTOR: &str = "aether.private.WindowOffer";

/// Called once by the authorized activity endpoint before attachment.
/// Neither endpoint assumes the other endpoint's handle numbers.
pub(crate) fn publish(publisher: &HostService) -> io::Result<HeldHandle<'_>> {
    let mut request = Writer::default();
    let mut objects = Vec::new();
    request.interface(OFFER_DESCRIPTOR);
    push_binder(
        &mut request,
        &mut objects,
        crate::android::activity::authority::ACTIVITY_TOKEN,
    );
    publisher.publish_child(
        super::surface_flinger::NAME,
        OFFER_WINDOW,
        &Parcel::new(request.bytes, objects),
        "window",
    )
}

/// Minimal launch projection for the dedicated compositor thread.
/// The activity owner can move on to bind while this waits for the token.
pub(crate) struct HostedWindows {
    pub(super) animator_scale: f32,
    publisher_pid: u32,
    process: Process,
}

impl HostedWindows {
    pub(crate) fn prepare(
        start: &crate::android::activity::authority::Start,
        display: super::DisplayConfiguration,
        animator_scale: f32,
    ) -> io::Result<Self> {
        if !animator_scale.is_finite() || animator_scale < 0. {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(Self {
            animator_scale,
            publisher_pid: std::process::id(),
            process: Process::from_start(start, display)?,
        })
    }
}

pub(crate) const DESCRIPTOR: &str = "android.view.IWindowManager";

const OPEN_SESSION: u32 = 4;
const IS_KEYGUARD_LOCKED: u32 = 30;
const GET_CURRENT_ANIMATOR_SCALE: u32 = 41;
const SET_IN_TOUCH_MODE: u32 = 42;
const IS_IN_TOUCH_MODE: u32 = 44;
const HAS_NAVIGATION_BAR: u32 = 73;
const GET_WINDOW_INSETS: u32 = 114;

const MAX_SESSIONS: usize = 16;

const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;
const UNKNOWN_TRANSACTION: i32 = -74;
const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_STATE: i32 = -5;
const EX_UNSUPPORTED_OPERATION: i32 = -7;

/// An r1 `Session`: its node, its process and its callback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Session {
    node: u64,
    uid: u32,
    pid: u32,
    callback: u32,
}

pub(crate) struct WindowManager<'a, A: App> {
    app: &'a A,
    root: u64,
    windows: WindowSessions<'a, A>,
    animator_scale: f32,
    sessions: Vec<Session>,
    ids: Vec<window_id::WindowId>,
    publisher_pid: Option<u32>,
}

enum Refusal {
    Exception(i32, String),
}

fn malformed(_: io::Error) -> Refusal {
    Refusal::Exception(EX_BAD_PARCELABLE, "malformed request".into())
}

fn unanswered(reason: impl Into<String>) -> Refusal {
    Refusal::Exception(EX_UNSUPPORTED_OPERATION, reason.into())
}

fn finish(request: &Reader<'_>) -> Result<(), Refusal> {
    if request.is_empty() {
        Ok(())
    } else {
        Err(malformed(io::ErrorKind::InvalidData.into()))
    }
}

impl<'a, A: App> WindowManager<'a, A> {
    /// `animator_scale` is the `animator_duration_scale` global setting.
    pub(super) fn new(app: &'a A, root: u64, animator_scale: f32) -> Self {
        Self {
            app,
            root,
            windows: WindowSessions::new(app),
            animator_scale,
            sessions: Vec::new(),
            ids: Vec::new(),
            publisher_pid: None,
        }
    }

    /// Receive the activity binder from the admitted publisher. The watch
    /// pins it before the incoming buffer is released by HostService.
    pub(super) fn offer(
        app: &'a A,
        root: u64,
        call: &Call<'_>,
        pending: &mut Option<Box<HostedWindows>>,
        display: super::DisplayConfiguration,
    ) -> io::Result<(Self, Parcel)> {
        let plan = pending.as_ref().ok_or(io::ErrorKind::NotConnected)?;
        if call.pid == 0
            || call.pid != plan.publisher_pid
            || !plan.process.layout.matches(display)
            || call.uid != 1000
            || call.security_context != b"u:r:system_server:s0\0"
            || call.objects.len() != 1
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        request.interface(OFFER_DESCRIPTOR)?;
        let token = request.handle()?;
        if token == 0 || !request.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut manager = Self::new(app, root, plan.animator_scale);
        manager.publisher_pid = Some(plan.publisher_pid);
        let mut process = pending.take().ok_or(io::ErrorKind::NotConnected)?.process;
        process.activity_token = crate::android::binder::wire::Binder::Handle(token);
        manager.admit(process)?;
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        reply.i32(0);
        push_binder(&mut reply, &mut offsets, root);
        Ok((manager, Parcel::new(reply.bytes, offsets)))
    }

    pub(super) fn admit(&mut self, process: Process) -> io::Result<()> {
        if let crate::android::binder::wire::Binder::Handle(handle) = process.activity_token
            && self.sessions.iter().any(|s| s.callback == handle)
        {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.windows.admit(process)
    }

    pub(super) fn shown_connections(
        &mut self,
    ) -> impl Iterator<Item = &mut super::input_dispatcher::Connection> {
        self.windows.shown_connections()
    }

    pub(super) fn target_connection(
        &mut self,
        target: &super::scene::InputWindow,
    ) -> io::Result<&mut super::input_dispatcher::Connection> {
        self.windows.target_connection(target)
    }

    pub(super) fn opacity(&self, id: super::scene::LayerId, uid: u32, pid: u32) -> Option<bool> {
        self.windows.opacity(id, uid, pid)
    }

    pub(super) fn has_session(&self, uid: u32, pid: u32) -> bool {
        self.sessions
            .iter()
            .any(|session| (session.uid, session.pid) == (uid, pid))
            && self.windows.process(uid, pid).is_some()
    }

    pub(super) fn owns(&self, node: u64) -> bool {
        node == self.root || self.session(node).is_some() || self.window_id(node).is_some()
    }

    fn session(&self, node: u64) -> Option<&Session> {
        self.sessions.iter().find(|session| session.node == node)
    }

    fn open_session(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<(), Refusal> {
        let callback = request.handle().map_err(malformed)?;
        finish(request)?;
        if call.pid == 0 || self.windows.process(call.uid, call.pid).is_none() {
            return Err(Refusal::Exception(
                EX_ILLEGAL_STATE,
                format!("Unknown pid={} uid={}", call.pid, call.uid),
            ));
        }
        if self.windows.owns_handle(callback) {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "callback aliases a window binder".into(),
            ));
        }
        if self.sessions.len() == MAX_SESSIONS {
            return Err(unanswered("too many window sessions"));
        }
        let node = compositor
            .node()
            .map_err(|_| unanswered("no session node left"))?;
        if let Some(existing) = self.sessions.iter().find(|s| s.callback == callback) {
            if (existing.uid, existing.pid) != (call.uid, call.pid) {
                return Err(Refusal::Exception(
                    EX_SECURITY,
                    "callback belongs to another process".into(),
                ));
            }
        } else if let Err(error) = self.app.watch(callback) {
            eprintln!("window-manager: session callback watch failed: {error}");
            return Err(unanswered("callback not watched"));
        }
        self.sessions.push(Session {
            node,
            uid: call.uid,
            pid: call.pid,
            callback,
        });
        push_binder(reply, offsets, node);
        Ok(())
    }

    pub(super) fn replacing_base(&self) -> bool {
        self.windows.replacing_base()
    }

    pub(super) fn waits(&self) -> bool {
        self.windows.waits()
    }

    pub(super) fn covered_dialog(&self, layer: super::scene::LayerId) -> bool {
        self.windows.covered_dialog(layer)
    }

    /// Whether this window asked to hide the system bars.
    pub(super) fn immersive(&self, layer: super::scene::LayerId) -> bool {
        self.windows.immersive(layer)
    }

    pub(super) fn unannounced(&self) -> bool {
        self.windows.unannounced()
    }

    /// Tell the activity owner that its base window can be covered.
    pub(super) fn announce(&mut self, compositor: &Compositor<'_, '_>) {
        self.report_focus();
        if let Some((token, pid)) = self.windows.announce(compositor)
            && let Err(error) = self.app.send(
                token,
                crate::android::activity::authority::WINDOW_PRESENTED,
                Parcel::new(pid.to_le_bytes().to_vec(), Vec::new()),
            )
        {
            eprintln!("window-manager: presentation notice failed: {error}");
        }
    }

    /// Tell the activity owner which size of its window is on screen, once.
    pub(super) fn sized(&mut self, layer: super::scene::LayerId, size: [i32; 2], half: bool) {
        let Some((token, pid)) = self.windows.sized(layer, size, half) else {
            return;
        };
        // WINDOW_SIZED omits the fourth word for a full-size window.
        let mut bytes = Vec::with_capacity(if half { 16 } else { 12 });
        bytes.extend_from_slice(&pid.to_le_bytes());
        for edge in size {
            bytes.extend_from_slice(&edge.to_le_bytes());
        }
        if half {
            bytes.extend_from_slice(&1i32.to_le_bytes());
        }
        if let Err(error) = self.app.send(
            token,
            crate::android::activity::authority::WINDOW_SIZED,
            Parcel::new(bytes, Vec::new()),
        ) {
            eprintln!("window-manager: size notice failed: {error}");
        }
    }

    pub(super) fn reveal_waiting(&mut self, compositor: &mut Compositor<'_, '_>) -> bool {
        self.windows.reveal_waiting(compositor)
    }

    fn dispatch(
        &mut self,
        call: &Call<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Result<Parcel, Refusal> {
        if let Some(at) = self.window_id(call.node) {
            return self.answer_window_id(at, call);
        }
        if let Some(session) = self.session(call.node).copied() {
            return self.name_window(session, call, compositor);
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        if matches!(
            call.code,
            REPLACE_ACTIVITY
                | PUSH_ACTIVITY
                | PUSH_SEE_THROUGH
                | POP_ACTIVITY
                | POP_SEE_THROUGH
                | CHANGE_LANGUAGE
                | CHANGE_SIZE
        ) {
            let denied = || Refusal::Exception(EX_SECURITY, "invalid activity transfer".into());
            if call.node != self.root
                || Some(call.pid) != self.publisher_pid
                || call.uid != 1000
                || call.security_context != b"u:r:system_server:s0\0"
            {
                return Err(denied());
            }
            request.interface(OFFER_DESCRIPTOR).map_err(|_| denied())?;
            let first = request.position();
            let previous = request.handle().map_err(malformed)?;
            if call.code == CHANGE_SIZE {
                let [width, height, sequence] = [(); 3].map(|()| request.i32());
                let size = [width.map_err(malformed)?, height.map_err(malformed)?];
                let sequence = sequence.map_err(malformed)?;
                let half = !request.is_empty();
                if half && (request.i32().map_err(malformed)? != 1 || compositor.display.desktop_extent().is_none_or(|d| d[2] != 2)) {
                    return Err(denied());
                }
                finish(&request)?;
                if call.objects != [first] {
                    return Err(denied());
                }
                self.windows
                    .change_size(previous, size, sequence, half)
                    .map_err(|_| denied())?;
                return Ok(Parcel::new(0i32.to_le_bytes().to_vec(), Vec::new()));
            }
            if call.code == CHANGE_LANGUAGE {
                let locales = request.string().map_err(malformed)?;
                let [direction, global, activity] = [(); 3].map(|()| request.i32());
                let (direction, sequences) = (
                    direction.map_err(malformed)?,
                    [global.map_err(malformed)?, activity.map_err(malformed)?],
                );
                finish(&request)?;
                if call.objects != [first] {
                    return Err(denied());
                }
                self.windows
                    .change_language(previous, locales, direction, sequences)
                    .map_err(|_| denied())?;
                return Ok(Parcel::new(0i32.to_le_bytes().to_vec(), Vec::new()));
            }
            let second = request.position();
            let next = request.handle().map_err(malformed)?;
            finish(&request)?;
            if call.objects != [first, second] || self.sessions.iter().any(|s| s.callback == next) {
                return Err(denied());
            }
            match call.code {
                REPLACE_ACTIVITY => self.windows.replace_activity(previous, next),
                _ => self.windows.switch_activity(
                    previous,
                    next,
                    match call.code {
                        POP_ACTIVITY => Switch::Back { stayed: false },
                        POP_SEE_THROUGH => Switch::Back { stayed: true },
                        code => Switch::Over {
                            see_through: code == PUSH_SEE_THROUGH,
                        },
                    },
                    compositor,
                ),
            }
            .map_err(|error| match error.kind() {
                io::ErrorKind::PermissionDenied => denied(),
                _ => Refusal::Exception(EX_ILLEGAL_STATE, format!("activity transfer: {error}")),
            })?;
            return Ok(Parcel::new(0i32.to_le_bytes().to_vec(), Vec::new()));
        }
        request
            .interface(DESCRIPTOR)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        reply.i32(0);
        match call.code {
            OPEN_SESSION => {
                self.open_session(call, &mut request, &mut reply, &mut offsets, compositor)?
            }
            GET_CURRENT_ANIMATOR_SCALE => {
                finish(&request)?;
                reply.f32(self.animator_scale);
            }
            SET_IN_TOUCH_MODE | IS_IN_TOUCH_MODE => {
                let change = (call.code == SET_IN_TOUCH_MODE)
                    .then(|| request.i32())
                    .transpose()
                    .map_err(malformed)?;
                let display = request.i32().map_err(malformed)?;
                finish(&request)?;
                if self.windows.process(call.uid, call.pid).is_none() {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "unknown touch mode caller".into(),
                    ));
                }
                if display != 0 {
                    return Err(unanswered(format!("touch mode display {display}")));
                }
                if let Some(value) = change {
                    self.windows
                        .set_touch_mode(compositor.windows, call.uid, call.pid, value != 0)
                        .map_err(|e| {
                            Refusal::Exception(EX_ILLEGAL_STATE, format!("touch mode: {e}"))
                        })?;
                } else {
                    reply.i32(i32::from(self.windows.in_touch_mode()));
                }
            }
            // The lock screen is the one of the Mac.
            IS_KEYGUARD_LOCKED => {
                finish(&request)?;
                reply.i32(0);
            }
            HAS_NAVIGATION_BAR => {
                let _display = request.i32().map_err(malformed)?;
                finish(&request)?;
                reply.i32(0);
            }
            // For `WindowMetrics`. The same as a window hears of when added,
            // before any compat scale, and no bar consumes them by force.
            GET_WINDOW_INSETS => {
                let display = request.i32().map_err(malformed)?;
                request.nullable_handle().map_err(malformed)?;
                finish(&request)?;
                if display != 0 {
                    return Err(unanswered(format!("insets of display {display}")));
                }
                let screen = compositor.display;
                reply.i32(0).i32(1);
                super::window_parcels::InsetsState::for_display(
                    screen.width as i32,
                    screen.height as i32,
                    1.0,
                )
                .write(&mut reply);
            }
            code => return Err(unanswered(format!("code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }

    pub(super) fn answer(
        &mut self,
        call: &Call<'_>,
        compositor: &mut Compositor<'_, '_>,
    ) -> Answer {
        if let Some(session) = self.session(call.node).copied()
            && !matches!(call.code, PING | INTERFACE | window_session::GET_WINDOW_ID)
            && self.reply_flags(call.node, call.code) == 0
        {
            let answer = self
                .windows
                .answer((session.uid, session.pid), call, compositor);
            if let Some(pid) = answer.drawn
                && let Some(process) = self.windows.process(session.uid, pid)
                && let crate::android::binder::wire::Binder::Handle(token) = process.activity_token
                && let Err(error) = self.app.send(
                    token,
                    crate::android::activity::authority::WINDOW_DRAWN,
                    Parcel::new(pid.to_le_bytes().to_vec(), Vec::new()),
                )
            {
                eprintln!("window-manager: first draw notification failed: {error}");
            }
            self.report_focus();
            return answer;
        }
        let parcel = self.control(call, compositor);
        self.report_focus();
        Answer {
            parcel,
            drawn: None,
        }
    }

    fn control(&mut self, call: &Call<'_>, compositor: &mut Compositor<'_, '_>) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            eprintln!(
                "window-manager: unknown node={} code={} uid={}",
                call.node, call.code, call.uid
            );
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE if self.window_id(call.node).is_none() => {
                reply.string(if call.node == self.root {
                    DESCRIPTOR
                } else {
                    SESSION
                });
            }
            _ => match self.dispatch(call, compositor) {
                Ok(parcel) => return parcel,
                Err(Refusal::Exception(exception, reason)) => {
                    eprintln!(
                        "window-manager: unanswered node={} code={} uid={} exception={exception} reason={reason:?}",
                        call.node, call.code, call.uid
                    );
                    reply.i32(exception).string(&reason).i32(0);
                }
            },
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    pub(super) fn released(&mut self, node: u64, windows: &mut WindowAuthority<'_>) {
        if let Some(at) = self.window_id(node) {
            return self.release_window_id(at);
        }
        let Some(index) = self.sessions.iter().position(|s| s.node == node) else {
            return;
        };
        self.windows.released(node, windows);
        let callback = self.sessions.swap_remove(index).callback;
        self.forget_last(callback, false);
    }

    fn forget_last(&self, callback: u32, died: bool) {
        if !self.sessions.iter().any(|s| s.callback == callback)
            && let Err(error) = self.app.forget(callback, died)
        {
            eprintln!("window-manager: release callback failed: {error}");
        }
    }

    pub(super) fn revoke(&mut self, windows: &mut WindowAuthority<'_>) {
        self.windows.revoke_all(windows);
        while !self.ids.is_empty() {
            self.release_window_id(0);
        }
        while let Some(session) = self.sessions.pop() {
            self.forget_last(session.callback, false);
        }
    }

    pub(super) fn died(&mut self, cookie: u64, windows: &mut WindowAuthority<'_>) {
        self.windows.died(cookie, windows);
        if let Some(s) = self
            .sessions
            .iter()
            .find(|s| u64::from(s.callback) == cookie)
        {
            self.windows.revoke_process(s.uid, s.pid, cookie);
        }
        // A dead window or callback retires every session of the process.
        // Release each distinct callback once, acknowledging only its own death.
        // Revocation is complete. Releasing windows and forgetting callbacks
        // leave the live prefix valid, but swap_remove brings in an unchecked session.
        let mut index = 0;
        while let Some(s) = self.sessions.get(index) {
            if self.windows.process(s.uid, s.pid).is_some() {
                index += 1;
                continue;
            }
            let session = self.sessions.swap_remove(index);
            self.windows.released(session.node, windows);
            self.forget_last(session.callback, u64::from(session.callback) == cookie);
        }
        self.sweep_window_ids(cookie);
    }

    pub(super) fn reply_flags(&self, node: u64, code: u32) -> u32 {
        let known = if node == self.root {
            matches!(
                code,
                OPEN_SESSION
                    | REPLACE_ACTIVITY
                    | PUSH_ACTIVITY
                    | PUSH_SEE_THROUGH
                    | POP_ACTIVITY
                    | POP_SEE_THROUGH
                    | CHANGE_LANGUAGE
                    | CHANGE_SIZE
                    | GET_CURRENT_ANIMATOR_SCALE
                    | SET_IN_TOUCH_MODE
                    | IS_IN_TOUCH_MODE
                    | HAS_NAVIGATION_BAR
                    | GET_WINDOW_INSETS
                    | IS_KEYGUARD_LOCKED
                    | PING
                    | INTERFACE
            )
        } else if self.window_id(node).is_some() {
            window_id::answers(code)
        } else {
            self.session(node).is_some()
                && matches!(
                    code,
                    PING | INTERFACE
                        | window_session::ADD_TO_DISPLAY_AS_USER
                        | window_session::REMOVE
                        | window_session::RELAYOUT
                        | window_session::RELAYOUT_ASYNC
                        | window_session::FINISH_DRAWING
                        | window_session::GET_WINDOW_ID
                        | window_session::SET_ON_BACK_INVOKED_CALLBACK_INFO
                        | window_session::UPDATE_REQUESTED_VISIBLE_TYPES
                        | window_session::ON_RECTANGLE_ON_SCREEN_REQUESTED
                        | window_session::REPORT_SYSTEM_GESTURE_EXCLUSION_CHANGED
                )
        };
        if known { 0 } else { STATUS_CODE }
    }
}

#[cfg(test)]
mod tests;
