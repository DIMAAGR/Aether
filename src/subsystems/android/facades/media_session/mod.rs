//! `MediaSessionService` for the players of one app: a session keeps what the
//! player tells about itself, and each controller reads it, follows it and
//! asks the player to play, pause or seek. The service of r1 does the same
//! and adds what other apps and hardware keys want from a session.
use super::*;
use crate::android::{binder::host_service::push_binder, intent::Intent};

pub(super) const DESCRIPTOR: &str = "android.media.session.ISessionManager";
const SESSION: &str = "android.media.session.ISession";
const CONTROLLER: &str = "android.media.session.ISessionController";
const SESSION_CALLBACK: &str = "android.media.session.ISessionCallback";
const CONTROLLER_CALLBACK: &str = "android.media.session.ISessionControllerCallback";

// ISessionManager.aidl, Android 15 r1.
const CREATE_SESSION: u32 = 1;
const GET_SESSIONS: u32 = 2;
const ADD_SESSIONS_LISTENER: u32 = 10;
const REMOVE_SESSIONS_LISTENER: u32 = 11;
const IS_GLOBAL_PRIORITY_ACTIVE: u32 = 16;
const IS_TRUSTED: u32 = 23;
// ISession.aidl.
const SEND_EVENT: u32 = 1;
const GET_CONTROLLER: u32 = 2;
const SET_FLAGS: u32 = 3;
const SET_ACTIVE: u32 = 4;
const SET_MEDIA_BUTTON_RECEIVER: u32 = 5;
const SET_MEDIA_BUTTON_BROADCAST_RECEIVER: u32 = 6;
const SET_LAUNCH_PENDING_INTENT: u32 = 7;
const DESTROY_SESSION: u32 = 8;
const SET_METADATA: u32 = 9;
const SET_PLAYBACK_STATE: u32 = 10;
const RESET_QUEUE: u32 = 11;
const GET_BINDER_FOR_SET_QUEUE: u32 = 12;
const SET_QUEUE_TITLE: u32 = 13;
const SET_EXTRAS: u32 = 14;
const SET_RATING_TYPE: u32 = 15;
const SET_PLAYBACK_TO_LOCAL: u32 = 16;
// ISessionController.aidl.
const SEND_COMMAND: u32 = 1;
const SEND_MEDIA_BUTTON: u32 = 2;
const REGISTER_CALLBACK: u32 = 3;
const UNREGISTER_CALLBACK: u32 = 4;
const GET_PACKAGE_NAME: u32 = 5;
const GET_TAG: u32 = 6;
const GET_SESSION_INFO: u32 = 7;
const GET_LAUNCH_PENDING_INTENT: u32 = 8;
const GET_FLAGS: u32 = 9;
const PREPARE: u32 = 13;
const SEND_CUSTOM_ACTION: u32 = 31;
const GET_METADATA: u32 = 32;
const GET_PLAYBACK_STATE: u32 = 33;
const GET_QUEUE: u32 = 34;
const GET_QUEUE_TITLE: u32 = 35;
const GET_EXTRAS: u32 = 36;
const GET_RATING_TYPE: u32 = 37;
// ISessionCallback.aidl.
const ON_COMMAND: u32 = 1;
const ON_MEDIA_BUTTON_FROM_CONTROLLER: u32 = 3;
/// `prepare` to `sendCustomAction` are in the order of the callbacks from
/// `onPrepare` on, with the same arguments after the caller.
const CONTROL_TO_CALLBACK: u32 = PREPARE - 4;
// ISessionControllerCallback.aidl.
const ON_EVENT: u32 = 1;
const ON_SESSION_DESTROYED: u32 = 2;
const ON_PLAYBACK_STATE_CHANGED: u32 = 3;
const ON_METADATA_CHANGED: u32 = 4;
const ON_QUEUE_CHANGED: u32 = 5;
const ON_QUEUE_TITLE_CHANGED: u32 = 6;
const ON_EXTRAS_CHANGED: u32 = 7;

/// `ParcelableListBinder`, which has no interface token.
const SEND_LIST: u32 = 1;
const QUEUE_ITEM: &str = "android.media.session.MediaSession$QueueItem";

const FLAG_EXCLUSIVE_GLOBAL_PRIORITY: i32 = 1 << 16;
/// `PlaybackState`: fast-forwarding, playing and rewinding move the position.
const PLAYING: [i32; 3] = [3, 4, 5];
use crate::core::constants::android::intent::RECEIVER_FOREGROUND as FLAG_RECEIVER_FOREGROUND;

/// `SESSION_CREATION_LIMIT_PER_UID`.
const MAX_SESSIONS: usize = 100;
/// Sessions that ended and may still be asked about.
const MAX_ENDED: usize = 32;
const MAX_CONTROLLERS: usize = 64;
const MAX_QUEUE: i32 = 10_000;

/// The nodes of the sessions, never recycled: each one has its `ISession`,
/// its `ISessionController` and the binder that takes its queue.
const FIRST_NODE: u64 = ACCESSIBILITY_NODE + (1 << 20);
const PER_SESSION: u64 = 4;
const CONTROLLER_PART: u64 = 1;
const QUEUE_PART: u64 = 2;

#[derive(Default)]
struct Session {
    number: u64,
    ended: bool,
    callback: u32,
    tag: String,
    /// Typed objects as the player wrote them, with the word that says
    /// whether they are there.
    info: Vec<u8>,
    metadata: Vec<u8>,
    state: Vec<u8>,
    title: Vec<u8>,
    extras: Vec<u8>,
    duration: i64,
    /// The payloads of the queue, and the count while more of it comes.
    queue: Option<Vec<Vec<u8>>>,
    coming: Option<(usize, Vec<Vec<u8>>)>,
    flags: i32,
    rating: i32,
    launch: Option<u64>,
    controllers: Vec<u32>,
}

#[derive(Default)]
pub(super) struct Sessions {
    known: Vec<Session>,
    issued: u64,
}

mod playback;
mod protocol;
mod publication;

pub(super) use protocol::{descriptor, known, owns};
use protocol::{invalid, security, rest, told};
use playback::write_queue;

#[cfg(test)]
mod tests;
