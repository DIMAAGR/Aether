//! An initial, finishing handoff or a private, same-process visit
//! with a bounded stack of stopped callers. No Activity token is recycled.

use crate::core::constants::android::activity::{CLEAR_TOP, SINGLE_TOP};

use super::accounts::choice::{Hears, is_screen};
use super::grants::{NAMES, REQUEST_PERMISSIONS};
use super::*;
use crate::android::{
    activity::transaction::ActivityResult,
    binder::{bundle::PrivateExtras, kept::Kept},
    package::{app_info::FLAG_NO_HISTORY, authority::Wanted},
};

mod finish;
mod request;
mod task;
mod transfer;
#[cfg(test)]
use request::elsewhere;

pub(super) const NEXT: u64 = STORAGE_STATS_NODE + 1;
const REQUEST_FINISH: &str = "android.app.IRequestFinishCallback";
/// `Activity.REQUEST_PERMISSIONS_WHO_PREFIX`.
const PERMISSION_DEVICE: &str = "android.content.pm.extra.REQUEST_PERMISSIONS_DEVICE_ID";
const PERMISSIONS_WHO: &str = "@android:requestPermissions:";

#[derive(PartialEq)]
pub(super) enum Visit {
    Drawing,
    Stopping,
    Stopped,
    /// Pausing to finish, with what the caller that asked for it receives.
    Returning(Option<ActivityResult>),
}

#[derive(Default)]
pub(super) enum Handoff {
    #[default]
    Initial,
    Requested {
        launch: Box<LaunchActivity>,
        finishing: bool,
        request: Option<i32>,
    },
    /// The first Activity opened another one without finishing. It is
    /// paused and the next one enters once its first frame is on screen.
    Covering {
        launch: Box<LaunchActivity>,
        request: Option<i32>,
        attempts: u8,
    },
    AwaitingResume,
    Retiring,
    /// The only live Activity, under a token other than the first one.
    Complete(u64),
    Pushing {
        parent: u64,
        child: u64,
        launch: Box<LaunchActivity>,
        request: Option<i32>,
    },
    Visiting {
        parent: u64,
        child: u64,
        launch: Box<LaunchActivity>,
        phase: Visit,
        /// The code of `startActivityForResult`, never negative.
        request: Option<i32>,
    },
    Restoring {
        parent: u64,
        child: u64,
        retiring: bool,
    },
}

/// A stopped caller below the current visit: its token, its launch and the
/// request the visit above it answers.
pub(super) type Ancestor = (u64, Box<LaunchActivity>, Option<i32>);

/// What the app asked for while the task was changing Activity. r1 accepts
/// it at any time. Here it waits, in order, for the top one to draw.
pub(super) enum Deferred {
    Start(Box<LaunchActivity>, Option<i32>),
    Finish(u64, i32, Option<Box<Intent>>),
}

/// The part of the task that does not depend on the current transition.
#[derive(Default)]
pub(super) struct Task {
    /// What live Activities asked for with `setRequestedOrientation`.
    orientations: Vec<(u64, i32)>,
    pub(super) deferred: std::collections::VecDeque<Deferred>,
    /// Covered callers that finished. They go once the top one covers them.
    pub(super) finishing: Vec<u64>,
    /// Destroy was scheduled and the app has not confirmed it.
    retired: Vec<u64>,
    /// Results that arrived for a covered caller, by its token.
    pub(super) results: Vec<(u64, ActivityResult)>,
    /// The same for `onNewIntent`.
    intents: Vec<(u64, Box<Intent>)>,
    /// `Task.realActivity` and the Intent that opened the task. They outlive
    /// the first Activity.
    root: Option<(String, Intent)>,
    /// The last Activity finished by itself.
    leaving: Leaving,
    /// The window could not change yet: how many times it was asked. The
    /// compositor reports when the paused Activity settles on screen.
    waiting: u8,
    /// The host closed the window in the middle of a transition.
    pub(super) close: bool,
    /// The covered Activity that stays on screen under a see-through one. r1
    /// only pauses it, so it keeps its window and resumes without starting.
    pub(super) awake: Option<u64>,
    /// It stops after all, because an opaque one covers both.
    stopping: Option<u64>,
}

#[derive(Default, PartialEq)]
enum Leaving {
    #[default]
    No,
    Pausing,
    /// Paused, until the host window closes.
    Closing,
}

/// What `ActivityStarter` does with a launch in the one task.
#[derive(Debug, PartialEq)]
enum Reuse {
    /// Another instance on top.
    New,
    /// The task is already in front with what was asked.
    Front,
    /// `onNewIntent` to this one, after every one above it finishes.
    Deliver(u64),
    /// A new instance, after this one and every one above it finish.
    Replace(u64),
}

/// Without `NEW_TASK` r1 ignores it.
use crate::core::constants::android::activity::CLEAR_TASK;
/// There is no list of recent tasks.
use crate::core::constants::android::activity::EXCLUDE_FROM_RECENTS;
use crate::core::constants::android::activity::NEW_DOCUMENT;
pub(super) use crate::core::constants::android::activity::NEW_TASK;
use crate::core::constants::android::activity::NO_ANIMATION;
/// Started by the app on its own: the paused Activity gets no
/// `onUserLeaveHint`.
use crate::core::constants::android::activity::NO_USER_ACTION;
use crate::core::constants::android::activity::REORDER_TO_FRONT;
/// The launcher adds it, so an app that starts its own intent again passes it
/// on. It only rearranges an older task.
use crate::core::constants::android::activity::RESET_TASK_IF_NEEDED;
const START_DELIVERED_TO_TOP: i32 = 3;

impl Handoff {
    pub(super) fn name(&self) -> &'static str {
        match self {
            Self::Initial => "initial",
            Self::Requested { .. } => "requested",
            Self::Covering { .. } => "covering",
            Self::AwaitingResume => "awaiting resume",
            Self::Retiring => "retiring",
            Self::Complete(_) => "complete",
            Self::Pushing { .. } => "pushing",
            Self::Visiting { .. } => "visiting",
            Self::Restoring { .. } => "restoring",
        }
    }

    pub(super) fn node(&self) -> u64 {
        match self {
            Self::Initial | Self::Requested { .. } | Self::Covering { .. } => ACTIVITY_TOKEN,
            Self::Pushing { parent, .. } | Self::Restoring { parent, .. } => *parent,
            Self::Visiting { child, .. } => *child,
            Self::Complete(token) => *token,
            Self::AwaitingResume | Self::Retiring => NEXT,
        }
    }
}

fn root(parent: u64) -> Handoff {
    if parent == ACTIVITY_TOKEN {
        Handoff::Initial
    } else {
        Handoff::Complete(parent)
    }
}

/// `ActivityRecord.mActivityComponent`: an alias stands for its target.
fn class(launch: &LaunchActivity) -> Option<&str> {
    let alias = launch.info.component.item.name.as_deref();
    launch.info.target_activity.as_deref().or(alias)
}

#[track_caller]
pub(super) fn denied() -> Refusal {
    // Many rules answer the app the same. Only the log tells them apart.
    let rule = std::panic::Location::caller().line();
    eprintln!("activity-authority: handoff refused by the rule in line {rule}");
    Refusal::Exception(EX_SECURITY, "invalid Activity handoff".into())
}

enum Destination {
    /// Nothing in the session answers it: the `ActivityManager` start code.
    Unresolved(i32),
    /// The Mac answers instead of another application.
    Host(crate::android::intent::HostRequest, Option<i32>),
    /// Staged APK handoff to Aether Installer after `REQUEST_INSTALL_PACKAGES` consent.
    InstallApk(String, Option<i32>),
    /// The question of an install session, by its number.
    Confirm(i32, Option<i32>),
    Private(Box<LaunchActivity>, Option<i32>),
    /// An Activity of another installed app.
    Neighbor(Box<Intent>, Option<i32>),
    Web(String),
    Languages,
    /// The page of this app in Aether Settings.
    Settings(Option<i32>, Option<&'static str>),
    /// The screen where the user allows a token, by the number of the request.
    /// The flag says that it opens in a task of its own.
    Consent(u64, Option<i32>, bool),
    /// The screen where the user chooses an account.
    Accounts(Box<Intent>, Option<i32>),
    /// `Activity.requestPermissions`: the request code, `resultWho` and the
    /// permission names.
    Permissions(i32, String, Vec<String>),
}

pub(super) const START_INTENT_NOT_RESOLVED: i32 = -91;
pub(super) const START_CLASS_NOT_FOUND: i32 = -92;
pub(super) const START_ABORTED: i32 = 102;

impl<A: App> ActivityAuthority<'_, A> {
    // Resolve the private component against the live caller. No lifecycle
    // or window state changes until the transition itself is admitted.
    #[cfg(test)]
    pub(super) fn private_launch(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<Box<LaunchActivity>, Refusal> {
        self.private_start(call, request).map(|(launch, _)| launch)
    }

    #[cfg(test)]
    pub(super) fn private_start(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(Box<LaunchActivity>, Option<i32>), Refusal> {
        match self.destination(call, request)? {
            Destination::Private(launch, wanted) => Ok((launch, wanted)),
            _ => Err(denied()),
        }
    }
}

#[test]
fn a_start_may_bring_options_that_stay_on_this_display() {
    // One entry: its key, VAL_INTEGER and the display.
    let read = |display: i32| {
        let mut map = Writer::default();
        map.i32(1).string("android.activity.launchDisplayId");
        map.i32(1).i32(display);
        let mut parcel = Writer::default();
        parcel.i32(map.bytes.len() as i32).i32(0x4c44_4e42);
        parcel.bytes.extend_from_slice(&map.bytes);
        elsewhere(&mut Reader::new(&parcel.bytes)).is_ok()
    };
    assert!(read(-1) && read(0));
    assert!(!read(2));
}
