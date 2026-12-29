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
//! `UnsupportedOperationException` and logged as `unanswered`.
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

impl App for HostService {
    fn change_activity(
        &self,
        change: WindowChange,
        window: Option<&HeldHandle<'_>>,
        old: u64,
        new: u64,
    ) -> io::Result<()> {
        use crate::android::display::window_manager::{
            OFFER_DESCRIPTOR, POP_ACTIVITY, POP_SEE_THROUGH, PUSH_ACTIVITY, PUSH_SEE_THROUGH,
            REPLACE_ACTIVITY,
        };
        let window = window.ok_or(io::ErrorKind::NotConnected)?;
        let mut request = Writer::default();
        let mut objects = Vec::new();
        request.interface(OFFER_DESCRIPTOR);
        push_binder(&mut request, &mut objects, old);
        push_binder(&mut request, &mut objects, new);
        self.call_void(
            window,
            match change {
                WindowChange::Replace => REPLACE_ACTIVITY,
                WindowChange::Push => PUSH_ACTIVITY,
                WindowChange::PushSeeThrough => PUSH_SEE_THROUGH,
                WindowChange::Pop => POP_ACTIVITY,
                WindowChange::PopSeeThrough => POP_SEE_THROUGH,
            },
            &Parcel::new(request.bytes, objects),
        )
    }

    fn change_language(
        &self,
        window: Option<&HeldHandle<'_>>,
        activity: u64,
        global: &Configuration,
        sequence: i32,
    ) -> io::Result<()> {
        use crate::android::{
            activity::configuration::LAYOUT_DIRECTION,
            display::window_manager::{CHANGE_LANGUAGE, OFFER_DESCRIPTOR},
        };
        let window = window.ok_or(io::ErrorKind::NotConnected)?;
        let mut request = Writer::default();
        let mut objects = Vec::new();
        request.interface(OFFER_DESCRIPTOR);
        push_binder(&mut request, &mut objects, activity);
        request
            .string(&global.locales)
            .i32(global.screen_layout & LAYOUT_DIRECTION)
            .i32(global.seq)
            .i32(sequence);
        self.call_void(
            window,
            CHANGE_LANGUAGE,
            &Parcel::new(request.bytes, objects),
        )
    }

    fn change_size(
        &self,
        window: Option<&HeldHandle<'_>>,
        activity: u64,
        [width, height]: [i32; 2],
        sequence: i32,
        half: bool,
    ) -> io::Result<()> {
        use crate::android::display::window_manager::{CHANGE_SIZE, OFFER_DESCRIPTOR};
        let window = window.ok_or(io::ErrorKind::NotConnected)?;
        let mut request = Writer::default();
        let mut objects = Vec::new();
        request.interface(OFFER_DESCRIPTOR);
        push_binder(&mut request, &mut objects, activity);
        request.i32(width).i32(height).i32(sequence);
        if half { request.i32(1); }
        self.call_void(window, CHANGE_SIZE, &Parcel::new(request.bytes, objects))
    }

    fn watch(&self, handle: u32) -> io::Result<()> {
        HostService::watch(self, handle, handle.into())
    }

    fn forget(&self, handle: u32, died: bool) -> io::Result<()> {
        HostService::forget(self, handle, handle.into(), died)
    }

    fn send(&self, handle: u32, code: u32, parcel: Parcel) -> io::Result<()> {
        self.notify_parcel(handle, code, parcel)
    }

    fn ask(
        &self,
        handle: u32,
        code: u32,
        parcel: &Parcel,
        expected: &mut dyn FnMut(&Call<'_>) -> Option<Parcel>,
    ) -> io::Result<Parcel> {
        HostService::ask(self, handle, code, parcel, expected)
    }
}

/// The listener and the published activity live on the same private
/// Binder endpoint. Neither the endpoint nor the CE lease is replaceable.
pub(crate) struct VisualHost {
    app: AdmittedApp,
    service: HostService,
    storage: crate::android::vold::InternalStorage,
}

impl VisualHost {
    pub(crate) fn prepare(
        app: AdmittedApp,
        channel: std::os::unix::net::UnixStream,
        storage: std::os::unix::net::UnixStream,
    ) -> io::Result<Self> {
        let domain = Domain::remote(channel, FixturePrincipal::HostedActivity(app))?;
        let service = HostService::connect(domain)?;
        let storage = crate::android::vold::InternalStorage::prepare(&service, storage)?;
        Ok(Self {
            app,
            service,
            storage,
        })
    }

    pub(crate) fn check(&self) -> io::Result<()> {
        self.storage.check()
    }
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

impl WindowReservation {
    pub(crate) fn configuration(
        &self,
    ) -> io::Result<crate::android::display::DisplayConfiguration> {
        self.view
            .configuration()
            .ok_or(io::ErrorKind::NotConnected.into())
    }

    pub(crate) fn reserve(
        app: AdmittedApp,
        display: &mut crate::android::display::PrivateDisplay,
    ) -> io::Result<Self> {
        if display.windows.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if !display.active() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        let (registered, ready) = std::sync::mpsc::sync_channel(1);
        let (plan, receiver) = std::sync::mpsc::sync_channel(1);
        display.windows = Some(Box::new(crate::android::display::WindowPublication {
            app,
            plan: receiver,
            registered,
        }));
        Ok(Self {
            app,
            view: display.view(),
            plan,
            ready,
        })
    }
}

impl Start {
    /// Information available before spawning the app or issuing endpoints.
    pub(crate) fn check_visual(
        app: AdmittedApp,
        bind: &BindApplication,
        launch: &LaunchActivity,
        provider: &ProviderInfo,
        permissions: &Permissions,
    ) -> io::Result<()> {
        let uid = FixturePrincipal::VisualProbe(app).uid();
        if !bind.services.is_empty() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if bind.package_name != app.package()
            || !valid_application(uid, bind, launch)
            || !permissions.installed_for(uid, app.package())
            || bind.info.target_sdk_version != i32::from(app.target_sdk())
            || launch.info.component.application.target_sdk_version != bind.info.target_sdk_version
            || launch.info.component.item.name.as_deref() != Some(app.launcher())
            || !launch.info.component.enabled
            || !launch.info.component.exported
            || provider.authority.as_deref() != Some("settings")
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    /// Hosted visual worker with the pinned preinstalled font assets. r1
    /// Typeface.setSystemFontMap(null) constructs the map in the app. Do
    /// not import a reference FD or Binder handles from another domain.
    pub(crate) fn visual(
        app: AdmittedApp,
        pid: u32,
        sequence: u64,
        bind: BindApplication,
        launch: LaunchActivity,
        settings: (ProviderInfo, SettingsAuthority),
        permissions: Permissions,
    ) -> io::Result<Self> {
        let start_seq = i64::try_from(sequence).map_err(|_| io::ErrorKind::InvalidInput)?;
        if start_seq == 0 || pid == 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Self::check_visual(app, &bind, &launch, &settings.0, &permissions)?;
        let start = Self {
            uid: FixturePrincipal::VisualProbe(app).uid(),
            pid,
            start_seq,
            bind,
            launch,
            profile: None,
            packages: None,
            font_map: None,
            display: None,
            actions: None,
            languages: None,
            documents: Documents::default(),
            compositor_registered: None,
            settings: Some(settings),
            permissions,
            user_choices: UserChoices::default(),
            shared_storage: None,
            open_storage: None,
            spawn: None,
            wake: None,
            others: None,
            background: false,
            later_actions: None,
            pages: None,
        };
        start.host_principal(app)?;
        Ok(start)
    }

    /// Both sides of the private channel are assigned by the supervisor.
    /// No worker-supplied role or service name is accepted here.
    pub(crate) fn host_principal(&self, app: AdmittedApp) -> io::Result<FixturePrincipal> {
        if !self.valid_target()
            || !self.permissions.installed_for(self.uid, app.package())
            || self.bind.package_name != app.package()
            || self.uid != FixturePrincipal::VisualProbe(app).uid()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(FixturePrincipal::HostedActivity(app))
    }

    fn check_window_start(&self) -> io::Result<()> {
        if !self.valid_target() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if self.bind.services.iter().any(|(name, _)| name == "window") {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        Ok(())
    }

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

    pub(crate) fn bind_windows(
        &mut self,
        reservation: WindowReservation,
        animations_disabled: bool,
    ) -> io::Result<()> {
        self.check_window_start()?;
        self.host_principal(reservation.app)?;
        if self.display.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let configuration = reservation.configuration()?;
        let disconnect = reservation.view.disconnect_reader()?;
        // WindowManagerService.getCurrentAnimatorScale and WindowManager.fixScale.
        // The session supplies the effective power policy, never an app value.
        let animator_scale = if animations_disabled {
            0.0
        } else {
            let (_, settings) = self.settings.as_ref().ok_or(io::ErrorKind::NotConnected)?;
            settings.animator_duration_scale()?.clamp(0., 20.).abs()
        };
        let windows = crate::android::display::window_manager::HostedWindows::prepare(
            self,
            configuration,
            animator_scale,
        )?;
        // Capacity one, sole sender consumed here. No waiting for the
        // compositor on the worker's admission path.
        reservation
            .plan
            .try_send(Box::new(windows))
            .map_err(|_| io::ErrorKind::BrokenPipe)?;
        self.display = Some((reservation.view, disconnect));
        self.compositor_registered = Some(reservation.ready);
        Ok(())
    }

    fn check_display(&self) -> io::Result<()> {
        if self
            .display
            .as_ref()
            .is_some_and(|(view, _)| view.configuration().is_none())
        {
            return Err(io::ErrorKind::NotConnected.into());
        }
        Ok(())
    }

    fn wait_for_compositor(&mut self, timeout: Duration) -> io::Result<()> {
        use std::sync::mpsc::RecvTimeoutError;
        self.compositor_registered
            .take()
            .ok_or(io::ErrorKind::NotConnected)?
            .recv_timeout(timeout)
            .map_err(|error| match error {
                RecvTimeoutError::Disconnected => io::ErrorKind::BrokenPipe.into(),
                RecvTimeoutError::Timeout => io::ErrorKind::TimedOut.into(),
            })
    }

    /// Run on the activity endpoint's thread. The supervisor owns the
    /// worker and receives the stop capability only after all publications.
    pub(crate) fn serve_visual(
        mut self,
        connect: impl FnOnce() -> io::Result<VisualHost>,
        app: AdmittedApp,
        compositor_timeout: Duration,
        drain_timeout: Duration,
        ready: impl FnOnce(FinishRequest) -> io::Result<()>,
    ) -> io::Result<DrainedActivity> {
        if compositor_timeout.is_zero() || drain_timeout.is_zero() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.check_window_start()?;
        if self.compositor_registered.is_none() || self.settings.is_none() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        self.check_display()?;
        let profile = self.profile.ok_or(io::ErrorKind::NotConnected)?;
        if self.packages.is_none() {
            return Err(io::ErrorKind::NotConnected.into());
        }
        if let Some(launch_proc) = self.launch.info.component.process_name.clone()
            && launch_proc != self.bind.process_name
        {
            // Android AMS starts the launcher's declared android:process and
            // binds only providers targeting that process.
            self.bind.process_name = launch_proc.clone();
            self.bind.providers = self.packages.as_ref().ok_or(io::ErrorKind::NotConnected)?
                .providers_in(&self.bind.info, &launch_proc)?;
        }
        if let Some(resolved) = self
            .packages
            .as_ref()
            .and_then(|packages| packages.packages.first())
            .and_then(|installed| installed.libraries.as_ref())
            .map(|libraries| libraries.resolved())
            .filter(|resolved| !resolved.is_empty())
        {
            // Android 15 r1 ActivityManagerService uses STOCK_PM_FLAGS
            // (GET_SHARED_LIBRARY_FILES) when populating AppBindData.appInfo
            // so LoadedApk creates the shared-library ClassLoader.
            app_info::apply_shared_libraries(&mut self.bind.info, resolved);
            app_info::apply_shared_libraries(
                &mut self.launch.info.component.application,
                resolved,
            );
            for provider in &mut self.bind.providers {
                app_info::apply_shared_libraries(&mut provider.component.application, resolved);
            }
        }
        let host = self.register(connect, app)?;
        let mut owner = ActivityAuthority::new(&host.service, self);
        owner.storage = Some(&host.storage);
        let finish = owner.arm_finish(drain_timeout)?;
        owner.publish_window(compositor_timeout)?;
        owner.offer_display()?;
        host.service
            .add_service("package", PACKAGE_NODE, Stability::System, 0x1000)?;
        owner
            .start
            .bind
            .services
            .push(("package".into(), Binder::Local(PACKAGE_NODE)));
        host.service
            .add_service("display", DISPLAY_NODE, Stability::System, 0x1000)?;
        // The CE grant is already held for this app. Offer the local node
        // in the ordinary service cache without starting a user controller.
        for (name, node) in [("user", USER_NODE)].into_iter().chain(profile.offers()) {
            host.service
                .add_service(name, node, Stability::System, 0x1000)?;
            owner
                .start
                .bind
                .services
                .push((name.into(), Binder::Local(node)));
        }
        if owner.start.shared_storage.is_some() {
            host.service.add_service(
                "storagestats",
                STORAGE_STATS_NODE,
                Stability::System,
                0x1000,
            )?;
        }
        // StorageManager uses the bound process cache. The private node
        // needs neither a global registration nor another storage owner.
        owner
            .start
            .bind
            .services
            .push(("mount".into(), Binder::Local(MOUNT_NODE)));
        owner.start.check_display()?;
        host.check()?;
        ready(finish)?;
        owner.wake_or_rest()?;
        let drained = owner.run_until_destroyed()?;
        host.check()?;
        Ok(drained)
    }

    fn register(
        &self,
        connect: impl FnOnce() -> io::Result<VisualHost>,
        app: AdmittedApp,
    ) -> io::Result<VisualHost> {
        self.host_principal(app)?;
        let host = connect()?;
        if host.app != app {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        host.check()?;
        host.service
            .add_service("activity", ACTIVITY_MANAGER_NODE, Stability::System, 0x1000)?;
        host.service.add_service(
            "activity_task",
            ACTIVITY_TASK_MANAGER_NODE,
            Stability::System,
            0x1000,
        )?;
        Ok(host)
    }

    pub(crate) fn holds(&self, permission: &str, uid: u32) -> bool {
        (self.permissions)
            .check(Some(permission), uid, 0, uid)
            .is_ok_and(|answer| answer == crate::android::permissions::PERMISSION_GRANTED)
    }

    pub(crate) fn valid_target(&self) -> bool {
        self.pid != 0 && valid_application(self.uid, &self.bind, &self.launch)
    }
}

// This profile has no isolated or SDK sandbox process. Check the application
// before acquiring a PID as well as when serving the live process.
fn valid_application(uid: u32, bind: &BindApplication, launch: &LaunchActivity) -> bool {
    let component = &launch.info.component;
    let same_target = launch
        .intent
        .component
        .as_ref()
        .is_some_and(|(pkg, class)| {
            pkg == &bind.package_name
                && !class.is_empty()
                && component.item.name.as_ref() == Some(class)
        });
    app_info::APPLICATION_UIDS.contains(&uid)
        && u32::try_from(bind.info.uid).ok() == Some(uid)
        && bind.info.item.package_name.as_deref() == Some(&bind.package_name)
        && component.application.uid == bind.info.uid
        && component.application.item.package_name == bind.info.item.package_name
        && component.item.package_name == bind.info.item.package_name
        && same_target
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

impl DrainedActivity {
    pub(crate) fn matches(&self, pid: u32, sequence: u64) -> bool {
        self.pid == pid && self.sequence > 0 && u64::try_from(self.sequence) == Ok(sequence)
    }
}

/// One private writer per launch. Keep it until the activity has drained.
/// Dropping it early cancels the operation, including during a pause.
pub(crate) struct FinishRequest {
    writer: OwnedFd,
    pid: u32,
    requested: bool,
}

impl FinishRequest {
    pub(crate) fn request(&mut self, pid: u32) -> io::Result<()> {
        if pid != self.pid || self.requested {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        write_marker(self.writer.as_fd())?;
        self.requested = true;
        Ok(())
    }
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

/// What a facade asks of the Mac: a toast over the window, or a notification
/// through the launcher of the app.
fn tell_mac(
    actions: &mut Option<crate::platforms::window_actions::WindowActions>,
    resumed: bool,
    action: facades::ToastAction<'_>,
) -> io::Result<bool> {
    use facades::ToastAction::{Hide, Notify, Show, Withdraw};
    let Some(actions) = actions else {
        return Ok(false);
    };
    match action {
        Show(text, long) if resumed => actions.toast(text, long),
        Show(..) => Ok(false),
        Hide => actions.hide_toast(),
        Notify(id, notice, alert) => {
            let buttons = notice.actions.iter().map(|(title, _)| title);
            let texts = [&notice.title, &notice.text];
            actions.notify(id, alert, notice.sticky(), texts, buttons)
        }
        Withdraw(id) => actions.withdraw(id),
    }
}

fn malformed(_: io::Error) -> Refusal {
    Refusal::Exception(EX_BAD_PARCELABLE, "malformed request".into())
}

fn unanswered(reason: impl Into<String>) -> Refusal {
    Refusal::Exception(EX_UNSUPPORTED_OPERATION, reason.into())
}

fn out_of_order(state: State) -> Refusal {
    Refusal::Exception(EX_ILLEGAL_STATE, format!("activity is {state:?}"))
}

fn finish(request: &Reader<'_>) -> Result<(), Refusal> {
    if request.is_empty() {
        Ok(())
    } else {
        Err(malformed(io::ErrorKind::InvalidData.into()))
    }
}

/// The binders a process published for exactly the providers it was bound to.
fn published_providers(
    bind: &BindApplication,
    thread: u32,
    call: &Call<'_>,
    request: &mut Reader<'_>,
) -> Result<Vec<u32>, Refusal> {
    let providers = &bind.providers;
    if providers.is_empty() {
        return Err(unanswered("no provider selected for this process"));
    }
    let denied = || Refusal::Exception(EX_SECURITY, "unexpected provider publication".into());
    if !FixturePrincipal::matches_visual_context(call.security_context) {
        return Err(denied());
    }
    let caller_offset = request.position();
    let caller = request.handle().map_err(malformed)?;
    if caller != thread || request.i32().map_err(malformed)? as usize != providers.len() {
        return Err(denied());
    }
    // ActivityThread.installContentProviders publishes every holder in
    // binding order. ContentProviderHolder writes its ProviderInfo
    // inline and unsquashed. Compare the entire canonical form before
    // accepting any binder.
    let mut offsets = Vec::with_capacity(providers.len() + 1);
    offsets.push(caller_offset);
    let mut handles = Vec::with_capacity(providers.len());
    let mut expected = Writer::default();
    for provider in providers {
        expected.bytes.clear();
        expected.i32(1);
        provider.write_to(&mut expected);
        if request.take(expected.bytes.len()).map_err(malformed)? != expected.bytes {
            return Err(denied());
        }
        offsets.push(request.position());
        let handle = request.handle().map_err(malformed)?;
        if handle == 0
            || handle == caller
            || handles.contains(&handle)
            || request.nullable_handle().map_err(malformed)?.is_some()
            || request.i32().map_err(malformed)? != 1
            || request.i32().map_err(malformed)? != 0
        {
            return Err(denied());
        }
        handles.push(handle);
    }
    if call.objects != offsets {
        return Err(denied());
    }
    finish(request)?;
    Ok(handles)
}

impl ActivityAuthority<'_, HostService> {
    /// A transport disconnect also ends the Binder loop. Only the matching
    /// destroy acknowledgement makes the activity drain successful.
    pub(crate) fn run_until_destroyed(mut self) -> io::Result<DrainedActivity> {
        if self.drain.is_none() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let service = self.app;
        let result = service.run(&mut self);
        let drained = self.drained();
        result.and(drained)
    }

    pub(crate) fn publish_window(&mut self, timeout: Duration) -> io::Result<()> {
        if self.state != State::Starting {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.start.check_window_start()?;
        self.start.wait_for_compositor(timeout)?;
        self.start.check_display()?;
        let window = crate::android::display::window_manager::publish(self.app)?;
        self.start
            .bind
            .services
            .push(("window".into(), Binder::Handle(window.handle())));
        self.window = Some(window);
        Ok(())
    }
}

impl<'a, A: App> ActivityAuthority<'a, A> {
    pub(crate) fn new(app: &'a A, mut start: Start) -> Self {
        Self {
            app,
            documents: std::mem::take(&mut start.documents),
            cursors: cursor::Cursors::default(),
            observed: None,
            start,
            picker: None,
            away: None,
            language_due: false,
            sizes: sizes::Sizes::default(),
            requests: Default::default(),
            state: State::Starting,
            thread: None,
            handoff: Default::default(),
            task: Default::default(),
            ancestors: Vec::new(),
            next_token: handoff::NEXT + 4,
            window_drawn: false,
            window_presented: false,
            windowless: false,
            settings_issued: false,
            providers_published: false,
            providers: Vec::new(),
            drain: None,
            storage: None,
            display: None,
            facades: None,
            senders: Default::default(),
            released: Default::default(),
            services: Default::default(),
            jobs: Default::default(),
            installer: Default::default(),
            companions: Default::default(),
            rest: None,
            neighbors: Default::default(),
            accounts: Default::default(),
            broadcasts: Default::default(),
            window: None,
        }
    }

    // The already reserved display serves this process only. Keep the
    // callback list empty until the client registers its first listener.
    fn offer_display(&mut self) -> io::Result<()> {
        if self.state != State::Starting
            || self.display.is_some()
            || self
                .start
                .bind
                .services
                .iter()
                .any(|(name, _)| name == "display")
        {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let config = self
            .start
            .display
            .as_ref()
            .and_then(|(view, _)| view.configuration())
            .ok_or(io::ErrorKind::NotConnected)?;
        if let Some(profile) = self.start.profile {
            let (uid, target) = (self.start.uid, self.start.bind.info.target_sdk_version);
            let holds = |name| {
                (self.start.permissions)
                    .check(Some(name), uid, 0, uid)
                    .is_ok_and(|answer| answer == crate::android::permissions::PERMISSION_GRANTED)
            };
            // AlarmManager's changes start at S and, for USE_EXACT_ALARM, T.
            let exact = facades::ExactAlarms {
                restricted: target >= 31,
                granted: target >= 33 && holds("android.permission.USE_EXACT_ALARM"),
            };
            let wake_lock = holds("android.permission.WAKE_LOCK");
            // Nobody needed the permission before Q.
            let full_screen = target < 29 || holds("android.permission.USE_FULL_SCREEN_INTENT");
            self.facades = Some(
                Facades::new(self.app, config.density_dpi(), profile)
                    .with_grants(exact, wake_lock)
                    .with_full_screen_intents(full_screen)
                    .with_all_files(self.start.permissions.all_files(uid))
                    .with_install_packages(self.start.permissions.install_packages(uid) == Some(true))
                    .with_battery_optimization(
                        self.start.permissions.battery_optimization(uid) == Some(true),
                    )
                    .with_network(facades::NetworkGrants {
                        access: holds("android.permission.ACCESS_NETWORK_STATE"),
                        change: holds("android.permission.CHANGE_NETWORK_STATE"),
                        internet: holds("android.permission.INTERNET"),
                    }),
            );
        }
        self.display = Some(DisplayManager::new(self.app, config));
        self.start
            .bind
            .services
            .push(("display".into(), Binder::Local(DISPLAY_NODE)));
        Ok(())
    }

    pub(crate) fn arm_finish(&mut self, timeout: Duration) -> io::Result<FinishRequest> {
        if self.state != State::Starting
            || self.drain.is_some()
            || timeout.is_zero()
            || !self.start.valid_target()
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let [reader, writer] = pipe(true)?;
        self.drain = Some(Drain {
            reader,
            timeout,
            deadline: None,
        });
        Ok(FinishRequest {
            writer,
            pid: self.start.pid,
            requested: false,
        })
    }

    /// The app itself, in the process of the Activity or in another.
    fn own_process(&self, call: &Call<'_>) -> bool {
        call.uid == self.start.uid
            && (call.pid == self.start.pid || self.companions.contains(call.pid))
    }

    fn session_client(&self, call: &Call<'_>) -> bool {
        self.active() && self.start.check_display().is_ok() && self.own_process(call)
    }

    // Binder strips the sender PID on one-way transactions. These nodes
    // request the sender SID and belong to one private visual domain.
    fn session_notification(&self, call: &Call<'_>) -> bool {
        self.active()
            && self.start.check_display().is_ok()
            && call.pid == 0
            && call.uid == self.start.uid
            && FixturePrincipal::matches_visual_context(call.security_context)
    }

    fn release_thread(&mut self, died: bool) -> io::Result<()> {
        if let Some(thread) = self.thread.take() {
            self.app.forget(thread, died)?;
        }
        Ok(())
    }

    // Transport EOF alone never certifies an orderly activity drain.
    /// The app changed one of its components and did not ask to stay.
    fn ends_app(&self) -> bool {
        (self.start.packages.as_ref()).is_some_and(|packages| packages.ends_app)
    }

    fn drained(mut self) -> io::Result<DrainedActivity> {
        let callbacks = self
            .display
            .as_mut()
            .map(DisplayManager::release)
            .transpose();
        let clients = self.facades.as_mut().map(Facades::release).transpose();
        self.neighbors.close(self.app);
        self.services.close(self.app);
        self.companions.close(self.app);
        // Each successful watch owns a distinct cookie. Do not retry a
        // failed release or skip unrelated watches because one failed.
        let mut released = Ok(());
        for (_, provider) in std::mem::take(&mut self.providers) {
            released = released.and(self.app.forget(provider, false));
        }
        released.and(self.release_thread(false))?;
        callbacks?;
        clients?;
        if self.state != State::Destroyed {
            self.state = State::Lost;
            if self.ends_app() {
                return Err(io::Error::other(CHANGED));
            }
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        Ok(DrainedActivity {
            pid: self.start.pid,
            sequence: self.start.start_seq,
        })
    }

    fn send(&mut self, code: u32, parcel: Parcel) -> Result<(), Refusal> {
        if self.rest.is_some() {
            return self.hold(code, parcel);
        }
        let Some(thread) = self.thread else {
            self.state = State::Lost;
            return Err(out_of_order(self.state));
        };
        self.app.send(thread, code, parcel).map_err(|error| {
            self.state = State::Lost;
            eprintln!("activity-authority: send code={code} failed: {error}");
            Refusal::Exception(EX_ILLEGAL_STATE, "application thread unavailable".into())
        })
    }

    fn set_process_state(&mut self, state: i32) -> Result<(), Refusal> {
        let mut writer = Writer::default();
        writer.interface(bind::DESCRIPTOR).i32(state);
        self.send(SET_PROCESS_STATE, Parcel::new(writer.bytes, Vec::new()))
    }

    fn schedule(&mut self, items: &[Item]) -> Result<(), Refusal> {
        let (bytes, offsets) = transaction::schedule(&self.with_process(items));
        self.send(
            transaction::SCHEDULE_TRANSACTION,
            Parcel::new(bytes, offsets),
        )
    }

    fn token(&self) -> Token {
        Token::Node(self.handoff.node())
    }

    /// The process has its thread: bind it.
    fn attach(&mut self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        let thread = request.handle().map_err(malformed)?;
        let seq = request.i64().map_err(malformed)?;
        finish(request)?;
        if self.state != State::Starting {
            return Err(out_of_order(self.state));
        }
        if thread == 0 || seq != self.start.start_seq {
            return Err(Refusal::Exception(EX_SECURITY, "unknown start".into()));
        }
        let bind = &self.start.bind;
        if !self.start.valid_target() {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "invalid binding identity".into(),
            ));
        }
        let parcel = bind
            .parcel(self.start.font_map.as_ref())
            .map_err(|error| unanswered(format!("bindApplication: {error}")))?;
        self.app
            .watch(thread)
            .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "thread unavailable".into()))?;
        self.thread = Some(thread);
        self.state = State::Attached;
        // These two come before anything that waited for the process.
        let rest = self.rest.take();
        // The outbound parcel now owns the reference through delivery.
        if self.start.spawn.is_none() {
            self.start.font_map = None;
        }
        let sent = self.send(bind::BIND_APPLICATION, parcel);
        // Keep the published endpoint for the lifetime of this task.
        // A later name lookup could resolve a different publisher.
        if self.window.is_some() {
            self.start
                .bind
                .services
                .retain(|(name, _)| name != "window");
        }
        sent?;
        self.set_process_state(PROCESS_STATE_CACHED_EMPTY)?;
        self.rest = rest;
        Ok(())
    }

    fn launch_items(launch: Box<LaunchActivity>, token: Token) -> [Item; 2] {
        [
            Item::Launch(launch),
            Item::Resume {
                token,
                proc_state: -1,
                update_proc_state: false,
                forward: true,
                send_compat_fake_focus: false,
            },
        ]
    }

    /// `ActivityTaskSupervisor.realStartActivityLocked` for the one activity.
    fn launch(&mut self) -> Result<(), Refusal> {
        self.opened();
        let offset = self.handoff.node() - ACTIVITY_TOKEN;
        let extras = self.start.launch.intent.extras.take();
        let mut launch = self.start.launch.clone();
        launch.intent.extras = extras;
        launch.token = self.token();
        launch.assist_token = Token::Node(ASSIST_TOKEN + offset);
        launch.shareable_activity_token = Token::Node(SHAREABLE_TOKEN + offset);
        launch.initial_caller_info_access_token = Token::Node(CALLER_INFO_TOKEN + offset);
        launch.activity_client_controller = Token::Null;
        launch.task_fragment_token = Token::Null;
        self.schedule(&Self::launch_items(Box::new(launch), self.token()))?;
        self.schedule(&[Item::TopResumedChange {
            token: self.token(),
            on_top: true,
        }])?;
        if offset == 0 {
            self.set_process_state(PROCESS_STATE_TOP)?;
        }
        self.state = State::Resumed;
        self.close_if_asked();
        Ok(())
    }

    /// The activity's window drew its first frame, as the session
    /// authority reports it (G9.9.3b). Without shell transitions, r1 tells
    /// the app twice that its enter animation is complete: when the token
    /// becomes visible with no entrance animation, and when the legacy app
    /// transition finishes.
    pub(crate) fn window_drawn(&mut self, pid: u32) {
        if pid != self.start.pid || self.state != State::Resumed || self.window_drawn {
            return;
        }
        self.window_drawn = true;
        if self.stop_covered().is_err() {
            return;
        }
        for _ in 0..2 {
            let mut writer = Writer::default();
            let mut offsets = Vec::new();
            writer.interface(bind::DESCRIPTOR);
            push_binder(&mut writer, &mut offsets, self.handoff.node());
            if self
                .send(
                    SCHEDULE_ENTER_ANIMATION_COMPLETE,
                    Parcel::new(writer.bytes, offsets),
                )
                .is_err()
            {
                return;
            }
        }
        self.settle();
    }

    /// References that no Intent keeps any more. Between two calls, because a
    /// call may bring the same one back, and the broker only watches it again
    /// after it told that the last watch ended.
    fn let_go(&mut self) {
        for handle in self.released.take() {
            self.services.release(self.app, handle);
        }
    }

    /// The session ends: the activity loses the top and pauses as finishing.
    pub(crate) fn finish(&mut self) -> io::Result<()> {
        // Without an Activity there is nothing to pause.
        if self.start.background && matches!(self.state, State::Starting | State::Attached) {
            self.window = None;
            self.state = State::Destroyed;
            return Ok(());
        }
        if self.state == State::Pausing
            && let Some(done) = self.finish_paused()
        {
            self.window = None;
            return done.map_err(|_| io::ErrorKind::BrokenPipe.into());
        }
        // The window goes once, after both Activities have their place.
        if self.state == State::Pausing || (self.state == State::Resumed && self.in_between()) {
            self.task.close = true;
            return Ok(());
        }
        if self.state != State::Resumed {
            eprintln!(
                "activity-authority: close asked while {:?}, {}",
                self.state,
                self.handoff.name()
            );
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.window = None;
        self.pause(true)
            .map_err(|_| io::ErrorKind::BrokenPipe.into())
    }

    fn pause(&mut self, finishing: bool) -> Result<(), Refusal> {
        self.pause_for(finishing, !finishing)
    }

    fn pause_for(&mut self, finishing: bool, user_leaving: bool) -> Result<(), Refusal> {
        self.state = State::Pausing;
        self.schedule(&[
            Item::TopResumedChange {
                token: self.token(),
                on_top: false,
            },
            Item::Pause {
                token: self.token(),
                finished: finishing,
                user_leaving,
                dont_report: false,
                auto_entering_pip: false,
            },
        ])
    }

    /// `getMimeTypeFilterAsync`, asked after no provider was found. The app
    /// waits for the callback, so an absent provider answers no type.
    fn mime_type(&mut self, request: &mut Reader<'_>) -> io::Result<()> {
        if request.i32()? != 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let uri = provider::read_uri(request).map_err(|_| io::ErrorKind::InvalidData)?;
        let user = request.i32()?;
        if user != 0 || request.i32()? != 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let callback = request.handle()?;
        if !request.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // No running provider has it, so only the storage of media may know.
        if let Some(kind) = self.media().kind(&uri) {
            return self
                .app
                .send(callback, 1, provider::type_answer(Some(kind)));
        }
        let mut empty = Writer::default();
        empty.interface("android.os.IRemoteCallback").i32(1).i32(0);
        (self.app).send(callback, 1, Parcel::new(empty.bytes, Vec::new()))
    }

    /// The media the app may read now.
    fn media(&self) -> media::Media {
        let (uid, target) = (self.start.uid, self.start.bind.info.target_sdk_version);
        let holds = |name| {
            (self.start.permissions)
                .check(Some(name), uid, 0, uid)
                .is_ok_and(|answer| answer == crate::android::permissions::PERMISSION_GRANTED)
        };
        // READ_MEDIA_* took its place in Tiramisu.
        let old = target < 33 && holds("android.permission.READ_EXTERNAL_STORAGE");
        media::Media {
            root: (self.start.shared_storage.as_ref()).and_then(|storage| {
                crate::platforms::private_files::open_directory(storage, b"0")
                    .inspect_err(|error| eprintln!("media: no shared storage: {error}"))
                    .ok()
            }),
            access: media::Access {
                all: self.start.permissions.all_files(uid),
                images: old || holds("android.permission.READ_MEDIA_IMAGES"),
                video: old || holds("android.permission.READ_MEDIA_VIDEO"),
                audio: old || holds("android.permission.READ_MEDIA_AUDIO"),
            },
        }
    }

    /// `getContentProvider` for the providers this regime serves.
    fn content_provider(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
        offsets: &mut Vec<u64>,
    ) -> Result<(), Refusal> {
        let caller = request.handle().map_err(malformed)?;
        let package = request.string().map_err(malformed)?;
        let name = request.string().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        let stable = request.i32().map_err(malformed)? != 0;
        finish(request)?;
        if Some(caller) != self.thread_of(call.pid) || package != self.start.bind.package_name {
            return Err(Refusal::Exception(EX_SECURITY, "caller".into()));
        }
        let Some((info, _)) = &self.start.settings else {
            return Err(unanswered("no settings provider"));
        };
        let own = match name.as_str() {
            documents::AUTHORITY => Some(documents::PROVIDER_NODE),
            media::AUTHORITY if self.start.shared_storage.is_some() => Some(media::PROVIDER_NODE),
            _ => None,
        };
        if let Some(node) = own.filter(|_| user == 0) {
            let mut info = info.clone();
            info.authority = Some(name);
            reply.i32(1);
            info.write_to(reply);
            push_binder(reply, offsets, node);
            push_binder(reply, offsets, CONNECTION_NODE);
            reply.i32(1).i32(0);
            return Ok(());
        }
        if info.authority.as_deref() != Some(name.as_str()) || user != 0 {
            if user != 0 {
                return Err(unanswered(format!("provider {name} user {user}")));
            }
            if self.sibling_provider(call.pid, &name, caller, reply, offsets)?
                || self.other_provider(&name, caller, stable, reply, offsets)?
            {
                return Ok(());
            }
            // No app has it that this one sees. r1 answers no holder.
            eprintln!("activity-authority: no provider for {name}");
            reply.i32(0);
            return Ok(());
        }
        reply.i32(1);
        info.write_to(reply);
        push_binder(reply, offsets, SETTINGS_NODE);
        push_binder(reply, offsets, CONNECTION_NODE);
        // noReleaseNeeded: the provider lives as long as the environment.
        reply.i32(1).i32(0);
        self.settings_issued = true;
        Ok(())
    }

    fn activity(&self, request: &mut Reader<'_>) -> Result<(), Refusal> {
        match request.nullable_local_binder().map_err(malformed)? {
            Some(node) if node == self.handoff.node() => Ok(()),
            _ => Err(Refusal::Exception(EX_SECURITY, "unknown activity".into())),
        }
    }

    // Retain only the handles validated against this process's binding.
    fn publish_providers(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        if self.state != State::Attached || self.providers_published {
            return Err(out_of_order(self.state));
        }
        let thread = (self.thread).ok_or_else(|| out_of_order(self.state))?;
        let handles = published_providers(&self.start.bind, thread, call, request)?;
        for (place, handle) in handles.into_iter().enumerate() {
            self.app
                .watch(handle)
                .map_err(|_| Refusal::Exception(EX_ILLEGAL_STATE, "provider unavailable".into()))?;
            self.providers.push((place, handle));
        }
        self.providers_published = true;
        Ok(())
    }

    fn dispatch(&mut self, call: &Call<'_>) -> Result<Parcel, Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        let mut reply = Writer::default();
        let mut offsets = Vec::new();
        reply.i32(0);
        if !self.active() {
            return Err(out_of_order(self.state));
        }
        let own = self.own_process(call);
        match (call.node, call.code) {
            // An update of that package would end this process. None happens
            // while the session has it open.
            (ACTIVITY_MANAGER_NODE, pages::ADD_PACKAGE_DEPENDENCY) if own => {}
            (
                ACTIVITY_MANAGER_NODE,
                ATTACH_APPLICATION | PUBLISH_CONTENT_PROVIDERS | FINISH_ATTACH_APPLICATION,
            ) if own && call.pid != self.start.pid => {
                self.companion_call(call, &mut request)?;
            }
            (
                ACTIVITY_MANAGER_NODE,
                GET_INTENT_SENDER_WITH_FEATURE | CANCEL_INTENT_SENDER | GET_INFO_FOR_INTENT_SENDER,
            ) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                if !self.session_client(call) {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "PendingIntent outside the admitted session".into(),
                    ));
                }
                if call.code == CANCEL_INTENT_SENDER {
                    self.senders.cancel(&mut request)?;
                    return Ok(Parcel::new(reply.bytes, offsets));
                }
                let bind = &self.start.bind;
                if call.code == GET_INFO_FOR_INTENT_SENDER {
                    (self.senders).describe(
                        &bind.package_name,
                        call.uid,
                        &mut request,
                        &mut reply,
                    )?;
                    return Ok(Parcel::new(reply.bytes, offsets));
                }
                let target = bind.info.target_sdk_version;
                match (self.senders).get(&bind.package_name, target, &mut request)? {
                    Some(node) => push_binder(&mut reply, &mut offsets, node),
                    None => reply.null_binder(),
                }
                return Ok(Parcel::new(reply.bytes, offsets));
            }
            (ACTIVITY_MANAGER_NODE, CHECK_PERMISSION_FOR_DEVICE) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                let permission = request.nullable_string().map_err(malformed)?;
                // The visual profile has no process-specific denials or guest
                // system_server PID. The parcel PID never identifies the caller.
                let _pid = request.i32().map_err(malformed)?;
                let uid = request.i32().map_err(malformed)?;
                let device = request.i32().map_err(malformed)?;
                finish(&request)?;
                let uid = u32::try_from(uid).map_err(|_| unanswered("negative uid"))?;
                if call.uid == self.start.uid
                    && let Some(others) = &mut self.start.others
                    && others.package(uid).is_some()
                {
                    let granted = permission.is_some() && others.admits(uid, permission.as_deref());
                    reply.i32(if granted { 0 } else { -1 });
                    return Ok(Parcel::new(reply.bytes, offsets));
                }
                if uid == self.start.uid
                    && call.uid == uid
                    && let Some(permission) = &permission
                {
                    self.refresh_for(permission);
                }
                let result = self
                    .start
                    .permissions
                    .check(permission.as_deref(), uid, device, call.uid)
                    // Internal diagnostics can name an app hidden from the caller.
                    .map_err(|_| unanswered("permission check outside the admitted profile"))?;
                reply.i32(result);
                return Ok(Parcel::new(reply.bytes, offsets));
            }
            (ACTIVITY_MANAGER_NODE, code) if neighbors::providers::answers(code) => {
                self.provider_call(call, &mut request, &mut reply)?;
            }
            _ if !own => {
                return Err(Refusal::Exception(
                    EX_SECURITY,
                    "not the started app".into(),
                ));
            }
            (ACTIVITY_MANAGER_NODE, SEND_INTENT_SENDER) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                reply.i32(self.send_sender(&mut request)?);
            }
            (ACTIVITY_MANAGER_NODE, code) if processes::answers(code) => {
                self.process_call(call, &mut request, &mut reply)?
            }
            (ACTIVITY_MANAGER_NODE, code) if broadcasts::answers(code) => {
                self.broadcast_call(call, &mut request, &mut reply)?;
            }
            (ACTIVITY_MANAGER_NODE, code) if services::answers(code) => {
                self.service_call(call, &mut request, &mut reply, &mut offsets)?;
            }
            (MOUNT_NODE, _) => self.storage_call(call, &mut request, &mut reply)?,
            (STORAGE_STATS_NODE, _) => self.storage_stats_call(call, &mut request, &mut reply)?,
            (USER_NODE, GET_PROFILE_IDS) => {
                request.interface(USER_MANAGER).map_err(malformed)?;
                let user = request.i32().map_err(malformed)?;
                request.i32().map_err(malformed)?; // only enabled ones
                finish(&request)?;
                if user != 0 {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "user outside the admitted session".into(),
                    ));
                }
                reply.i32(1).i32(0); // user 0 alone, without a work profile
            }
            (USER_NODE, IS_USER_UNLOCKING_OR_UNLOCKED | IS_USER_UNLOCKED) => {
                request
                    .interface(USER_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                let user = request.i32().map_err(malformed)?;
                finish(&request)?;
                if user != 0 || !call.objects.is_empty() {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "user outside the admitted session".into(),
                    ));
                }
                // The only runnable user is 0. Its CE storage has already
                // passed prepareUserStorage. Never infer this from a path.
                self.storage
                    .ok_or_else(|| unanswered("no CE lease"))?
                    .check()
                    .map_err(|_| out_of_order(self.state))?;
                reply.i32(1);
            }
            (ACTIVITY_MANAGER_NODE, ATTACH_APPLICATION) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                self.attach(&mut request)?;
            }
            (ACTIVITY_MANAGER_NODE, PUBLISH_CONTENT_PROVIDERS) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                self.publish_providers(call, &mut request)?;
            }
            (ACTIVITY_MANAGER_NODE, FINISH_ATTACH_APPLICATION) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                let seq = request.i64().map_err(malformed)?;
                let _created = request.i64().map_err(malformed)?;
                finish(&request)?;
                if self.state != State::Attached
                    || seq != self.start.start_seq
                    || self.start.bind.providers.is_empty() == self.providers_published
                {
                    return Err(out_of_order(self.state));
                }
                if !self.start.background {
                    self.launch()?;
                }
                if self.rested()? {
                    self.show_screens();
                } else {
                    self.admit_neighbors();
                }
            }
            (ACTIVITY_MANAGER_NODE, GET_CONTENT_PROVIDER) => {
                request
                    .interface(ACTIVITY_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                self.content_provider(call, &mut request, &mut reply, &mut offsets)?;
            }
            (ACTIVITY_TASK_MANAGER_NODE, START_ACTIVITY) => {
                request
                    .interface(ACTIVITY_TASK_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                reply.i32(self.start_activity(call, &mut request)?);
            }
            (ACTIVITY_TASK_MANAGER_NODE, GET_ACTIVITY_CLIENT_CONTROLLER) => {
                request
                    .interface(ACTIVITY_TASK_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                finish(&request)?;
                push_binder(&mut reply, &mut offsets, CONTROLLER_NODE);
            }
            (ACTIVITY_TASK_MANAGER_NODE, GET_DEVICE_CONFIGURATION_INFO) => {
                request
                    .interface(ACTIVITY_TASK_MANAGER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                finish(&request)?;
                let config = &self.start.bind.config;
                // INPUT_FEATURE_FIVE_WAY_NAV for a d-pad or a trackball, and
                // INPUT_FEATURE_HARD_KEYBOARD for one that has keys.
                let features = i32::from(matches!(config.navigation, 2 | 3)) << 1
                    | i32::from(!matches!(config.keyboard, 0 | 1));
                reply.i32(1).i32(config.touchscreen).i32(config.keyboard);
                reply.i32(config.navigation).i32(features).i32(GL_ES_VERSION);
            }
            (CONTROLLER_NODE, code) => {
                if !FixturePrincipal::matches_visual_context(call.security_context)
                    || self.start.check_display().is_err()
                {
                    return Err(Refusal::Exception(
                        EX_SECURITY,
                        "inactive Activity controller".into(),
                    ));
                }
                request
                    .interface(CLIENT_CONTROLLER)
                    .map_err(|_| Refusal::Exception(EX_SECURITY, "interface".into()))?;
                match code {
                    FINISH_ACTIVITY => {
                        self.finish_activity(call, &mut request)?;
                        reply.i32(1);
                    }
                    FINISH_ACTIVITY_AFFINITY => {
                        self.finish_affinity(call, &mut request)?;
                        reply.i32(1);
                    }
                    WILL_ACTIVITY_BE_VISIBLE => {
                        let token = self.task_member(call, &mut request)?;
                        finish(&request)?;
                        reply.i32(i32::from(token.is_some_and(|t| self.will_be_visible(t))));
                    }
                    GET_CALLING_ACTIVITY | GET_CALLING_PACKAGE => {
                        let token = self.task_member(call, &mut request)?;
                        finish(&request)?;
                        let caller = token
                            .and_then(|token| self.result_caller(token))
                            .map(|launch| &launch.info.component.item);
                        let other = token.and_then(|token| self.screen_caller(token));
                        let package = (caller.and_then(|item| item.package_name.as_deref()))
                            .or(other.map(|(package, _)| package));
                        let class = (caller.and_then(|item| item.name.as_deref()))
                            .or(other.map(|(_, class)| class));
                        match (code, package, class) {
                            (GET_CALLING_PACKAGE, Some(package), _) => {
                                reply.string(package);
                            }
                            (GET_CALLING_PACKAGE, None, _) => {
                                reply.i32(-1);
                            }
                            (_, Some(package), Some(class)) => {
                                reply.i32(1).string(package).string(class);
                            }
                            _ => {
                                reply.i32(0);
                            }
                        }
                    }
                    // A stopped one asks too, when it recreates itself, and
                    // so does one that is already gone.
                    GET_DISPLAY_ID => {
                        self.task_member(call, &mut request)?;
                        finish(&request)?;
                        reply.i32(0);
                    }
                    GET_TASK_FOR_ACTIVITY => {
                        let token = self.task_member(call, &mut request)?;
                        let only_root = request.i32().map_err(malformed)? != 0;
                        finish(&request)?;
                        let id = token.filter(|token| !only_root || self.is_root(*token));
                        reply.i32(id.map_or(-1, |_| TASK_ID));
                    }
                    // The host owns the window of the task. It stays in
                    // front, which r1 answers for a pinned task.
                    MOVE_ACTIVITY_TASK_TO_BACK => {
                        self.task_member(call, &mut request)?;
                        request.i32().map_err(malformed)?;
                        finish(&request)?;
                        reply.i32(0);
                    }
                    // The task description only colours recents, which this
                    // runtime does not show. The window of an Activity that is
                    // gone may still send its last one.
                    SET_TASK_DESCRIPTION => {
                        self.task_member(call, &mut request)?;
                    }
                    // One Activity takes the place of another at once here, so
                    // there is no animation to replace.
                    OVERRIDE_PENDING_TRANSITION => {
                        self.task_member(call, &mut request)?;
                    }
                    SET_REQUESTED_ORIENTATION => self.request_orientation(call, &mut request)?,
                    GET_REQUESTED_ORIENTATION => {
                        reply.i32(self.requested_orientation(call, &mut request)?);
                    }
                    ACTIVITY_TOP_RESUMED_STATE_LOST => finish(&request)?,
                    ACTIVITY_PAUSED => {
                        if call.objects != [request.position()] {
                            return Err(Refusal::Exception(
                                EX_SECURITY,
                                "invalid pause token".into(),
                            ));
                        }
                        self.activity(&mut request)?;
                        finish(&request)?;
                        self.paused()?;
                    }
                    code => return Err(unanswered(format!("controller code {code}"))),
                }
            }
            (node, code) => return Err(unanswered(format!("node {node} code {code}"))),
        }
        Ok(Parcel::new(reply.bytes, offsets))
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    /// What an alarm that is due asks for. One that cannot be delivered is
    /// reported and does not come back.
    /// Follows the shared storage while the app observes its media.
    fn tell_media_observers(&mut self) {
        let Some(facades) = &self.facades else {
            return;
        };
        if !facades.observes_media() {
            self.observed = None;
            return;
        }
        let news = match &mut self.observed {
            Some(None) => return,
            Some(Some(observed)) => observed.news(),
            None => {
                let Some(root) = self.media().root else {
                    return;
                };
                media::Observed::new(root).map(|observed| {
                    self.observed = Some(Some(observed));
                    Vec::new()
                })
            }
        };
        match news {
            Ok(news) => {
                for (flags, uris) in news {
                    facades.changed(flags, &uris, None);
                }
            }
            Err(error) => {
                eprintln!("media: changes of the storage not followed: {error}");
                self.observed = Some(None);
            }
        }
    }

    fn fire_alarms(&mut self) -> io::Result<()> {
        if !self.bound() {
            return Ok(());
        }
        let Some(facades) = &mut self.facades else {
            return Ok(());
        };
        for sender in facades.due_alarms()? {
            match self.send_pending(Some(sender), None, None) {
                Ok(result) => eprintln!("alarm: fired result={result}"),
                Err(Refusal::Exception(_, reason)) => eprintln!("alarm: not delivered: {reason}"),
            }
        }
        Ok(())
    }
}

impl<A: App> Service for ActivityAuthority<'_, A> {
    fn event_source(&mut self) -> io::Result<Option<HostEvent<'_>>> {
        self.let_go();
        self.start.check_display()?;
        let Some(drain) = &mut self.drain else {
            return Ok(None);
        };
        if drain.deadline.is_some_and(|limit| Instant::now() >= limit) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        loop {
            match read_marker(drain.reader.as_fd()) {
                Ok(()) if drain.deadline.is_none() => {
                    let deadline = Instant::now()
                        .checked_add(drain.timeout)
                        .ok_or(io::ErrorKind::InvalidInput)?;
                    drain.deadline = Some(deadline);
                    self.finish()?;
                    break;
                }
                Ok(()) => return Err(io::ErrorKind::InvalidData.into()),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => return Err(error),
            }
        }
        while let Some(reply) = match &mut self.start.actions {
            Some(actions) => actions.reply()?,
            None => None,
        } {
            self.notice_answered(reply);
        }
        let choice = match &mut self.start.actions {
            Some(actions) => actions.selection()?,
            None => None,
        };
        if let Some(Choice::Document(path)) = choice {
            self.document_chosen(path)?;
        } else if let Some(Choice::Permission(allow)) = choice {
            self.permission_answered(allow)?;
        } else if let Some(Choice::Account(index)) = choice {
            self.choice_answered(index)?;
        } else if let Some(Choice::Settings) = choice {
            self.settings_left()?;
        } else if let Some(Choice::Language(index)) = choice {
            let (token, tags) = self.picker.take().ok_or(io::ErrorKind::InvalidData)?;
            if index != u16::MAX
                && self.state == State::Resumed
                && self.token() == token
                && self.drain.as_ref().is_some_and(|d| d.deadline.is_none())
                && let Some(languages) = &mut self.start.languages
            {
                let tag = if index == 0 {
                    ""
                } else {
                    tags.get(usize::from(index) - 1)
                        .ok_or(io::ErrorKind::InvalidData)?
                        .as_str()
                };
                (languages.save)(tag)?;
                languages.selected = (!tag.is_empty()).then(|| tag.to_owned());
                // The choice is already saved. A session that cannot apply
                // it now still opens with it the next time.
                if self.window_drawn
                    && let Err(Refusal::Exception(_, reason)) = self.change_language(tag)
                {
                    eprintln!("activity-authority: language kept for the next launch: {reason}");
                }
            }
        }
        self.apply_language();
        let retry = self.advance_requests();
        let mut deadline = self.drain.as_ref().and_then(|drain| drain.deadline);
        for retry in [retry, self.apply_size()].into_iter().flatten() {
            deadline = Some(deadline.map_or(retry, |limit| limit.min(retry)));
        }
        if let Some(facades) = &mut self.facades
            && let Some(expiry) =
                facades.toast_deadline(Instant::now(), || match &mut self.start.actions {
                    Some(actions) => actions.hide_toast(),
                    None => Ok(false),
                })?
        {
            deadline = Some(deadline.map_or(expiry, |limit| limit.min(expiry)));
        }
        self.fire_alarms()?;
        self.tell_media_observers();
        if let Some(facades) = &mut self.facades {
            facades.tell_network_callbacks();
        }
        for next in [
            self.restart_services(),
            self.attend_neighbors(),
            self.attend_broadcasts(),
            self.attend_jobs(),
        ]
        .into_iter()
        .flatten()
        {
            deadline = Some(deadline.map_or(next, |limit| limit.min(next)));
        }
        self.attend_accounts();
        self.attend_packages();
        self.attend_pages();
        if let Some(next) = self
            .facades
            .as_ref()
            .map(|f| f.next_alarm())
            .transpose()?
            .flatten()
        {
            deadline = Some(deadline.map_or(next, |limit| limit.min(next)));
        }
        Ok(self
            .drain
            .as_ref()
            .map(|drain| match (&self.start.display, deadline) {
                (Some((_, disconnect)), deadline) => HostEvent::Activity {
                    display: disconnect.as_fd(),
                    finish: drain.reader.as_fd(),
                    deadline,
                    choice: self.start.actions.as_ref().and_then(|a| a.pending()),
                    notices: self.start.actions.as_ref().and_then(|a| a.notices()),
                    storage: self.storage.map(|lease| lease.signal()),
                    media: (self.observed.iter().flatten().next()).map(media::Observed::signal),
                    network: self.facades.as_ref().and_then(|f| f.network_signal()),
                    pages: self.start.pages.as_ref().and_then(|p| p.signal()),
                    packages: self.start.others.as_ref().and_then(|o| o.packages_signal()),
                },
                (None, Some(limit)) => HostEvent::DisconnectUntil(drain.reader.as_fd(), limit),
                (None, None) => HostEvent::Readable(drain.reader.as_fd()),
            }))
    }

    fn active(&self) -> bool {
        !matches!(self.state, State::Destroyed | State::Lost) && !self.ends_app()
    }

    fn died(&mut self, cookie: u64) {
        if let Ok(handle) = u32::try_from(cookie) {
            self.companion_died(handle);
            self.neighbor_died(handle);
            self.service_binder_died(handle);
            self.forget_asked(handle);
            self.account_asker_died(handle);
            self.web_app_died(handle);
        }
        if let Some(facades) = &mut self.facades {
            facades.died(cookie);
        }
        if let Some(display) = &mut self.display {
            display.died(cookie);
        }
        if let Some(at) = (self.providers.iter()).position(|known| u64::from(known.1) == cookie) {
            let (_, provider) = self.providers.swap_remove(at);
            if let Err(error) = self.app.forget(provider, true) {
                eprintln!("activity-authority: release dead provider failed: {error}");
            }
        }
        if self
            .thread
            .is_some_and(|thread| u64::from(thread) == cookie)
        {
            self.state = State::Lost;
            if let Err(error) = self.release_thread(true) {
                eprintln!("activity-authority: release dead thread failed: {error}");
            }
        }
    }

    fn answer(&mut self, call: &Call<'_>) -> Parcel {
        self.answer_with_file(call, None)
    }

    fn answer_with_file(&mut self, call: &Call<'_>, input_file: Option<&File>) -> Parcel {
        if self.reply_flags(call.node, call.code) == STATUS_CODE {
            eprintln!(
                "activity-authority: unknown node={} code={} uid={}",
                call.node, call.code, call.uid
            );
            return Parcel::new(UNKNOWN_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
        }
        let session = matches!(call.node, USER_NODE | MOUNT_NODE | STORAGE_STATS_NODE);
        if session && !self.session_client(call) {
            let mut reply = Writer::default();
            reply
                .i32(EX_SECURITY)
                .string("service outside the admitted session")
                .i32(0);
            return Parcel::new(reply.bytes, Vec::new());
        }
        if call.node >= DISPLAY_NODE && !session {
            if self.session_client(call) {
                if call.node == documents::PROVIDER_NODE {
                    return self.documents.answer(call);
                }
                if call.node == media::PROVIDER_NODE {
                    let mut cursors = std::mem::take(&mut self.cursors);
                    let reply = self.media().answer(call, &mut cursors);
                    self.cursors = cursors;
                    return reply;
                }
                if cursor::Cursors::owns(call.node) {
                    return self.cursors.answer(call);
                }
                if call.node == facades::URI_GRANTS_NODE && !matches!(call.code, PING | INTERFACE) {
                    let package = &self.start.bind.package_name;
                    return self.documents.answer_grants(call, package);
                }
                if call.node == facades::LOCALE_NODE && !matches!(call.code, PING | INTERFACE) {
                    return self.answer_locales(call);
                }
                if call.node == facades::UI_MODE_NODE && !matches!(call.code, PING | INTERFACE) {
                    return self.answer_ui_mode(call);
                }
                if call.node == facades::PERMISSION_MANAGER_NODE
                    && !matches!(call.code, PING | INTERFACE)
                {
                    return self.permission_manager(call);
                }
                if !matches!(call.code, PING | INTERFACE)
                    && let Some(reply) = self.web_call(call)
                {
                    return reply;
                }
                if let Some(reply) = self.identity_call(call) {
                    return reply;
                }
                if call.node == facades::APP_OPS_NODE {
                    self.refresh_all_files();
                }
                let install_packages =
                    call.node == facades::APP_OPS_NODE && self.install_packages_allowed();
                let battery_optimization =
                    call.node == facades::DEVICE_IDLE_NODE && self.battery_optimization_allowed();
                if call.node == facades::CONTENT_NODE {
                    self.find_observed(call);
                }
                let notifications =
                    call.node == facades::NOTIFICATION_NODE && self.notifications_allowed();
                let exact_alarms = call.node == facades::ALARM_NODE && self.exact_alarms_allowed();
                if jobs::owns(call.node) {
                    return self.job_callback(call);
                }
                if call.node == facades::JOBS_NODE && !matches!(call.code, PING | INTERFACE) {
                    return self.job_call(call);
                }
                if package_installer::PackageInstaller::owns(call.node) {
                    return self.package_installer_call(call, input_file);
                }
                if call.node == facades::ACCOUNT_NODE && !matches!(call.code, PING | INTERFACE) {
                    self.find_authenticators(call.code);
                    if accounts::answers(call.code) {
                        return self.account_call(call);
                    }
                }
                if call.node >= FIRST_FACADE_NODE
                    && let Some(facades) = &mut self.facades
                {
                    facades.allow_notifications(notifications);
                    if exact_alarms {
                        facades.allow_exact_alarms();
                    }
                    if call.node == facades::APP_OPS_NODE {
                        facades.set_install_packages(install_packages);
                    }
                    if call.node == facades::DEVICE_IDLE_NODE {
                        facades.set_battery_optimization(battery_optimization);
                    }
                    let resumed = self.state == State::Resumed;
                    let settings = self.start.settings.as_ref().map(|(_, s)| s);
                    let reply = facades.answer_with_toast(
                        &self.start.bind.package_name,
                        settings,
                        call,
                        |action| tell_mac(&mut self.start.actions, resumed, action),
                    );
                    if call.node == facades::CONTENT_NODE {
                        // Followed before the app goes on, so it hears of
                        // what it does next.
                        self.tell_media_observers();
                        if call.code == facades::content::NOTIFY && reply.bytes == [0; 4] {
                            self.tell_neighbors(call);
                        }
                    }
                    return reply;
                }
                let local = Call {
                    node: NODE,
                    ..*call
                };
                if call.node == PACKAGE_NODE {
                    if call.code == package_installer::GET_PACKAGE_INSTALLER {
                        let mut reply = Writer::default();
                        let mut offsets = Vec::new();
                        let mut request = Reader::with_objects(call.parcel, call.objects);
                        match request.interface(crate::android::package::authority::DESCRIPTOR) {
                            Ok(()) if request.is_empty() && call.objects.is_empty() => {
                                reply.i32(0);
                                push_binder(
                                    &mut reply,
                                    &mut offsets,
                                    package_installer::PACKAGE_INSTALLER_NODE,
                                );
                            }
                            _ => {
                                reply
                                    .i32(EX_SECURITY)
                                    .string("invalid getPackageInstaller request")
                                    .i32(0);
                            }
                        }
                        return Parcel::new(reply.bytes, offsets);
                    }
                    self.find_packages(&local);
                    if call.code == crate::android::package::authority::HAS_SYSTEM_FEATURE
                        && self.has_web_feature(&local)
                    {
                        let mut reply = Writer::default();
                        reply.i32(0).i32(1);
                        return Parcel::new(reply.bytes, Vec::new());
                    }
                    if self.start.packages.is_some() {
                        let can_install = self.install_packages_allowed();
                        if let Some(packages) = &mut self.start.packages {
                            packages.can_install_packages = can_install;
                            packages.store = self.start.permissions.store(self.start.uid);
                        }
                    }
                }
                match (call.node, &mut self.start.packages, &mut self.display) {
                    (PACKAGE_NODE, Some(packages), _) => {
                        // A grant can change in the session.
                        packages.requested = self.start.permissions.requested(self.start.uid);
                        return packages.answer(&local);
                    }
                    (DISPLAY_NODE, _, Some(display)) => return display.answer(&local),
                    _ => {}
                }
            }
            let mut reply = Writer::default();
            reply
                .i32(EX_SECURITY)
                .string("service outside the admitted session")
                .i32(0);
            return Parcel::new(reply.bytes, Vec::new());
        }
        if call.node == SETTINGS_NODE {
            if self.active()
                && self.bound()
                && self.settings_issued
                && self.own_process(call)
                && let Some((_, provider)) = &mut self.start.settings
            {
                if self.start.permissions.store(self.start.uid) {
                    provider.keep_for_itself();
                }
                // The anonymous node is the provider's root in this endpoint.
                return provider.answer(&Call {
                    node: NODE,
                    ..*call
                });
            }
            let mut reply = Writer::default();
            reply
                .i32(EX_SECURITY)
                .string("settings not acquired by the attached process")
                .i32(0);
            return Parcel::new(reply.bytes, Vec::new());
        }
        let mut reply = Writer::default();
        match call.code {
            PING => {}
            INTERFACE => match call.node {
                MOUNT_NODE => {
                    reply.string(storage::DESCRIPTOR);
                }
                STORAGE_STATS_NODE => {
                    reply.string(storage_stats::DESCRIPTOR);
                }
                USER_NODE => {
                    reply.string(USER_MANAGER);
                }
                ACTIVITY_TASK_MANAGER_NODE => {
                    reply.string(ACTIVITY_TASK_MANAGER);
                }
                CONTROLLER_NODE => {
                    reply.string(CLIENT_CONTROLLER);
                }
                // A plain Binder has no descriptor.
                node if node == CONNECTION_NODE || neighbors::providers::is_link(node) => {
                    reply.i32(-1);
                }
                _ => {
                    reply.string(ACTIVITY_MANAGER);
                }
            },
            _ => match self.dispatch(call) {
                Ok(parcel) => return parcel,
                Err(Refusal::Exception(exception, reason)) => {
                    eprintln!(
                        "activity-authority: unanswered node={} code={} uid={} exception={exception} reason={reason:?}",
                        call.node, call.code, call.uid
                    );
                    reply.i32(exception).string(&reason).i32(0);
                }
            },
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn oneway(&mut self, call: &Call<'_>) {
        if self.web_message(call) {
            return;
        }
        if self.neighbor_call(call) {
            return;
        }
        if self.account_answered(call) {
            return;
        }
        if call.node == ACTIVITY_MANAGER_NODE && call.code == broadcasts::FINISH {
            if let Err(Refusal::Exception(_, reason)) = self.receiver_finished(call) {
                eprintln!("broadcasts: finish: {reason}");
            }
            return;
        }
        if call.node == ACTIVITY_MANAGER_NODE && call.code == neighbors::providers::REMOVE_PROVIDER
        {
            let mut request = Reader::with_objects(call.parcel, call.objects);
            if let Err(Refusal::Exception(_, reason)) =
                self.provider_call(call, &mut request, &mut Writer::default())
            {
                eprintln!("neighbors: provider: {reason}");
            }
            return;
        }
        if (FIRST_SENDER_NODE..services::FIRST_SERVICE_NODE).contains(&call.node) {
            eprintln!("activity-authority: PendingIntent not sent, no component receives it");
            return;
        }
        if matches!(call.node, documents::PROVIDER_NODE | media::PROVIDER_NODE) {
            let answered = if self.session_notification(call) {
                provider::type_question(call).and_then(|(uri, callback)| {
                    let kind = if call.node == media::PROVIDER_NODE {
                        self.media().kind(&uri)
                    } else {
                        self.documents.kind(&uri)
                    };
                    self.app.send(callback, 1, provider::type_answer(kind))
                })
            } else {
                Err(io::ErrorKind::PermissionDenied.into())
            };
            if let Err(error) = answered {
                eprintln!("provider: unanswered oneway code={}: {error}", call.code);
            }
            return;
        }
        if call.node >= FIRST_FACADE_NODE && !package_installer::PackageInstaller::owns(call.node) {
            if self.session_notification(call)
                && let Some(facades) = &mut self.facades
            {
                facades.oneway(call, &self.start.bind.package_name);
            } else {
                eprintln!("activity-authority: rejected facade notification");
            }
            return;
        }
        if call.node == PACKAGE_NODE {
            if self.session_notification(call)
                && let Some(packages) = &mut self.start.packages
            {
                packages.oneway(&Call {
                    node: NODE,
                    ..*call
                });
            } else {
                eprintln!("activity-authority: rejected package notification");
            }
            return;
        }
        if call.node == self.handoff.node() && call.code == WINDOW_SIZED {
            if !self.window_sized(call) {
                eprintln!("activity-authority: rejected window size notification");
            }
            return;
        }
        if call.node == self.handoff.node() && matches!(call.code, WINDOW_DRAWN | WINDOW_PRESENTED)
        {
            if call.uid == 1000
                && call.pid == 0
                && call.security_context == b"u:r:surfaceflinger:s0\0"
                && call.objects.is_empty()
                && let Ok(bytes) = call.parcel.try_into()
            {
                let pid = u32::from_le_bytes(bytes);
                if call.code == WINDOW_DRAWN {
                    self.window_drawn(pid);
                } else if pid == self.start.pid {
                    self.window_presented = true;
                    if let Err(Refusal::Exception(_, reason)) = self.cover() {
                        eprintln!("activity-authority: {reason}");
                    }
                }
            } else {
                eprintln!("activity-authority: rejected window draw notification");
            }
            return;
        }
        let mut request = Reader::with_objects(call.parcel, call.objects);
        if call.node == ACTIVITY_MANAGER_NODE
            && call.code == services::SERVICE_DONE_EXECUTING
            && self.session_notification(call)
            && request.interface(ACTIVITY_MANAGER).is_ok()
            && self.service_done(&mut request)
        {
            return;
        }
        if call.node == ACTIVITY_MANAGER_NODE
            && call.code == GET_MIME_TYPE_FILTER_ASYNC
            && self.session_notification(call)
        {
            let mut request = Reader::with_objects(call.parcel, call.objects);
            if let Err(error) = request
                .interface(ACTIVITY_MANAGER)
                .and_then(|()| self.mime_type(&mut request))
            {
                eprintln!("activity-authority: type not answered: {error}");
            }
            return;
        }
        if call.node == ACTIVITY_MANAGER_NODE
            && call.code == processes::FROZEN_BINDER_TRANSACTION_DETECTED
            && self.session_notification(call)
        {
            let mut request = Reader::with_objects(call.parcel, call.objects);
            let parsed = request.interface(ACTIVITY_MANAGER).and_then(|()| {
                let debug_pid = request.i32()?;
                let code = request.i32()?;
                let flags = request.i32()?;
                let err = request.i32()?;
                finish(&request)
                    .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
                Ok((debug_pid, code, flags, err))
            });
            match parsed {
                Ok((debug_pid, code, flags, err)) if call.objects.is_empty() => {
                    eprintln!(
                        "activity-authority: frozen binder notice debug_pid={debug_pid} code={code} flags={flags:#x} err={err}"
                    );
                }
                _ => {
                    eprintln!(
                        "activity-authority: rejected frozen binder notice uid={}",
                        call.uid
                    );
                }
            }
            return;
        }
        let accepted = call.node == CONTROLLER_NODE
            && self.session_notification(call)
            && request.interface(CLIENT_CONTROLLER).is_ok()
            && match call.code {
                ACTIVITY_IDLE => self.activity(&mut request).is_ok(),
                REPORT_SIZE_CONFIGURATIONS => self.size_buckets(call, &mut request).is_ok(),
                ACTIVITY_LOCAL_RELAUNCH | ACTIVITY_RELAUNCHED => {
                    self.live_activity(call, &mut request).is_ok()
                }
                ACTIVITY_STOPPED => self.stopped(call, &mut request),
                ACTIVITY_RESUMED => self.resumed(call, &mut request),
                ACTIVITY_DESTROYED => self.destroyed(call, &mut request),
                ON_BACK_PRESSED => self.back_pressed(call, &mut request).is_ok(),
                _ => false,
            };
        if !accepted {
            eprintln!(
                "activity-authority: unanswered oneway node={} code={} uid={}",
                call.node, call.code, call.uid
            );
        }
    }

    fn reply_flags(&self, node: u64, code: u32) -> u32 {
        if package_installer::PackageInstaller::owns(node) {
            return if package_installer::PackageInstaller::known(node, code) {
                0
            } else {
                STATUS_CODE
            };
        }
        if jobs::owns(node) {
            return if jobs::known(code) { 0 } else { STATUS_CODE };
        }
        if node >= FIRST_SENDER_NODE {
            return if self.senders.issued(node) && matches!(code, PING | INTERFACE) {
                0
            } else {
                STATUS_CODE
            };
        }
        if node >= FIRST_FACADE_NODE {
            return self
                .facades
                .as_ref()
                .map_or(STATUS_CODE, |f| f.reply_flags(node, code));
        }
        let served = match node {
            documents::PROVIDER_NODE | media::PROVIDER_NODE => Some(provider::known(code)),
            _ if cursor::Cursors::owns(node) => Some(cursor::Cursors::known(code)),
            _ => None,
        };
        if let Some(known) = served {
            return if known { 0 } else { STATUS_CODE };
        }
        if node == PACKAGE_NODE {
            if code == package_installer::GET_PACKAGE_INSTALLER
                && self.start.packages.is_some()
            {
                return 0;
            }
            return self
                .start
                .packages
                .as_ref()
                .map_or(STATUS_CODE, |owner| owner.reply_flags(NODE, code));
        }
        if node == DISPLAY_NODE {
            return self
                .display
                .as_ref()
                .map_or(STATUS_CODE, |display| display.reply_flags(NODE, code));
        }
        if node == SETTINGS_NODE {
            return self
                .start
                .settings
                .as_ref()
                .map_or(STATUS_CODE, |(_, provider)| {
                    provider.reply_flags(NODE, code)
                });
        }
        let known = match node {
            CONNECTION_NODE => false,
            MOUNT_NODE => storage::answers(code),
            STORAGE_STATS_NODE => storage_stats::answers(code),
            USER_NODE => matches!(
                code,
                IS_USER_UNLOCKING_OR_UNLOCKED | IS_USER_UNLOCKED | GET_PROFILE_IDS
            ),
            ACTIVITY_MANAGER_NODE if processes::answers(code) => true,
            ACTIVITY_MANAGER_NODE if neighbors::providers::answers(code) => true,
            ACTIVITY_MANAGER_NODE if services::answers(code) || broadcasts::answers(code) => true,
            ACTIVITY_MANAGER_NODE => matches!(
                code,
                ATTACH_APPLICATION
                    | PUBLISH_CONTENT_PROVIDERS
                    | FINISH_ATTACH_APPLICATION
                    | GET_CONTENT_PROVIDER
                    | CHECK_PERMISSION_FOR_DEVICE
                    | GET_INTENT_SENDER_WITH_FEATURE
                    | CANCEL_INTENT_SENDER
                    | GET_INFO_FOR_INTENT_SENDER
                    | SEND_INTENT_SENDER
                    | pages::ADD_PACKAGE_DEPENDENCY
            ),
            ACTIVITY_TASK_MANAGER_NODE => {
                matches!(
                    code,
                    START_ACTIVITY | GET_ACTIVITY_CLIENT_CONTROLLER | GET_DEVICE_CONFIGURATION_INFO
                )
            }
            CONTROLLER_NODE => matches!(
                code,
                GET_DISPLAY_ID
                    | GET_TASK_FOR_ACTIVITY
                    | MOVE_ACTIVITY_TASK_TO_BACK
                    | ON_BACK_PRESSED
                    | GET_CALLING_ACTIVITY
                    | GET_CALLING_PACKAGE
                    | WILL_ACTIVITY_BE_VISIBLE
                    | FINISH_ACTIVITY
                    | FINISH_ACTIVITY_AFFINITY
                    | SET_REQUESTED_ORIENTATION
                    | GET_REQUESTED_ORIENTATION
                    | SET_TASK_DESCRIPTION
                    | OVERRIDE_PENDING_TRANSITION
                    | ACTIVITY_TOP_RESUMED_STATE_LOST
                    | ACTIVITY_PAUSED
                    | ACTIVITY_IDLE
                    | ACTIVITY_RESUMED
                    | ACTIVITY_STOPPED
                    | ACTIVITY_DESTROYED
                    | REPORT_SIZE_CONFIGURATIONS
            ),
            _ => false,
        };
        if known || matches!(code, PING | INTERFACE) {
            0
        } else {
            STATUS_CODE
        }
    }
}

/// ActivityRecord.computeTaskAffinity runs on the launch copy, leaving the
/// package declaration and the bound application untouched.
fn launch_info(
    manifest: &Manifest,
    app: &ApplicationInfo,
    low_ram: bool,
) -> io::Result<ActivityInfo> {
    let mut info = app_info::launcher_info(manifest, app, low_ram)?;
    scope_affinity(&mut info, app.uid);
    Ok(info)
}

fn scope_affinity(info: &mut ActivityInfo, uid: i32) {
    if let Some(value) = &mut info.task_affinity {
        let uid = uid.to_string();
        if !value.starts_with(&uid) {
            *value = format!("{uid}:{value}");
        }
    }
}

/// First fullscreen launch on the default device. The record identity is
/// session-owned. Only the shell referrer can be disclosed in this profile,
/// after the caller has applied the package visibility check. The authority
/// installs its own Binder nodes when scheduling, never from the caller.
pub(crate) fn initial_launch(
    manifest: &Manifest,
    bind: &BindApplication,
    ident: i32,
    low_ram: bool,
    shell_visible: bool,
    override_config: Configuration,
    window: ActivityWindowInfo,
) -> io::Result<LaunchActivity> {
    if bind.package_name != manifest.package {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let info = launch_info(manifest, &bind.info, low_ram)?;
    Ok(LaunchActivity {
        intent: Intent::launcher(&info)?,
        ident,
        info,
        config: bind.config.clone(),
        override_config,
        device_id: 0,
        referrer: shell_visible.then(|| "com.android.shell".to_owned()),
        proc_state: PROCESS_STATE_CACHED_EMPTY,
        forward: true,
        launched_from_bubble: false,
        window,
        token: Token::Null,
        assist_token: Token::Null,
        activity_client_controller: Token::Null,
        shareable_activity_token: Token::Null,
        task_fragment_token: Token::Null,
        initial_caller_info_access_token: Token::Null,
    })
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::captured_start;
#[cfg(all(test, feature = "keystore"))]
pub(crate) use tests::{captured_drain, captured_settings};
