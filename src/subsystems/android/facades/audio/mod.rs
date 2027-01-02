//! The audio service of one session (r1 `AudioService`): the volume each
//! stream asks for and who holds the focus among the players of the app. No
//! output exists yet, so nothing plays, no route is connected and no player is
//! listed as active.
use super::*;

pub(super) const DESCRIPTOR: &str = "android.media.IAudioService";
const DISPATCHER: &str = "android.media.IAudioFocusDispatcher";
// IAudioService.aidl, Android 15 r1. The setter of the navigation repeat is
// not granted.
const TRACK_PLAYER: u32 = 1;
const PLAYER_ATTRIBUTES: u32 = 2;
const PLAYER_EVENT: u32 = 3;
const RELEASE_PLAYER: u32 = 4;
const PLAYER_SESSION_ID: u32 = 8;
const PORT_EVENT: u32 = 9;
const ADJUST_VOLUME: u32 = 10;
const ADJUST_VOLUME_WITH_ATTRIBUTION: u32 = 11;
const SET_VOLUME: u32 = 12;
const SET_VOLUME_WITH_ATTRIBUTION: u32 = 13;
const IS_STREAM_MUTE: u32 = 17;
const IS_MASTER_MUTE: u32 = 19;
const GET_VOLUME: u32 = 21;
const GET_MIN_VOLUME: u32 = 22;
const GET_MAX_VOLUME: u32 = 23;
const IS_MICROPHONE_MUTED: u32 = 36;
const GET_RINGER_MODE: u32 = 43;
const GET_MODE: u32 = 50;
pub(super) const PLAY_SOUND_EFFECT: u32 = 51;
const IS_SPEAKERPHONE_ON: u32 = 63;
const IS_BLUETOOTH_SCO_ON: u32 = 67;
const IS_BLUETOOTH_A2DP_ON: u32 = 69;
const REQUEST_FOCUS: u32 = 70;
const ABANDON_FOCUS: u32 = 71;
const UNREGISTER_FOCUS_CLIENT: u32 = 72;
const GET_CURRENT_FOCUS: u32 = 73;
const START_WATCHING_ROUTES: u32 = 87;
const REGISTER_PLAYBACK_CALLBACK: u32 = 127;
const UNREGISTER_PLAYBACK_CALLBACK: u32 = 128;
const GET_ACTIVE_PLAYBACK: u32 = 129;
const IS_MUSIC_ACTIVE: u32 = 175;
pub(super) const NAVIGATION_REPEAT_ENABLED: u32 = 182;
const IS_VOLUME_FIXED: u32 = 230;
const DISPATCH_FOCUS_CHANGE: u32 = 1;

const STREAM_RING: usize = 2;
const STREAM_MUSIC: usize = 3;
/// `STREAM_VOLUME_ALIAS_DEFAULT`, with the notifications apart from the ring.
const ALIAS: [usize; 12] = [0, 2, 2, 3, 4, 5, 6, 2, 2, 3, 3, 3];
const MIN: [i32; 12] = [1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0];
const MAX: [i32; 12] = [5, 7, 7, 15, 7, 7, 15, 7, 15, 15, 15, 15];
const DEFAULT: [i32; 12] = [4, 7, 5, 5, 6, 5, 7, 7, 5, 5, 5, 5];

// AudioManager.
const GAIN: i32 = 1;
const GAIN_TRANSIENT_MAY_DUCK: i32 = 3;
const GAIN_TRANSIENT_EXCLUSIVE: i32 = 4;
const LOSS: i32 = -1;
const LOSS_TRANSIENT: i32 = -2;
const LOSS_TRANSIENT_CAN_DUCK: i32 = -3;
const REQUEST_GRANTED: i32 = 1;
const REQUEST_FAILED: i32 = 0;
/// `AUDIOFOCUS_FLAG_LOCK` and `AUDIOFOCUS_FLAG_TEST` need a permission.
const APP_FOCUS_FLAGS: i32 = 0b11;
const RINGER_MODE_NORMAL: i32 = 2;
/// `MediaFocusControl.MAX_STACK_SIZE`.
const MAX_FOCUS: usize = 100;
use crate::core::constants::android::parcel::{
    AUDIO_ATTRIBUTES_FLATTEN_TAGS as FLATTEN_TAGS, AUDIO_ATTRIBUTES_NULL_BUNDLE as NULL_BUNDLE,
};
/// Only focus requests accept an attached AudioAttributes bundle.
const VALID_BUNDLE: i32 = 1980;

mod client;
mod volume;

pub(super) use client::{known, told};

/// `FocusRequester`.
struct Holder {
    client: String,
    gain: i32,
    flags: i32,
    callback: u32,
    dispatcher: Option<u32>,
    /// The loss it is under, or 0.
    lost: i32,
    notified: bool,
}

pub(super) struct Audio {
    volume: [i32; 12],
    muted: [bool; 12],
    /// The last one has the focus.
    stack: Vec<Holder>,
    players: i32,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            volume: DEFAULT,
            muted: [false; 12],
            stack: Vec::new(),
            players: 0,
        }
    }
}

#[cfg(test)]
mod tests;
