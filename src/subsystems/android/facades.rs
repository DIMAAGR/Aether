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
mod virtual_keys;
use super::{
    activity::authority::App,
    binder::{
        Parcel, STATUS_CODE, bundle,
        host_service::{Call, push_binder},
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

impl Profile {
    #[cfg(feature = "keystore")]
    pub(crate) fn read(
        secure: &super::settings::Store,
        global: &super::settings::Store,
        system: &super::settings::Store,
        ime_selected: bool,
    ) -> Self {
        let configured = |store: &super::settings::Store, key: &str| {
            store.get(key).is_some_and(|v| !v.is_empty())
        };
        Self {
            ime_selected,
            sound_effects: system
                .int_setting("sound_effects_enabled", 0)
                .is_ok_and(|n| n != 0),
            custom_accessibility: configured(secure, "enabled_accessibility_services")
                || [
                    "accessibility_enabled",
                    "touch_exploration_enabled",
                    "accessibility_interactive_ui_timeout_ms",
                    "accessibility_non_interactive_ui_timeout_ms",
                ]
                .iter()
                .any(|key| {
                    secure
                        .get(key)
                        .is_some_and(|v| !v.is_empty() && v != [u16::from(b'0')])
                }),
            global_proxy: [
                "global_http_proxy_host",
                "global_proxy_pac_url",
                "http_proxy",
            ]
            .iter()
            .any(|key| configured(global, key)),
            voice_selected: configured(secure, "voice_interaction_service"),
        }
    }

    pub(crate) fn offers(self) -> impl Iterator<Item = (&'static str, u64)> {
        [
            ("accessibility", ACCESSIBILITY_NODE),
            ("input_method", INPUT_METHOD_NODE),
            ("connectivity", CONNECTIVITY_NODE),
            ("network_management", NETWORK_MANAGEMENT_NODE),
            ("voiceinteraction", VOICE_INTERACTION_NODE),
            ("audio", AUDIO_NODE),
            ("input", INPUT_NODE),
            ("content", CONTENT_NODE),
            ("vibrator_manager", VIBRATOR_MANAGER_NODE),
            ("clipboard", CLIPBOARD_NODE),
            ("notification", NOTIFICATION_NODE),
            ("appops", APP_OPS_NODE),
            ("jobscheduler", JOBS_NODE),
            ("alarm", ALARM_NODE),
            ("power", POWER_NODE),
            ("deviceidle", DEVICE_IDLE_NODE),
            ("thermalservice", THERMAL_NODE),
            ("shortcut", SHORTCUT_NODE),
            ("appwidget", APP_WIDGET_NODE),
            ("uri_grants", URI_GRANTS_NODE),
            ("locale", LOCALE_NODE),
            ("permissionmgr", PERMISSION_MANAGER_NODE),
            ("uimode", UI_MODE_NODE),
            ("textservices", SPELLING_NODE),
            ("sensorservice", SENSOR_NODE),
            ("media_session", MEDIA_SESSION_NODE),
            ("permission_checker", PERMISSION_CHECKER_NODE),
            ("servicediscovery", DISCOVERY_NODE),
            ("account", ACCOUNT_NODE),
            ("webviewupdate", WEB_UPDATE_NODE),
        ]
        .into_iter()
        .chain(absent::offers())
        .filter(move |&(_, node)| self.supports(node))
    }

    fn supports(self, node: u64) -> bool {
        match node {
            ACCESSIBILITY_NODE => !self.custom_accessibility,
            INPUT_METHOD_NODE => !self.ime_selected,
            CONNECTIVITY_NODE => !self.global_proxy,
            NETWORK_MANAGEMENT_NODE
            | AUDIO_NODE
            | INPUT_NODE
            | CONTENT_NODE
            | VIBRATOR_MANAGER_NODE
            | CLIPBOARD_NODE
            | NOTIFICATION_NODE
            | APP_OPS_NODE
            | JOBS_NODE
            | ALARM_NODE
            | POWER_NODE
            | DEVICE_IDLE_NODE
            | THERMAL_NODE
            | SHORTCUT_NODE
            | URI_GRANTS_NODE
            | ALARM_COMPLETE_NODE
            | APP_WIDGET_NODE
            | LOCALE_NODE
            | UI_MODE_NODE
            | SPELLING_NODE
            | SENSOR_NODE
            | MEDIA_SESSION_NODE
            | DISCOVERY_NODE
            | ACCOUNT_NODE
            | WEB_UPDATE_NODE
            | PERMISSION_CHECKER_NODE
            | PERMISSION_MANAGER_NODE => true,
            VOICE_INTERACTION_NODE => !self.voice_selected,
            _ => {
                media_session::owns(node)
                    || discovery::owns(node)
                    || absent::descriptor(node).is_some()
            }
        }
    }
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

/// `TypedValue.complexToDimensionPixelSize` for a dimension in dp.
fn pixel_size(dp: f32, density_dpi: u32) -> i32 {
    let pixels = dp * (density_dpi as f32 / 160.0);
    let rounded = (pixels + 0.5) as i32;
    if rounded == 0 && dp > 0.0 { 1 } else { rounded }
}

/// An `IInputMethodClient` its process registered with `addClient`.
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

// IVibratorManagerService.aidl r1, one-way. ActivityAuthority validated the
// session UID and SID. The attribution in the parcel grants no authority.
// With no actuator there is no vibration to start, retain or cancel.
fn virtual_key_feedback(call: &Call<'_>, package: &str) -> io::Result<bool> {
    let mut request = Reader::new(call.parcel);
    request.interface(VIBRATOR_MANAGER)?;
    if !call.objects.is_empty()
        || u32::try_from(request.i32()?).ok() != Some(call.uid)
        || request.i32()? != 0 // default device
        || request.string()? != package
        || request.i32()? != VIRTUAL_KEY
        || !matches!(request.i32()?, 0 | 1)
    // always
    {
        return Ok(false);
    }
    request.nullable_string()?; // caller's diagnostic reason, never logged
    Ok(request.i32()? == 0 && request.is_empty()) // not an IME
}

fn descriptor(node: u64) -> Option<&'static str> {
    match node {
        ACCESSIBILITY_NODE => Some(ACCESSIBILITY),
        INPUT_METHOD_NODE => Some(INPUT_METHOD),
        CONNECTIVITY_NODE => Some(CONNECTIVITY),
        NETWORK_MANAGEMENT_NODE => Some(NETWORK_MANAGEMENT),
        VOICE_INTERACTION_NODE => Some(VOICE_INTERACTION),
        AUDIO_NODE => Some(AUDIO),
        INPUT_NODE => Some(INPUT),
        CONTENT_NODE => Some(content::DESCRIPTOR),
        VIBRATOR_MANAGER_NODE => Some(VIBRATOR_MANAGER),
        CLIPBOARD_NODE => Some(clipboard::DESCRIPTOR),
        NOTIFICATION_NODE => Some(toast::DESCRIPTOR),
        APP_OPS_NODE => Some(app_ops::DESCRIPTOR),
        JOBS_NODE => Some(jobs::DESCRIPTOR),
        ALARM_NODE => Some(alarm::DESCRIPTOR),
        POWER_NODE => Some(power::DESCRIPTOR),
        DEVICE_IDLE_NODE => Some(power::IDLE_DESCRIPTOR),
        THERMAL_NODE => Some(power::THERMAL_DESCRIPTOR),
        SHORTCUT_NODE => Some(shortcuts::DESCRIPTOR),
        APP_WIDGET_NODE => Some(widgets::DESCRIPTOR),
        URI_GRANTS_NODE => Some(URI_GRANTS),
        LOCALE_NODE => Some(LOCALE),
        ALARM_COMPLETE_NODE => Some(alarm::COMPLETE),
        PERMISSION_MANAGER_NODE => Some(PERMISSION_MANAGER),
        UI_MODE_NODE => Some(UI_MODE),
        PERMISSION_CHECKER_NODE => Some(PERMISSION_CHECKER),
        SPELLING_NODE => Some(spelling::DESCRIPTOR),
        SENSOR_NODE => Some(sensors::DESCRIPTOR),
        MEDIA_SESSION_NODE => Some(media_session::DESCRIPTOR),
        DISCOVERY_NODE => Some(discovery::DESCRIPTOR),
        ACCOUNT_NODE => Some(accounts::DESCRIPTOR),
        WEB_UPDATE_NODE => Some(super::activity::authority::WEB_UPDATE_DESCRIPTOR),
        _ if discovery::owns(node) => Some(discovery::CONNECTOR),
        _ if media_session::owns(node) => media_session::descriptor(node),
        _ if node >= FIRST_ABSENT_NODE => absent::descriptor(node),
        _ => None,
    }
}

/// `InputBindResult.NO_IME` and the sequence of the start it answers.
fn no_ime(start_input_seq: i32) -> Parcel {
    let mut writer = Writer::default();
    writer
        .interface(INPUT_METHOD_CLIENT)
        .i32(1)
        .i32(ERROR_NO_IME);
    // No input method: a null strong binder.
    writer.null_binder();
    // No accessibility sessions, no channel, no id, sequence -1, and the
    // spell checker is not suppressed.
    writer.i32(-1).i32(0).i32(-1).i32(-1).i32(0);
    writer.i32(start_input_seq);
    Parcel::new(writer.bytes, Vec::new())
}

impl<'a, A: App> Facades<'a, A> {
    pub(crate) fn new(app: &'a A, density_dpi: u32, profile: Profile) -> Self {
        Self {
            app,
            profile,
            density_dpi,
            clients: Vec::new(),
            device_listener: None,
            toast: None,
            channels: Default::default(),
            alarms: Default::default(),
            wake_lock: false,
            all_files: false,
            install_packages: false,
            battery_optimization: false,
            observers: Default::default(),
            uri_observers: Vec::new(),
            authorities: Default::default(),
            clipboard: Default::default(),
            media: Default::default(),
            audio: Default::default(),
            networks: Default::default(),
            discovery: Default::default(),
            accounts: Default::default(),
            account_listeners: Default::default(),
            account_types: Default::default(),
        }
    }

    /// What the installed permissions let the package ask for.
    pub(crate) fn with_grants(mut self, exact_alarms: ExactAlarms, wake_lock: bool) -> Self {
        self.alarms.exact = exact_alarms;
        self.wake_lock = wake_lock;
        self
    }

    pub(crate) fn with_full_screen_intents(mut self, allowed: bool) -> Self {
        self.channels.full_screen = allowed;
        self
    }

    /// The user allowed `MANAGE_EXTERNAL_STORAGE` before the session.
    pub(crate) fn with_all_files(mut self, allowed: bool) -> Self {
        self.all_files = allowed;
        self
    }

    /// The user allowed `REQUEST_INSTALL_PACKAGES` ("Permitir desta fonte").
    pub(crate) fn with_install_packages(mut self, allowed: bool) -> Self {
        self.install_packages = allowed;
        self
    }

    /// The user exempted this app from battery optimizations ("Sem restrições").
    pub(crate) fn with_battery_optimization(mut self, allowed: bool) -> Self {
        self.battery_optimization = allowed;
        self
    }

    pub(crate) fn with_network(mut self, grants: NetworkGrants) -> Self {
        self.discovery.allowed = grants.internet;
        self.networks.grants = grants;
        self
    }

    /// Tell the callbacks of the app what changed in its network.
    pub(crate) fn tell_network_callbacks(&mut self) {
        self.networks.tell(self.app);
    }

    /// Whether the network of now has what is asked.
    pub(crate) fn network_has(&self, asked: &Capabilities) -> bool {
        self.networks.has(asked)
    }

    /// The network, as the app may be told of it.
    pub(crate) fn network_id(&self) -> Option<i32> {
        self.networks.shown()
    }

    /// Hear of the changes of the network for the jobs too.
    pub(crate) fn follow_network(&mut self, wanted: bool) {
        self.networks.follow(wanted);
    }

    /// Ready when the network may have changed. None when nobody asked.
    pub(crate) fn network_signal(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        self.networks.signal()
    }

    /// Tell the listeners whose alarm is due and return the PendingIntents.
    pub(crate) fn due_alarms(&mut self) -> io::Result<Vec<u64>> {
        let mut senders = Vec::new();
        for target in self.alarms.due(alarm::Now::read()?) {
            match target {
                alarm::Target::Sender(node) => senders.push(node),
                alarm::Target::Listener(handle) => alarm::notify(self.app, handle),
            }
        }
        Ok(senders)
    }

    pub(crate) fn next_alarm(&self) -> io::Result<Option<std::time::Instant>> {
        Ok(self.alarms.next(alarm::Now::read()?))
    }

    /// `areNotificationsEnabled`, which follows a live permission.
    pub(crate) fn allow_notifications(&mut self, allowed: bool) {
        self.channels.allowed = allowed;
    }

    /// The notification of a service that runs in the foreground.
    pub(crate) fn post_service(
        &mut self,
        id: i32,
        request: &mut Reader<'_>,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Result<(), (i32, String)> {
        (self.channels.post_service(id, request, present))
            .map_err(|Refusal::Exception(code, reason)| (code, reason))
    }

    pub(crate) fn end_service(
        &mut self,
        id: i32,
        remove: bool,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) {
        self.channels.end_service(id, remove, present);
    }

    /// The sender behind what the user did with a notification.
    pub(crate) fn notice_answered(&mut self, reply: Reply) -> Option<u64> {
        self.channels.answered(reply)
    }

    /// The user allowed `SCHEDULE_EXACT_ALARM`.
    pub(crate) fn allow_all_files(&mut self) {
        self.all_files = true;
    }

    pub(crate) fn set_install_packages(&mut self, allowed: bool) {
        self.install_packages = allowed;
    }

    pub(crate) fn set_battery_optimization(&mut self, allowed: bool) {
        self.battery_optimization = allowed;
    }

    pub(crate) fn allow_exact_alarms(&mut self) {
        self.alarms.exact.granted = true;
    }

    pub(crate) fn release(&mut self) -> io::Result<()> {
        let mut result = match self.device_listener.take() {
            Some(handle) => self.app.forget(handle, false),
            None => Ok(()),
        };
        if let Some(toast) = self.toast.take() {
            result = result.and(toast.release(self.app));
        }
        result = result.and(self.clipboard.release(self.app));
        result = result.and(self.media.release(self.app));
        result = result.and(self.audio.release(self.app));
        result = result.and(self.networks.release(self.app));
        result = result.and(self.discovery.release(self.app));
        self.alarms.clear(self.app);
        self.uri_observers.clear();
        for handle in std::mem::take(&mut self.observers) {
            result = result.and(self.app.forget(handle, false));
        }
        for client in self.clients.drain(..) {
            result = result.and(self.app.forget(client.handle, false));
        }
        result
    }

    fn register_device_listener(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let offset = request.position();
        let handle = request.nullable_handle().map_err(malformed)?;
        finish(request)?;
        let handle = handle.ok_or_else(|| {
            Refusal::Exception(EX_NULL_POINTER, "listener must not be null".into())
        })?;
        if handle == 0 || call.objects != [offset] {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        if self.device_listener.is_some() {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "The calling process has already registered an InputDevicesChangedListener.".into(),
            ));
        }
        self.app.watch(handle).map_err(|error| {
            eprintln!("facades: device listener watch failed: {error}");
            unanswered("device listener not watched")
        })?;
        self.device_listener = Some(handle);
        Ok(())
    }

    fn add_input_method_client(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let handle = request.handle().map_err(malformed)?;
        let _input_connection = request.nullable_binder_token().map_err(malformed)?;
        let _self_reported_display_id = request.i32().map_err(malformed)?;
        finish(request)?;
        if self.clients.iter().any(|client| client.handle == handle) {
            return Err(unanswered("client already added"));
        }
        if self.clients.len() == MAX_CLIENTS {
            return Err(unanswered("too many input method clients"));
        }
        if let Err(error) = self.app.watch(handle) {
            eprintln!("facades: input method client watch failed: {error}");
            return Err(unanswered("client not watched"));
        }
        self.clients.push(Client {
            uid: call.uid,
            pid: call.pid,
            handle,
        });
        Ok(())
    }

    /// The editor and the input connections are not read: no input method
    /// receives them. What decides the answer is at both ends.
    fn start_input(&self, call: &Call<'_>, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let _reason = request.i32().map_err(malformed)?;
        let handle = request.handle().map_err(malformed)?;
        let window = request.nullable_binder_token().map_err(malformed)?;
        let _start_input_flags = request.i32().map_err(malformed)?;
        let _soft_input_mode = request.i32().map_err(malformed)?;
        let _window_flags = request.i32().map_err(malformed)?;
        let editor = request.i32().map_err(malformed)? != 0;
        let between = request
            .remaining()
            .checked_sub(START_INPUT_TAIL)
            .ok_or_else(|| malformed(io::ErrorKind::InvalidData.into()))?;
        request.take(between).map_err(malformed)?;
        let _target_sdk = request.i32().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        let dispatcher = request.i32().map_err(malformed)?;
        let receiver = request.i32().map_err(malformed)?;
        request.binder_token().map_err(malformed)?;
        let start_input_seq = request.i32().map_err(malformed)?;
        finish(request)?;
        if dispatcher != 1 || receiver != 1 {
            return Err(malformed(io::ErrorKind::InvalidData.into()));
        }
        let client = Client {
            uid: call.uid,
            pid: call.pid,
            handle,
        };
        if !self.clients.contains(&client) {
            return Err(unanswered("unknown input method client"));
        }
        // Other users, a missing window and a missing editor take other
        // r1 paths.
        if user != 0 || !window || !editor {
            return Err(unanswered("start input without window, editor or user 0"));
        }
        if let Err(error) = self
            .app
            .send(handle, ON_START_INPUT_RESULT, no_ime(start_input_seq))
        {
            eprintln!("facades: onStartInputResult failed: {error}");
        }
        Ok(())
    }

    fn sound_effect(&self, call: &Call<'_>) -> Result<(), Refusal> {
        let mut request = Reader::new(call.parcel);
        request.interface(AUDIO).map_err(malformed)?;
        let effect = request.i32().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(&request)?;
        if !call.objects.is_empty()
            || !matches!(user, USER_CURRENT | 0)
            || !(0..NUM_SOUND_EFFECTS).contains(&effect)
        {
            return Err(unanswered("sound effect outside the visual profile"));
        }
        if self.profile.sound_effects {
            // A one-way request has no success reply. Keep the missing
            // output capability visible without starting an audio stack.
            eprintln!("audio: no output for UI effect={effect} uid={}", call.uid);
        }
        Ok(())
    }

    fn dispatch(
        &mut self,
        settings: Option<&SettingsAuthority>,
        call: &Call<'_>,
        package: &str,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Result<Parcel, Refusal> {
        if media_session::owns(call.node) {
            return self.media.answer_session(self.app, call, package);
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let mut reply = Writer::default();
        let descriptor =
            descriptor(call.node).ok_or_else(|| unanswered(format!("node {}", call.node)))?;
        request
            .interface(descriptor)
            .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
        reply.i32(0);
        match (call.node, call.code) {
            (NOTIFICATION_NODE, code) if channels::known(code) => {
                self.channels
                    .answer(call, package, &mut request, &mut reply, present)?;
            }
            (APP_OPS_NODE, _) => {
                app_ops::answer(
                    call,
                    package,
                    self.all_files,
                    self.install_packages,
                    &mut request,
                    &mut reply,
                )?
            }
            (DISCOVERY_NODE, _) => {
                let mut offsets = Vec::new();
                self.discovery
                    .connect(self.app, &mut request, &mut reply, &mut offsets)?;
                return Ok(Parcel::new(reply.bytes, offsets));
            }
            (node, _) if discovery::owns(node) => {
                self.discovery.answer(self.app, call, &mut request)?;
            }
            (ACCOUNT_NODE, _) => {
                let types = self.account_types.clone();
                accounts::answer(
                    &mut self.accounts,
                    &mut self.account_listeners,
                    &types,
                    call,
                    package,
                    &mut request,
                    &mut reply,
                )?;
            }
            (node, _) if node >= FIRST_ABSENT_NODE => {
                absent::answer(self.wake_lock, call, &mut reply)?
            }
            (SENSOR_NODE, _) => sensors::answer(call, &mut request)?,
            (MEDIA_SESSION_NODE, _) => {
                return self.media.answer(self.app, call, package, &mut request);
            }
            (SPELLING_NODE, _) => spelling::answer(call, &mut request, &mut reply)?,
            (SHORTCUT_NODE, _) => shortcuts::answer(call, package, &mut request, &mut reply)?,
            (APP_WIDGET_NODE, _) => widgets::answer(call, package, &mut request, &mut reply)?,
            (ALARM_NODE, _) => {
                let mut offsets = Vec::new();
                alarm::answer(
                    &mut self.alarms,
                    self.app,
                    call,
                    package,
                    &mut request,
                    &mut reply,
                    &mut offsets,
                )?;
                return Ok(Parcel::new(reply.bytes, offsets));
            }
            // The listener ran. No wake lock waits for it.
            (ALARM_COMPLETE_NODE, _) => {}
            (POWER_NODE | DEVICE_IDLE_NODE | THERMAL_NODE, _) => power::answer(
                self.wake_lock,
                self.battery_optimization,
                call,
                package,
                &mut request,
                &mut reply,
            )?,
            (NOTIFICATION_NODE, _) => {
                self.text_toast(call, package, &mut request, &mut reply, present)?
            }
            (CLIPBOARD_NODE, _) => {
                self.clipboard
                    .answer(self.app, call, package, &mut request, &mut reply)?;
            }
            (CONTENT_NODE, content::REGISTER | content::UNREGISTER) => {
                self.observer(settings, call, &mut request)?
            }
            (CONTENT_NODE, content::NOTIFY) => self.notify(call)?,
            (INPUT_NODE, REGISTER_INPUT_DEVICES_CHANGED_LISTENER) => {
                self.register_device_listener(call, &mut request)?;
            }
            (INPUT_NODE, keyboard::DEVICE | keyboard::IDS | keyboard::HAS_KEYS) => {
                keyboard::query(call, &mut request, &mut reply)?;
            }
            (INPUT_NODE, SET_POINTER_ICON) => {
                // The Mac owns the pointer. False: no icon was applied. The only
                // object is the token of the window that asked.
                if call.objects.len() > 1 {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                reply.i32(0);
            }
            (INPUT_NODE, GET_VELOCITY_TRACKER_STRATEGY) => {
                finish(&request)?;
                if !call.objects.is_empty() {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                // The boot snapshot is immutable. Resolve only this key, on demand.
                let config = settings
                    .map(|s| &s.config)
                    .ok_or_else(|| unanswered("missing boot configuration"))?;
                match config.velocity_tracker_strategy() {
                    Some(units) => {
                        // Exception, length, UTF-16 terminator and Parcel alignment.
                        if units.len() > (super::binder::MAX_PARCEL - 8) / 2 - 1 {
                            return Err(unanswered("velocity strategy exceeds Binder parcel"));
                        }
                        bundle::string16(&mut reply, units);
                    }
                    None => {
                        reply.i32(-1);
                    }
                }
            }
            (AUDIO_NODE, _) => {
                self.audio
                    .answer(self.app, call, package, &mut request, &mut reply)?;
            }
            (ACCESSIBILITY_NODE, ADD_CLIENT) => {
                request.binder_token().map_err(malformed)?;
                let user = request.i32().map_err(malformed)?;
                finish(&request)?;
                if !matches!(user, 0 | USER_CURRENT | USER_CURRENT_OR_SELF) {
                    return Err(unanswered("accessibility client of another user"));
                }
                // IntPair(client state, relevant event types).
                reply.i64(0);
            }
            (ACCESSIBILITY_NODE, GET_ENABLED_ACCESSIBILITY_SERVICE_LIST) => {
                let _feedback = request.i32().map_err(malformed)?;
                let user = request.i32().map_err(malformed)?;
                finish(&request)?;
                if !call.objects.is_empty() {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                if !matches!(user, 0 | USER_CURRENT | USER_CURRENT_OR_SELF) {
                    return Err(unanswered("accessibility services of another user"));
                }
                // r1 iterates the bound services of the resolved user. This
                // facade is offered only without configured services.
                reply.i32(0);
            }
            (ACCESSIBILITY_NODE, GET_RECOMMENDED_TIMEOUT_MILLIS) => {
                finish(&request)?;
                // IntPair(non-interactive, interactive).
                reply.i64(0);
            }
            (ACCESSIBILITY_NODE, GET_FOCUS_STROKE_WIDTH) => {
                finish(&request)?;
                reply.i32(pixel_size(FOCUS_STROKE_WIDTH_DP, self.density_dpi));
            }
            (ACCESSIBILITY_NODE, GET_FOCUS_COLOR) => {
                finish(&request)?;
                reply.i32(FOCUS_COLOR as i32);
            }
            (INPUT_METHOD_NODE, ADD_INPUT_METHOD_CLIENT) => {
                self.add_input_method_client(call, &mut request)?;
            }
            (INPUT_METHOD_NODE, START_INPUT_OR_WINDOW_GAINED_FOCUS_ASYNC) => {
                self.start_input(call, &mut request)?;
            }
            (INPUT_METHOD_NODE, GET_IME_TRACKER_SERVICE) => {
                if !crate::android::binder::FixturePrincipal::matches_visual_context(
                    call.security_context,
                ) {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "tracker outside session".into(),
                    ));
                }
                finish(&request)?;
                if !call.objects.is_empty() {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                // With no selected IME there is no tracking endpoint. The r1
                // invoker owns its empty token and skips tracker notifications.
                reply.null_binder();
            }
            // The arguments select among none: a null object, or no entries.
            // An `InputMethodInfoSafeList` has to be there, with no contents.
            (INPUT_METHOD_NODE, 3 | 4) => {
                reply.i32(1).i32(-1);
            }
            (INPUT_METHOD_NODE, code) if INPUT_METHOD_LISTS.contains(&code) => {
                reply.i32(0);
            }
            (INPUT_METHOD_NODE, IS_IME_TRACE_ENABLED) => {
                finish(&request)?;
                reply.i32(0);
            }
            (CONNECTIVITY_NODE, _) => {
                self.networks
                    .answer(self.app, call, package, &mut request, &mut reply)?;
            }
            (NETWORK_MANAGEMENT_NODE, SET_UID_CLEARTEXT_NETWORK_POLICY) => {
                let uid = request.i32().map_err(malformed)?;
                let policy = request.i32().map_err(malformed)?;
                finish(&request)?;
                // Another uid needs NETWORK_STACK; another policy, netd.
                if i64::from(uid) != i64::from(call.uid) || policy != NETWORK_POLICY_ACCEPT {
                    return Err(unanswered(
                        "cleartext policy other than the caller's default",
                    ));
                }
            }
            (node, code) => return Err(unanswered(format!("node {node} code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, Vec::new()))
    }
    #[cfg(test)]
    pub(crate) fn answer(
        &mut self,
        package: &str,
        settings: Option<&SettingsAuthority>,
        call: &Call<'_>,
    ) -> Parcel {
        self.answer_with_toast(package, settings, call, |_| Ok(false))
    }

    pub(crate) fn answer_with_toast(
        &mut self,
        package: &str,
        settings: Option<&SettingsAuthority>,
        call: &Call<'_>,
        present: impl FnMut(ToastAction<'_>) -> io::Result<bool>,
    ) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            eprintln!(
                "facades: unknown node={} code={} uid={}",
                call.node, call.code, call.uid
            );
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => {
                reply.string(descriptor(call.node).unwrap_or_default());
            }
            _ => match self.dispatch(settings, call, package, present) {
                Ok(parcel) => return parcel,
                Err(Refusal::Exception(exception, reason)) => {
                    eprintln!(
                        "facades: unanswered node={} code={} uid={} exception={exception} reason={reason:?}",
                        call.node, call.code, call.uid
                    );
                    reply.i32(exception).string(&reason).i32(0);
                }
            },
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    pub(crate) fn oneway(&mut self, call: &Call<'_>, package: &str) {
        if call.node == VIBRATOR_MANAGER_NODE
            && call.code == PERFORM_HAPTIC_FEEDBACK
            && matches!(virtual_key_feedback(call, package), Ok(true))
        {
            return;
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        if call.node == AUDIO_NODE
            && call.code == audio::PLAY_SOUND_EFFECT
            && self.sound_effect(call).is_ok()
        {
            return;
        }
        if call.node == AUDIO_NODE && audio::told(call.code) && request.interface(AUDIO).is_ok() {
            return;
        }
        if call.node == APP_WIDGET_NODE
            && call.code == widgets::NOTIFY_INHERITANCE
            && request.interface(widgets::DESCRIPTOR).is_ok()
        {
            return;
        }
        let accepted = self.profile.supports(call.node)
            && call.node == VOICE_INTERACTION_NODE
            && call.code == NOTIFY_ACTIVITY_EVENT_CHANGED
            && request.interface(VOICE_INTERACTION).is_ok()
            && request.binder_token().is_ok()
            && request.i32().is_ok()
            && request.is_empty();
        if !accepted {
            eprintln!(
                "facades: unanswered oneway node={} code={} uid={}",
                call.node, call.code, call.uid
            );
        }
    }

    pub(crate) fn died(&mut self, cookie: u64) {
        if let Some(toast) = &mut self.toast {
            toast.died(self.app, cookie);
        }
        if let Ok(handle) = u32::try_from(cookie)
            && self.observers.remove(&handle)
        {
            self.uri_observers.retain(|known| known.handle != handle);
            if let Err(error) = self.app.forget(handle, true) {
                eprintln!("facades: release dead observer failed: {error}");
            }
            return;
        }
        if let Some(handle) = self.alarms.died(cookie) {
            if let Err(error) = self.app.forget(handle, true) {
                eprintln!("facades: release dead alarm listener failed: {error}");
            }
            return;
        }
        if self.media.died(self.app, cookie)
            || self.audio.died(self.app, cookie)
            || self.networks.died(self.app, cookie)
            || self.discovery.died(self.app, cookie)
        {
            return;
        }
        if let Some(handle) = self.clipboard.died(cookie) {
            if let Err(error) = self.app.forget(handle, true) {
                eprintln!("facades: release dead clipboard listener failed: {error}");
            }
            return;
        }
        if let Some(handle) = self.device_listener.take_if(|h| u64::from(*h) == cookie) {
            if let Err(error) = self.app.forget(handle, true) {
                eprintln!("facades: release dead device listener failed: {error}");
            }
            return;
        }
        if let Some(index) = self
            .clients
            .iter()
            .position(|client| u64::from(client.handle) == cookie)
        {
            let client = self.clients.swap_remove(index);
            if let Err(e) = self.app.forget(client.handle, true) {
                eprintln!("facades: release dead client failed: {e}");
            }
        }
    }

    pub(crate) fn reply_flags(&self, node: u64, code: u32) -> u32 {
        let known = match node {
            ACCESSIBILITY_NODE => matches!(
                code,
                ADD_CLIENT
                    | GET_ENABLED_ACCESSIBILITY_SERVICE_LIST
                    | GET_RECOMMENDED_TIMEOUT_MILLIS
                    | GET_FOCUS_STROKE_WIDTH
                    | GET_FOCUS_COLOR
            ),
            INPUT_METHOD_NODE => {
                matches!(
                    code,
                    ADD_INPUT_METHOD_CLIENT
                        | START_INPUT_OR_WINDOW_GAINED_FOCUS_ASYNC
                        | IS_IME_TRACE_ENABLED
                        | GET_IME_TRACKER_SERVICE
                ) || INPUT_METHOD_LISTS.contains(&code)
            }
            CONNECTIVITY_NODE => connectivity::known(code),
            NETWORK_MANAGEMENT_NODE => code == SET_UID_CLEARTEXT_NETWORK_POLICY,
            VOICE_INTERACTION_NODE => code == NOTIFY_ACTIVITY_EVENT_CHANGED,
            INPUT_NODE => matches!(
                code,
                GET_VELOCITY_TRACKER_STRATEGY
                    | SET_POINTER_ICON
                    | keyboard::DEVICE
                    | keyboard::IDS
                    | keyboard::HAS_KEYS
                    | REGISTER_INPUT_DEVICES_CHANGED_LISTENER
            ),
            CONTENT_NODE => {
                matches!(
                    code,
                    content::REGISTER | content::UNREGISTER | content::NOTIFY
                )
            }
            AUDIO_NODE => audio::known(code),
            NOTIFICATION_NODE => {
                matches!(code, toast::ENQUEUE | toast::CANCEL) || channels::known(code)
            }
            APP_OPS_NODE => app_ops::known(code),
            JOBS_NODE => jobs::known(code),
            ALARM_NODE => alarm::known(code),
            POWER_NODE | DEVICE_IDLE_NODE | THERMAL_NODE => power::known(node, code),
            CLIPBOARD_NODE => clipboard::known(code),
            SHORTCUT_NODE => shortcuts::known(code),
            APP_WIDGET_NODE => widgets::known(code),
            URI_GRANTS_NODE => (1..=7).contains(&code),
            PERMISSION_CHECKER_NODE => code == 1,
            // An override of the declared languages is not kept.
            LOCALE_NODE => matches!(code, 1..=3 | 5),
            ALARM_COMPLETE_NODE => code == alarm::ALARM_COMPLETE,
            PERMISSION_MANAGER_NODE => super::activity::authority::permission_call(code),
            UI_MODE_NODE => super::activity::authority::ui_mode_call(code),
            SPELLING_NODE => spelling::known(code),
            SENSOR_NODE => sensors::known(code),
            MEDIA_SESSION_NODE => media_session::known(code),
            DISCOVERY_NODE => discovery::known(node, code),
            ACCOUNT_NODE => accounts::known(code),
            WEB_UPDATE_NODE => super::activity::authority::web_call(code),
            _ if discovery::owns(node) => discovery::known(node, code),
            _ if media_session::owns(node) => self.media.serves(node, code),
            _ if node >= FIRST_ABSENT_NODE => absent::known(node, code),
            _ => false,
        };
        if self.profile.supports(node) && (known || matches!(code, PING | INTERFACE)) {
            0
        } else {
            STATUS_CODE
        }
    }
}

#[cfg(test)]
mod tests;
