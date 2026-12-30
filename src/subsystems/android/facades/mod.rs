//! The QuickCore facades (AET-169 G10): system services an app calls while
//! it starts, whose r1 answer follows from what the regime does not have.
//! One host Binder service exports a node per facade.
//!
//! - `accessibility`: no accessibility service, UI automation or tracing,
//!   and the default secure settings, so the client state, the relevant
//!   events and the recommended timeouts are 0. The focus highlight keeps
//!   its r1 resources: 4 dp at the display density, `#bf39b500`.
//! - `input_method`: no input method is selected, so a start from a
//!   registered client gets `InputBindResult.NO_IME` through the client's
//!   `onStartInputResult`. IME tracing is off.
//! - `connectivity`: no global proxy, and the way out of the Mac as one wired
//!   network. Callbacks hear when it comes and goes
//!   and have nothing to report.
//! - `servicediscovery`: every request to the local network fails at once.
//! - `network_management`: an app may restate its own default cleartext
//!   policy, which changes nothing.
//! - `content`: observers of public immutable DeviceConfig and modeled settings.
//! - `input`: VelocityTracker consults the session's native boot strategy.
//!   The session exposes only its virtual keyboard. Injection stays unavailable.
//! - `audio`: r1 starts with navigation repeat disabled. UI feedback is
//!   one-way. The visual profile has no authorized playback device (ADR 071).
//! - `vibrator_manager`: virtual key feedback has no actuator on this profile.
//! - `clipboard`: the clip of this session. The host clipboard is not granted.
//! - `notification`: display or cancel a foreground text toast, and keep the
//!   channels of the app. `POST_NOTIFICATIONS` turns its notifications on,
//!   and the Mac still shows none.
//! - `appops`: the initial r1 mode of each op, for the app itself.
//! - `media_session`: what a player of the app tells about itself, for the
//!   controllers of the same app.
//! - `alarm`: alarms fire while the app runs. None wakes the Mac.
//! - `jobscheduler`: no job is accepted, pending or run.
//! - `shortcut`: no launcher shows or pins a shortcut, so none is kept.
//! - `appwidget`: no launcher shows a widget, so no provider has one.
//! - `uri_grants`: the documents the user chose, kept by the activity
//!   authority.
//! - `voice_interaction`: no voice interaction service receives activity
//!   events.
//!
//! The rest of each interface is refused with
//! `UnsupportedOperationException` and logged as `unanswered`, and so is a
//! call these answers would not describe faithfully.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
mod absent;
pub mod accounts;
mod alarm;
mod app_ops;
mod audio;
mod channels;
mod clipboard;
mod connectivity;
pub(crate) mod content;
mod discovery;
mod jobs;
mod keyboard;
mod media_session;
mod notification;
mod power;
mod sensors;
mod shortcuts;
mod spelling;
mod toast;
mod widgets;
pub(crate) use channels::ENQUEUE as ENQUEUE_NOTIFICATION;
pub(crate) use connectivity::{Capabilities, NetworkGrants};
pub(crate) use toast::ToastAction;

mod dispatch;
mod offers;
mod state;

use offers::{descriptor, pixel_size};
use state::virtual_key_feedback;

mod virtual_keys;
use super::{
    activity::authority::App,
    binder::{
        Parcel, STATUS_CODE, bundle,
        host_service::{Call, push_binder},
        refusal::note,
        wire::{Reader, Writer},
    },
    settings::SettingsAuthority,
};
use crate::platforms::window_actions::Reply;
pub(crate) use alarm::{ExactAlarms, Now};
use std::io;

pub(crate) const ACCESSIBILITY: &str = "android.view.accessibility.IAccessibilityManager";
pub(crate) const INPUT_METHOD: &str = "com.android.internal.view.IInputMethodManager";
pub(crate) const CONNECTIVITY: &str = "android.net.IConnectivityManager";
pub(crate) const NETWORK_MANAGEMENT: &str = "android.os.INetworkManagementService";
pub(crate) const VOICE_INTERACTION: &str =
    "com.android.internal.app.IVoiceInteractionManagerService";
const INPUT: &str = "android.hardware.input.IInputManager";
const GET_VELOCITY_TRACKER_STRATEGY: u32 = 1;
const SET_POINTER_ICON: u32 = 36;
const REGISTER_INPUT_DEVICES_CHANGED_LISTENER: u32 = 24;
const AUDIO: &str = audio::DESCRIPTOR;
const INPUT_METHOD_CLIENT: &str = "com.android.internal.inputmethod.IInputMethodClient";

/// The nodes this service exports, one per facade.
pub(crate) const ACCESSIBILITY_NODE: u64 = super::activity::authority::FIRST_FACADE_NODE;
pub(crate) const INPUT_METHOD_NODE: u64 = ACCESSIBILITY_NODE + 1;
pub(crate) const CONNECTIVITY_NODE: u64 = ACCESSIBILITY_NODE + 2;
pub(crate) const NETWORK_MANAGEMENT_NODE: u64 = ACCESSIBILITY_NODE + 3;
pub(crate) const VOICE_INTERACTION_NODE: u64 = ACCESSIBILITY_NODE + 4;

const VIBRATOR_MANAGER: &str = "android.os.IVibratorManagerService";
const PERFORM_HAPTIC_FEEDBACK: u32 = 9;
const VIRTUAL_KEY: i32 = 1;
const VIBRATOR_MANAGER_NODE: u64 = ACCESSIBILITY_NODE + 8;
pub(crate) const CONTENT_NODE: u64 = ACCESSIBILITY_NODE + 7;
const INPUT_NODE: u64 = ACCESSIBILITY_NODE + 6;
const AUDIO_NODE: u64 = ACCESSIBILITY_NODE + 5;
pub(crate) const NOTIFICATION_NODE: u64 = ACCESSIBILITY_NODE + 10;
const CLIPBOARD_NODE: u64 = ACCESSIBILITY_NODE + 9;
pub(crate) const APP_OPS_NODE: u64 = ACCESSIBILITY_NODE + 11;
/// Answered by the activity authority, which runs the services.
pub(crate) const JOBS_NODE: u64 = ACCESSIBILITY_NODE + 12;
pub(crate) const ALARM_NODE: u64 = ACCESSIBILITY_NODE + 13;
const POWER_NODE: u64 = ACCESSIBILITY_NODE + 14;
pub(crate) const DEVICE_IDLE_NODE: u64 = ACCESSIBILITY_NODE + 15;
const THERMAL_NODE: u64 = ACCESSIBILITY_NODE + 16;
const SHORTCUT_NODE: u64 = ACCESSIBILITY_NODE + 17;
/// Answered by the documents of the activity authority.
pub(crate) const URI_GRANTS_NODE: u64 = ACCESSIBILITY_NODE + 18;
const APP_WIDGET_NODE: u64 = ACCESSIBILITY_NODE + 20;
/// Answered by the activity authority, which owns the languages of the app.
pub(crate) const LOCALE_NODE: u64 = ACCESSIBILITY_NODE + 21;
/// `IAlarmCompleteListener`, named only to an alarm listener.
const ALARM_COMPLETE_NODE: u64 = ACCESSIBILITY_NODE + 19;
/// Answered by the activity authority, which owns the configuration.
pub(crate) const UI_MODE_NODE: u64 = ACCESSIBILITY_NODE + 25;
const SPELLING_NODE: u64 = ACCESSIBILITY_NODE + 26;
const SENSOR_NODE: u64 = ACCESSIBILITY_NODE + 27;
const MEDIA_SESSION_NODE: u64 = ACCESSIBILITY_NODE + 29;
/// Answered by the activity authority, which knows the other apps.
pub(crate) const PERMISSION_CHECKER_NODE: u64 = ACCESSIBILITY_NODE + 28;
pub(crate) const PERMISSION_CHECKER: &str = "android.permission.IPermissionChecker";
const DISCOVERY_NODE: u64 = ACCESSIBILITY_NODE + 30;
pub(crate) const ACCOUNT_NODE: u64 = ACCESSIBILITY_NODE + 31;
/// Answered by the activity authority, which has the way to the window.
pub(crate) const WEB_UPDATE_NODE: u64 = ACCESSIBILITY_NODE + 32;
/// One node for each client of the discovery.
const FIRST_CONNECTOR_NODE: u64 = ACCESSIBILITY_NODE + 256;
/// One node for each service of `absent`.
const FIRST_ABSENT_NODE: u64 = ACCESSIBILITY_NODE + 64;
pub(crate) const UI_MODE: &str = "android.app.IUiModeManager";
/// Answered by the permission requests of the activity authority.
pub(crate) const PERMISSION_MANAGER_NODE: u64 = ACCESSIBILITY_NODE + 24;
pub(crate) const PERMISSION_MANAGER: &str = "android.permission.IPermissionManager";
pub(crate) const URI_GRANTS: &str = "android.app.IUriGrantsManager";
pub(crate) const LOCALE: &str = "android.app.ILocaleManager";
// All are local objects. Publication creates neither a network nor
// an input method. Non-default settings remove only the affected offer.
#[derive(Clone, Copy, Default)]
pub(crate) struct Profile {
    ime_selected: bool,
    custom_accessibility: bool,
    global_proxy: bool,
    voice_selected: bool,
    sound_effects: bool,
}

const NUM_SOUND_EFFECTS: i32 = 16;

// IAccessibilityManager.
const ADD_CLIENT: u32 = 3;
const GET_ENABLED_ACCESSIBILITY_SERVICE_LIST: u32 = 6;
const GET_RECOMMENDED_TIMEOUT_MILLIS: u32 = 19;
const GET_FOCUS_STROKE_WIDTH: u32 = 25;
const GET_FOCUS_COLOR: u32 = 26;
// IInputMethodManager.
const ADD_INPUT_METHOD_CLIENT: u32 = 1;
const START_INPUT_OR_WINDOW_GAINED_FOCUS_ASYNC: u32 = 13;
const GET_IME_TRACKER_SERVICE: u32 = 36;
const IS_IME_TRACE_ENABLED: u32 = 25;
/// The current method, the lists of methods and subtypes in both forms, and
/// the current and last subtypes. No method is installed.
const INPUT_METHOD_LISTS: [u32; 8] = [2, 3, 4, 5, 6, 7, 8, 17];
// IInputMethodClient.
const ON_START_INPUT_RESULT: u32 = 2;
// IConnectivityManager.
const GET_PROXY_FOR_NETWORK: u32 = 32;
// INetworkManagementService.
const SET_UID_CLEARTEXT_NETWORK_POLICY: u32 = 31;
// IVoiceInteractionManagerService, one-way.
const NOTIFY_ACTIVITY_EVENT_CHANGED: u32 = 51;

/// `R.dimen.accessibility_focus_highlight_stroke_width`, in dp.
const FOCUS_STROKE_WIDTH_DP: f32 = 4.0;
/// `R.color.accessibility_focus_highlight_color`.
const FOCUS_COLOR: u32 = 0xbf39_b500;
/// `UserHandle.USER_CURRENT` and `USER_CURRENT_OR_SELF`.
const USER_CURRENT: i32 = -2;
const USER_CURRENT_OR_SELF: i32 = -3;
/// `StrictMode.NETWORK_POLICY_ACCEPT`.
const NETWORK_POLICY_ACCEPT: i32 = 0;
/// `InputBindResult.ResultCode.ERROR_NO_IME`.
const ERROR_NO_IME: i32 = 6;
/// What follows the editor in `startInputOrWindowGainedFocusAsync`: the
/// target SDK, the user, the non-null `ImeOnBackInvokedDispatcher` and its
/// `ResultReceiver` binder, and the start sequence.
const START_INPUT_TAIL: usize = 4 + 4 + 4 + 4 + 28 + 4;
/// Input method clients kept at once: one per process and display.
const MAX_CLIENTS: usize = 16;

const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;
const UNKNOWN_TRANSACTION: i32 = -74;
const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_ARGUMENT: i32 = -3;
const EX_NULL_POINTER: i32 = -4;
const EX_ILLEGAL_STATE: i32 = -5;
const EX_UNSUPPORTED_OPERATION: i32 = -7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Client {
    uid: u32,
    pid: u32,
    handle: u32,
}

pub(crate) struct Facades<'a, A: App> {
    app: &'a A,
    profile: Profile,
    density_dpi: u32,
    clients: Vec<Client>,
    // r1 keeps one listener per calling PID. This authority admits a single
    // process, with no hotplug in the visual profile.
    device_listener: Option<u32>,
    toast: Option<toast::Visible>,
    channels: channels::Channels,
    alarms: alarm::Alarms,
    wake_lock: bool,
    all_files: bool,
    install_packages: bool,
    battery_optimization: bool,
    observers: std::collections::BTreeSet<u32>,
    uri_observers: Vec<content::UriObserver>,
    authorities: std::collections::BTreeSet<String>,
    clipboard: clipboard::Clipboard,
    accounts: accounts::Accounts,
    account_listeners: accounts::Listeners,
    account_types: std::sync::Arc<[crate::android::package::authenticator::Registered]>,
    media: media_session::Sessions,
    audio: audio::Audio,
    networks: connectivity::Networks,
    discovery: discovery::Discovery,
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

impl<'a, A: App> Facades<'a, A> {
    #[cfg(test)]
    pub(crate) fn answer(
        &mut self,
        package: &str,
        settings: Option<&SettingsAuthority>,
        call: &Call<'_>,
    ) -> Parcel {
        self.answer_with_toast(package, settings, call, |_| Ok(false))
    }
}

#[cfg(test)]
mod tests;
