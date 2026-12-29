//! The activity authority as a host Binder service (AET-169 G9.4–G9.6,
//! G9.8): `activity`, `activity_task` and the `IActivityClientController`
//! node, for one admitted app with one foreground activity, in the order the r1
//! reference drives them.
//!
//! - `attachApplication` from the process the composition started binds it:
//!   `bindApplication`, then `setProcessState(CACHED_EMPTY)`.
//! - `finishAttachApplication` starts the activity: launch and resume, top
//!   resumed, then `setProcessState(TOP)`.
//! - [`ActivityAuthority::finish`] ends it: top resumed lost and pause;
//!   `activityPaused` brings the destroy.
//!
//! Calls from another process, out of order or naming another activity are
//! refused. What the authority cannot answer faithfully is refused with
//! `UnsupportedOperationException` and logged as `activity.refused` without the exception text.
use super::{
    bind::{self, BindApplication},
    configuration::Configuration,
    intent::Intent,
    transaction::{self, ActivityWindowInfo, Item, LaunchActivity, Token},
};
use crate::platforms::fd_events::{pipe, read_marker, write_marker};
use crate::platforms::window_actions::Choice;
use crate::subsystems::android::{
    admission::AdmittedApp,
    binder::{
        Domain, FixturePrincipal, Parcel, STATUS_CODE,
        host_service::{
            Call, HeldHandle, HostEvent, HostService, NODE, Service, Stability, push_binder,
        },
        kept::Released,
        wire::{Binder, Reader, Writer},
    },
    display::display_manager::DisplayManager,
    facades::{self, Facades},
    package::{
        Manifest, app_info,
        parcel_info::{ActivityInfo, ApplicationInfo, ProviderInfo},
    },
    permissions::Permissions,
    settings::SettingsAuthority,
};
use std::{
    fs::File,
    io,
    os::fd::{AsFd, OwnedFd},
    sync::Arc,
    time::{Duration, Instant},
};

pub(crate) const ACTIVITY_MANAGER: &str = "android.app.IActivityManager";
pub(crate) const ACTIVITY_TASK_MANAGER: &str = "android.app.IActivityTaskManager";
pub(crate) const CLIENT_CONTROLLER: &str = "android.app.IActivityClientController";
/// The nodes this authority exports.
pub(crate) const ACTIVITY_MANAGER_NODE: u64 = NODE;
pub(crate) const ACTIVITY_TASK_MANAGER_NODE: u64 = 2;
pub(crate) const CONTROLLER_NODE: u64 = 3;
pub(crate) const ACTIVITY_TOKEN: u64 = 4;
// Private notification on the activity token, never on IActivityManager.
pub(crate) const WINDOW_DRAWN: u32 = u32::from_be_bytes(*b"_AWD");
/// The base window of the Activity is on screen and can be covered.
pub(crate) const WINDOW_PRESENTED: u32 = u32::from_be_bytes(*b"_AWO");
/// The compositor shows the window with another size.
pub(crate) const WINDOW_SIZED: u32 = u32::from_be_bytes(*b"_AWS");
const ASSIST_TOKEN: u64 = 5;
const SHAREABLE_TOKEN: u64 = 6;
const CALLER_INFO_TOKEN: u64 = 7;
/// The `ContentProviderConnection` of the settings provider: a plain
/// binder the app keeps but, with `noReleaseNeeded`, never calls.
const CONNECTION_NODE: u64 = 8;
/// Anonymous IContentProvider returned to this process by activity 30.
pub(crate) const SETTINGS_NODE: u64 = CONNECTION_NODE + 1;
/// Private death anchor for the internal CE lease, never published by name.
pub(crate) const STORAGE_LISTENER_NODE: u64 = SETTINGS_NODE + 1;
const DISPLAY_NODE: u64 = STORAGE_LISTENER_NODE + 1;
const PACKAGE_NODE: u64 = DISPLAY_NODE + 1;
const USER_NODE: u64 = PACKAGE_NODE + 1;
const MOUNT_NODE: u64 = USER_NODE + 1;
const STORAGE_STATS_NODE: u64 = MOUNT_NODE + 1;
// Each new Activity gets four fresh nodes below the service range.
pub(crate) const FIRST_FACADE_NODE: u64 = 1 << 32;
mod attach;
mod opening;
mod providers;
mod requests;
mod session;
mod transport;
use requests::{malformed, unanswered, out_of_order, finish, tell_mac};
use providers::published_providers;
use opening::valid_application;
use attach::scope_affinity;
pub(crate) use attach::initial_launch;
#[cfg(test)]
use attach::launch_info;

mod accounts;
mod broadcasts;
mod companions;
mod cursor;
mod documents;
mod file_bridge;
mod grants;
mod handoff;
mod jobs;
mod language;
mod media;
mod neighbors;
mod package_changes;
mod package_installer;
mod pages;
mod processes;
mod provider;
pub(crate) mod resting;
mod senders;
mod services;
mod shared_files;
mod sizes;
mod storage;
mod storage_stats;
pub(crate) use package_changes::{Change, ChangedPackage};
pub(crate) use storage_stats::Occupied;
mod ui_mode;
#[cfg_attr(not(feature = "keystore"), allow(unused_imports))]
pub(crate) use companions::{SpawnProcess, StartedProcess};
pub(crate) use documents::Documents;
pub(crate) use grants::known as permission_call;
pub(crate) use grants::{ChoiceStore, OpenStorage, UserChoices};
pub(crate) use neighbors::{ARRIVED, FAILED, LINK, OtherProvider, Others, SilentUpdateOutcome};
pub(crate) use package_installer::is_session_write;
pub(crate) use pages::{UPDATE_DESCRIPTOR as WEB_UPDATE_DESCRIPTOR, known as web_call};
pub(crate) use senders::FIRST_SENDER_NODE;
pub(crate) use accounts::answers as asks_authenticator;
pub(crate) use services::SET_SERVICE_FOREGROUND;
pub(crate) use ui_mode::known as ui_mode_call;

const USER_MANAGER: &str = "android.os.IUserManager";
// IUserManager.aidl r1, ContextImpl.getSharedPreferences.
const IS_USER_UNLOCKING_OR_UNLOCKED: u32 = 77;
const IS_USER_UNLOCKED: u32 = 88;
const GET_PROFILE_IDS: u32 = 23;

// IActivityManager.
pub(crate) const PUBLISH_CONTENT_PROVIDERS: u32 = 31;
pub(crate) const ATTACH_APPLICATION: u32 = 25;
pub(crate) const FINISH_ATTACH_APPLICATION: u32 = 26;
const GET_CONTENT_PROVIDER: u32 = 30;
const GET_MIME_TYPE_FILTER_ASYNC: u32 = 112;
const CHECK_PERMISSION_FOR_DEVICE: u32 = 257;
const GET_INTENT_SENDER_WITH_FEATURE: u32 = 64;
const CANCEL_INTENT_SENDER: u32 = 65;
const GET_INFO_FOR_INTENT_SENDER: u32 = 66;
const SEND_INTENT_SENDER: u32 = 207;
// IActivityTaskManager.
const START_ACTIVITY: u32 = 1;
const GET_ACTIVITY_CLIENT_CONTROLLER: u32 = 17;
// IActivityClientController.
const ACTIVITY_IDLE: u32 = 1;
const ACTIVITY_RESUMED: u32 = 2;
const ACTIVITY_TOP_RESUMED_STATE_LOST: u32 = 4;
const ACTIVITY_PAUSED: u32 = 5;
const ACTIVITY_STOPPED: u32 = 6;
const ACTIVITY_DESTROYED: u32 = 7;
const ACTIVITY_LOCAL_RELAUNCH: u32 = 8;
const ACTIVITY_RELAUNCHED: u32 = 9;
const REPORT_SIZE_CONFIGURATIONS: u32 = 10;
const FINISH_ACTIVITY: u32 = 15;
const FINISH_ACTIVITY_AFFINITY: u32 = 16;
const WILL_ACTIVITY_BE_VISIBLE: u32 = 20;
const GET_CALLING_ACTIVITY: u32 = 25;
const GET_CALLING_PACKAGE: u32 = 26;
const GET_DISPLAY_ID: u32 = 21;
const GET_TASK_FOR_ACTIVITY: u32 = 22;
const MOVE_ACTIVITY_TASK_TO_BACK: u32 = 11;
const GET_DEVICE_CONFIGURATION_INFO: u32 = 66;
/// The highest context that the display process creates, as in
/// `ro.opengles.version`.
const GL_ES_VERSION: i32 = 0x3_0000;
const ON_BACK_PRESSED: u32 = 65;
const SET_REQUESTED_ORIENTATION: u32 = 32;
const GET_REQUESTED_ORIENTATION: u32 = 33;
const SET_TASK_DESCRIPTION: u32 = 46;
const OVERRIDE_PENDING_TRANSITION: u32 = 58;
// IApplicationThread.
const SET_PROCESS_STATE: u32 = 41;
/// The only task of the session.
const TASK_ID: i32 = 1;
const SCHEDULE_ENTER_ANIMATION_COMPLETE: u32 = 44;
/// `ActivityManager.PROCESS_STATE_*`.
const PROCESS_STATE_TOP: i32 = 2;
const PROCESS_STATE_CACHED_EMPTY: i32 = 19;

const PING: u32 = 0x5f50_4e47;
const INTERFACE: u32 = 0x5f4e_5446;
const UNKNOWN_TRANSACTION: i32 = -74;
const EX_SECURITY: i32 = -1;
const EX_BAD_PARCELABLE: i32 = -2;
const EX_ILLEGAL_ARGUMENT: i32 = -3;
const EX_ILLEGAL_STATE: i32 = -5;
const EX_UNSUPPORTED_OPERATION: i32 = -7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WindowChange {
    Replace,
    Push,
    /// Over one that stays on screen.
    PushSeeThrough,
    Pop,
    /// Back to the one that stayed on screen.
    PopSeeThrough,
}

/// What the authority needs from the app's process.
pub(crate) trait App {
    /// Keep its `IApplicationThread` past the call and learn of its death.
    fn watch(&self, handle: u32) -> io::Result<()>;
    /// Release a watched binder. Acknowledge death only on its notification.
    fn forget(&self, handle: u32, died: bool) -> io::Result<()>;
    /// Only the endpoint that published the window service can replace this token.
    fn change_activity(
        &self,
        _change: WindowChange,
        _window: Option<&HeldHandle<'_>>,
        _old: u64,
        _new: u64,
    ) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// The process configuration the window reports from now on.
    fn change_language(
        &self,
        _window: Option<&HeldHandle<'_>>,
        _activity: u64,
        _global: &Configuration,
        _sequence: i32,
    ) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// The size of the Activity the window reports from now on.
    fn change_size(
        &self,
        _window: Option<&HeldHandle<'_>>,
        _activity: u64,
        _size: [i32; 2],
        _sequence: i32,
        _half: bool,
    ) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// Call it without waiting.
    fn send(&self, handle: u32, code: u32, parcel: Parcel) -> io::Result<()>;
    /// Call it and wait, answering only what `expected` knows.
    fn ask(
        &self,
        _handle: u32,
        _code: u32,
        _parcel: &Parcel,
        _expected: &mut dyn FnMut(&Call<'_>) -> Option<Parcel>,
    ) -> io::Result<Parcel> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// The listener and the published activity live on the same private
/// Binder endpoint. Neither the endpoint nor the CE lease is replaceable.
pub(crate) struct VisualHost {
    app: AdmittedApp,
    service: HostService,
    storage: crate::android::vold::InternalStorage,
}

type SaveLanguage = Box<dyn Fn(&str) -> io::Result<()> + Send>;

pub(crate) struct AppLanguages {
    pub(crate) choices: Box<dyn Fn() -> io::Result<Vec<String>> + Send>,
    pub(crate) save: SaveLanguage,
    pub(crate) selected: Option<String>,
    /// The languages of the system, which the selection precedes.
    pub(crate) inherited: String,
    pub(crate) force_rtl: bool,
}

/// The process the composition asked the zygote for, and what it will run.
pub(crate) struct Start {
    pub(crate) languages: Option<AppLanguages>,
    /// What earlier sessions kept, taken when the authority starts.
    pub(crate) documents: Documents,
    pub(crate) actions: Option<crate::platforms::window_actions::WindowActions>,
    pub(crate) profile: Option<facades::Profile>,
    pub(crate) packages: Option<crate::android::package::authority::PackageAuthority>,
    pub(crate) uid: u32,
    pub(crate) pid: u32,
    pub(crate) start_seq: i64,
    pub(crate) bind: BindApplication,
    /// The serialized system font map and its size.
    pub(crate) font_map: Option<(Arc<File>, u64)>,
    display: Option<(crate::android::display::DisplayView, Arc<File>)>,
    pub(crate) compositor_registered: Option<std::sync::mpsc::Receiver<()>>,
    /// The launch item; the authority sets its tokens.
    pub(crate) launch: LaunchActivity,
    /// The settings provider (G8): its `ProviderInfo` from the image and
    /// the sole owner of its table and generation region.
    pub(crate) settings: Option<(ProviderInfo, SettingsAuthority)>,
    permissions: Permissions,
    pub(crate) user_choices: UserChoices,
    /// Holds user 0 of the storage that the apps share. Without it the app
    /// sees the volume removed.
    pub(crate) shared_storage: Option<File>,
    pub(crate) open_storage: OpenStorage,
    /// Only for an app with a component in another process.
    pub(crate) spawn: SpawnProcess,
    /// Lets the first process go on, for a session without a window.
    pub(crate) wake: resting::Wake,
    /// The other installed apps, only for a session that may meet one.
    pub(crate) others: Option<Box<dyn Others>>,
    /// Another app asked for this one: no Activity starts.
    pub(crate) background: bool,
    /// What such a session says to its window, once an Activity opens.
    pub(crate) later_actions: Option<crate::platforms::window_actions::WindowActions>,
    /// The way to the web pages in the window, only with a provider of them.
    pub(crate) pages: Option<crate::android::web::Pages>,
}

/// The broker can own a display before installd authorizes a PID.
/// The weak view cannot extend the display's lifetime.
pub(crate) struct WindowReservation {
    app: AdmittedApp,
    view: crate::android::display::DisplayView,
    plan: std::sync::mpsc::SyncSender<Box<crate::android::display::window_manager::HostedWindows>>,
    ready: std::sync::mpsc::Receiver<()>,
}

impl Start {
    /// Convenience for fixtures that already have the process at reservation.
    #[cfg(test)]
    pub(crate) fn prepare_windows(
        &mut self,
        app: AdmittedApp,
        display: &mut crate::android::display::PrivateDisplay,
        animations_disabled: bool,
    ) -> io::Result<()> {
        let reservation = WindowReservation::reserve(app, display)?;
        self.bind_windows(reservation, animations_disabled)
            .inspect_err(|_| {
                display.windows = None;
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Starting,
    Attached,
    Resumed,
    Pausing,
    Destroying,
    Destroyed,
    Lost,
}

/// How a session ends when the app changes one of its own components without
/// `DONT_KILL_APP`. r1 ends the process, and an Activity that has no saved
/// state yet goes with it. The next opening finds the component changed.
pub(crate) const CHANGED: &str =
    "encerrado porque o aplicativo mudou um componente próprio; abra de novo";

/// Issued only by a completed activity drain. The supervisor still owns
/// the unreaped child and must independently validate its exit status.
pub(crate) struct DrainedActivity {
    pid: u32,
    sequence: i64,
}

/// One private writer per launch. Keep it until the activity has drained.
/// Dropping it early cancels the operation, including during a pause.
pub(crate) struct FinishRequest {
    writer: OwnedFd,
    pid: u32,
    requested: bool,
}

struct Drain {
    reader: OwnedFd,
    timeout: Duration,
    deadline: Option<Instant>,
}

pub(crate) struct ActivityAuthority<'a, A: App> {
    app: &'a A,
    start: Start,
    picker: Option<(Token, Vec<String>)>,
    /// The Activity that opened Aether Settings, and the request it made.
    away: Option<(Token, Option<i32>)>,
    /// The app chose a language that its configuration does not have yet.
    language_due: bool,
    sizes: sizes::Sizes,
    requests: grants::Requests,
    documents: Documents,
    cursors: cursor::Cursors,
    /// Empty when the storage could not be followed. It is not tried again.
    observed: Option<Option<media::Observed>>,
    state: State,
    thread: Option<u32>,
    handoff: handoff::Handoff,
    ancestors: Vec<handoff::Ancestor>,
    task: handoff::Task,
    next_token: u64,
    window_drawn: bool,
    /// The compositor reported that window on screen.
    window_presented: bool,
    /// A session for other apps whose window did not open yet.
    windowless: bool,
    // Only the attached process can acquire this noReleaseNeeded holder.
    settings_issued: bool,
    providers_published: bool,
    /// The place in the binding and the binder of each provider the app
    /// published, to open a file it shares.
    providers: Vec<(usize, u32)>,
    storage: Option<&'a crate::android::vold::InternalStorage>,
    drain: Option<Drain>,
    // The app receives the translated node in bindApplication.
    facades: Option<Facades<'a, A>>,
    senders: senders::Senders,
    /// References that no Intent keeps any more.
    released: Released,
    services: services::Services,
    jobs: jobs::Jobs,
    installer: package_installer::PackageInstaller,
    companions: companions::Companions,
    rest: Option<resting::Rest>,
    neighbors: neighbors::Neighbors,
    accounts: accounts::Sessions,
    broadcasts: broadcasts::Broadcasts,
    display: Option<DisplayManager<'a, A>>,
    window: Option<HeldHandle<'a>>,
}

#[derive(Debug)]
enum Refusal {
    Exception(i32, String),
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::captured_start;
#[cfg(all(test, feature = "keystore"))]
pub(crate) use tests::{captured_drain, captured_settings};
