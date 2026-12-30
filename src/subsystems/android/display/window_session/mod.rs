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

use crate::core::constants::android::identity::PER_USER_RANGE;
use crate::core::constants::android::parcel::{
    EX_BAD_PARCELABLE, EX_ILLEGAL_ARGUMENT, EX_ILLEGAL_STATE, EX_SECURITY, EX_UNSUPPORTED_OPERATION,
};

mod creation;
mod dialog;
mod drawing;
mod layout;
mod protocol;
mod removal;
mod switching;
mod window;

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
use protocol::{client, finish, layout_params, malformed, refused, whole};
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
/// Global session budget for foreground, retained bases and dialogs.
pub(crate) const MAX_WINDOWS: usize = 8;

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

/// What the session shares with the compositor in its host service.
pub(super) struct Compositor<'s, 'a> {
    /// Borrowed from the interactive presenter's last confirmed base.
    pub(super) presented_base: Option<scene::LayerId>,
    pub(super) windows: &'s mut WindowAuthority<'a>,
    pub(super) display: DisplayConfiguration,
    /// The host service's next free node, the compositor's own counter.
    pub(super) next_node: &'s mut u64,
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

pub(super) struct Refusal {
    exception: i32,
    reason: String,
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

#[cfg(test)]
pub(super) mod tests;
