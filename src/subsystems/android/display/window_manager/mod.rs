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

mod dispatch;
mod publication;
mod window_id;

pub(crate) use publication::publish;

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

/// Minimal launch projection for the dedicated compositor thread.
/// The activity owner can move on to bind while this waits for the token.
pub(crate) struct HostedWindows {
    pub(super) animator_scale: f32,
    publisher_pid: u32,
    process: Process,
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

#[cfg(test)]
mod tests;
