//! The notification channels of the app, kept for the session, with the
//! rules of r1 `PreferencesHelper`. The user decides whether the app may post
//! (`POST_NOTIFICATIONS`). What it posts goes to the Notification Center of
//! the Mac through the launcher of the app. The app is not told what is
//! active: that needs the whole `Notification` back.

use crate::core::constants::units::KIB;

use super::{notification::Notice, *};
use crate::platforms::window_actions::Reply;
use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

const CANCEL_ALL: u32 = 1;
pub(crate) const ENQUEUE: u32 = 7;
const CANCEL_WITH_TAG: u32 = 8;
const ENABLED_FOR_PACKAGE: u32 = 19;
pub(super) const ENABLED: u32 = 20;
const CREATE_GROUPS: u32 = 30;
pub(super) const CREATE: u32 = 31;
pub(super) const GET: u32 = 43;
pub(super) const DELETE: u32 = 47;
pub(super) const LIST: u32 = 48;
const DELETE_GROUP: u32 = 53;
const GET_GROUP: u32 = 54;
pub(super) const LIST_GROUPS: u32 = 55;
const ACTIVE: u32 = 64;
pub(super) const APP_ACTIVE: u32 = 143;
pub(super) const SET_DELEGATE: u32 = 144;
pub(super) const GET_DELEGATE: u32 = 145;
pub(super) const FULL_SCREEN: u32 = 147;

const CHANNEL: &str = "android.app.NotificationChannel";
const GROUP: &str = "android.app.NotificationChannelGroup";
const SLICE: &str = "android.content.pm.ParceledListSlice";
/// `NotificationChannel.DEFAULT_CHANNEL_ID`.
const DEFAULT_CHANNEL: &str = "miscellaneous";
const UNSPECIFIED: i32 = -1000;
/// `PreferencesHelper.NOTIFICATION_CHANNEL_COUNT_LIMIT` and its groups.
const MAX_CHANNELS: usize = 5000;
const MAX_GROUPS: usize = 6000;
/// r1 hands a longer list over through a binder, which is not modelled.

const MAX_REPLY: usize = 128 * KIB as usize;
/// `NotificationManagerService.MAX_PACKAGE_NOTIFICATIONS`.
const MAX_ACTIVE: usize = 50;
/// `IMPORTANCE_DEFAULT`: from here on a notification makes itself noticed.
const NOTICEABLE: i32 = 3;

#[derive(Default)]
pub(super) struct Channels {
    pub(super) allowed: bool,
    /// `USE_FULL_SCREEN_INTENT`, which r1 grants when the app is installed.
    /// The alert of the Mac stays the same: r1 only opens the screen by
    /// itself while the device is locked or off.
    pub(super) full_screen: bool,
    channels: BTreeMap<String, Channel>,
    groups: BTreeMap<String, Group>,
    /// By tag and id. The number names it to the Mac and is never reused.
    active: BTreeMap<(Option<String>, i32), (u64, Notice)>,
    numbered: u64,
}

/// `NotificationChannel.writeToParcel`, in its order. The session neither
/// plays nor shows what `alerts` and `audio` hold, so they stay as sent.
#[derive(Clone, Debug, PartialEq)]
struct Channel {
    id: String,
    name: Option<String>,
    description: Option<String>,
    importance: i32,
    bypass_dnd: i32,
    lockscreen: i32,
    /// Sound, lights, vibration pattern and effect.
    alerts: Vec<u8>,
    locked_fields: i32,
    task_shown: i32,
    vibration: i32,
    badge: i32,
    deleted: i32,
    group: Option<String>,
    /// Audio attributes and light color.
    audio: Vec<u8>,
    blockable: i32,
    bubbles: i32,
    original_importance: i32,
    parent: Option<String>,
    conversation: Option<String>,
    demoted: i32,
    important_conversation: i32,
    deleted_time: i64,
    locked_default_app: i32,
}

#[derive(Clone, Debug, PartialEq)]
struct Group {
    id: String,
    name: String,
    description: Option<String>,
    blocked: i32,
    locked_fields: i32,
}
pub(super) use protocol::{known, skip_attributes, skip_sound};

mod protocol;
mod publication;

use protocol::{illegal, write_marked, write_slice};
use publication::withdraw;
