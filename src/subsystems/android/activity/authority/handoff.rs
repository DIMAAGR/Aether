//! An initial, finishing handoff or a private, same-process visit
//! with a bounded stack of stopped callers. No Activity token is recycled.
use super::accounts::choice::{Hears, is_screen};
use super::grants::{NAMES, REQUEST_PERMISSIONS};
use super::*;
use crate::android::{
    activity::transaction::ActivityResult,
    binder::{bundle::PrivateExtras, kept::Kept},
    package::{app_info::FLAG_NO_HISTORY, authority::Wanted},
};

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

pub(super) const NEW_TASK: i32 = 0x1000_0000;
const NEW_DOCUMENT: i32 = 0x0008_0000;
const SINGLE_TOP: i32 = 0x2000_0000;
const CLEAR_TOP: i32 = 0x0400_0000;
const NO_ANIMATION: i32 = 0x0001_0000;
/// The launcher adds it, so an app that starts its own intent again passes it
/// on. It only rearranges an older task.
const RESET_TASK_IF_NEEDED: i32 = 0x0020_0000;
/// Without `NEW_TASK` r1 ignores it.
const CLEAR_TASK: i32 = 0x8000;
/// There is no list of recent tasks.
const EXCLUDE_FROM_RECENTS: i32 = 0x0080_0000;
const REORDER_TO_FRONT: i32 = 0x0002_0000;
/// Started by the app on its own: the paused Activity gets no
/// `onUserLeaveHint`.
const NO_USER_ACTION: i32 = 0x0004_0000;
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

/// Refuse the options of a start that ask for another display.
fn elsewhere(request: &mut Reader<'_>) -> Result<(), Refusal> {
    use crate::android::binder::bundle::Extra;
    const DISPLAY: &str = "android.activity.launchDisplayId";
    let options = PrivateExtras::read(request).map_err(malformed)?;
    let entries = options
        .as_ref()
        .map_or(Ok(Vec::new()), PrivateExtras::entries);
    match entries {
        Ok(entries) => {
            let named = |(key, value): &(String, Extra<'_>)| {
                key == DISPLAY && !matches!(value, Extra::Integer(-1 | 0))
            };
            if entries.iter().any(named) {
                return Err(unanswered("an Activity on another display"));
            }
        }
        // A value of another type is about an animation or a window.
        Err(error) if error.kind() == io::ErrorKind::Unsupported => {}
        Err(error) => return Err(malformed(error)),
    }
    Ok(())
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
    pub(super) fn start_activity(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<i32, Refusal> {
        if !self.session_client(call)
            || !FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(denied());
        }
        if self.closing() || self.task.leaving == Leaving::Closing {
            // The app may still resume once more while the session ends.
            return Ok(START_ABORTED);
        }
        if !matches!(self.state, State::Resumed | State::Pausing) {
            return Err(out_of_order(self.state));
        }
        let destination = match self.destination(call, request)? {
            Destination::Private(mut launch, wanted) if launch.intent.extras.is_some() => {
                self.keep_extras(&mut launch.intent)?;
                Destination::Private(launch, wanted)
            }
            other => other,
        };
        let (launch, wanted) = match destination {
            Destination::Permissions(code, who, names) => {
                return self.request_permissions(code, who, names);
            }
            Destination::Accounts(intent, wanted) => {
                let tasked = intent.flags & NEW_TASK != 0;
                if let (true, Some(request)) = (tasked, wanted) {
                    self.deliver(self.token(), request, 0, None)?;
                }
                let choices = (self.account_choices(&intent))
                    .map_err(|error| unanswered(format!("accounts to choose: {error}")))?;
                let hears = Hears::Activity(wanted.filter(|_| !tasked));
                self.request_choice(choices, hears);
                return Ok(0);
            }
            Destination::Consent(id, wanted, tasked) => {
                if let (true, Some(request)) = (tasked, wanted) {
                    // The caller hears of a cancelled result, and no other.
                    self.deliver(self.token(), request, 0, None)?;
                }
                return self.request_consent(id, wanted.filter(|_| !tasked));
            }
            Destination::Settings(wanted, reason) => {
                let token = self.token();
                let shown = (self.start.actions.as_mut()).map(|actions| {
                    actions.open_settings_for(&self.start.bind.package_name, reason)
                });
                return Ok(match shown {
                    Some(Ok(true)) => {
                        self.away = Some((token, wanted));
                        0
                    }
                    Some(Ok(false)) => START_ABORTED,
                    _ => START_INTENT_NOT_RESOLVED,
                });
            }
            Destination::Confirm(id, wanted) => return self.confirm_install(id, wanted),
            Destination::Unresolved(code) => {
                eprintln!("activity-authority: no Activity for the intent, start={code}");
                return Ok(code);
            }
            Destination::Private(launch, Some(request)) if launch.intent.flags & NEW_TASK != 0 => {
                // `ActivityStarter.sendNewTaskResultRequestIfNeeded`: the
                // caller hears of a cancelled result, and no other comes.
                self.deliver(self.token(), request, 0, None)?;
                (launch, None)
            }
            Destination::Private(launch, wanted) => (launch, wanted),
            Destination::Neighbor(intent, wanted) => return self.open_other(*intent, wanted),
            Destination::Host(asked, wanted) => return self.ask_host(asked, wanted),
            Destination::InstallApk(uri, wanted) => {
                return match self.start.permissions.install_packages(self.start.uid) {
                    None => {
                        eprintln!(
                            "activity-authority: install apk refused (REQUEST_INSTALL_PACKAGES not declared)"
                        );
                        Ok(START_INTENT_NOT_RESOLVED)
                    }
                    Some(_) if self.install_packages_allowed() => {
                        let token = self.token();
                        Ok(match self.install_apk(&uri) {
                            Ok(0) => {
                                if let Some(request) = wanted {
                                    self.deliver(token, request, 0, None)?;
                                }
                                0
                            }
                            Ok(code) => code,
                            Err(error) => {
                                eprintln!("activity-authority: install apk failed: {error}");
                                START_INTENT_NOT_RESOLVED
                            }
                        })
                    }
                    Some(_) => {
                        eprintln!(
                            "activity-authority: install apk awaiting unknown-sources consent"
                        );
                        let token = self.token();
                        let shown = (self.start.actions.as_mut()).map(|actions| {
                            actions.open_settings_for(
                                &self.start.bind.package_name,
                                Some("install_packages"),
                            )
                        });
                        Ok(match shown {
                            Some(Ok(true)) => {
                                self.away = Some((token, wanted));
                                0
                            }
                            Some(Ok(false)) => START_ABORTED,
                            _ => START_INTENT_NOT_RESOLVED,
                        })
                    }
                };
            }
            Destination::Languages => {
                let (Some(languages), Some(actions)) =
                    (&self.start.languages, &mut self.start.actions)
                else {
                    return Ok(START_INTENT_NOT_RESOLVED);
                };
                if self.picker.is_some() {
                    return Ok(START_ABORTED);
                }
                let tags = (languages.choices)().map_err(malformed)?;
                if tags.is_empty() {
                    return Ok(START_INTENT_NOT_RESOLVED);
                }
                let selected = tags
                    .iter()
                    .position(|tag| Some(tag) == languages.selected.as_ref())
                    .map_or(0, |i| i + 1);
                return Ok(match actions.choose_language(selected, &tags) {
                    Ok(true) => {
                        self.picker = Some((self.token(), tags));
                        0
                    }
                    Ok(false) => START_ABORTED,
                    Err(_) => START_INTENT_NOT_RESOLVED,
                });
            }
            Destination::Web(url) => {
                let Some(actions) = &mut self.start.actions else {
                    return Ok(START_INTENT_NOT_RESOLVED);
                };
                // No pause, push, or token allocation for a host handoff.
                return Ok(match actions.open_web(&url) {
                    Ok(true) => 0,
                    Ok(false) => START_ABORTED,
                    Err(_) => START_INTENT_NOT_RESOLVED,
                });
            }
        };
        self.open(launch, wanted)
    }

    /// Place an admitted launch in the task, now or when it settles.
    pub(super) fn open(
        &mut self,
        launch: Box<LaunchActivity>,
        wanted: Option<i32>,
    ) -> Result<i32, Refusal> {
        let ready = self.state == State::Resumed && self.task.deferred.is_empty();
        let reuse = if ready {
            self.reuse(&launch)?
        } else {
            Reuse::New
        };
        // Neither of these moves a window, so none has to be drawn.
        match reuse {
            Reuse::Front => return Ok(START_DELIVERED_TO_TOP),
            Reuse::Deliver(token) if token == self.handoff.node() => {
                return self.deliver_to_top(launch, wanted);
            }
            _ => {}
        }
        let first = !self.window_drawn && matches!(self.handoff, Handoff::Initial);
        if ready && first {
            self.pause_for(false, launch.intent.flags & NO_USER_ACTION == 0)?;
            self.handoff = Handoff::Requested {
                launch,
                finishing: matches!(reuse, Reuse::Replace(_)),
                request: wanted,
            };
            return Ok(0);
        }
        if self.start.packages.is_none() {
            return Err(unanswered("no private Activity catalog"));
        }
        const MAX_DEFERRED: usize = 8;
        if self.task.deferred.len() == MAX_DEFERRED {
            return Ok(START_ABORTED);
        }
        if self.settled() && self.task.deferred.is_empty() {
            return self.visit_resolved(launch, wanted, reuse);
        }
        (self.task.deferred).push_back(Deferred::Start(launch, wanted));
        Ok(0)
    }

    /// The live Activities of the task, top first, without the ones that
    /// already asked to finish.
    fn live(&self) -> impl Iterator<Item = (u64, &LaunchActivity)> {
        let top = (!self.top_leaves()).then_some((self.handoff.node(), &self.start.launch));
        let below = match &self.handoff {
            Handoff::Visiting { parent, launch, .. } => Some((*parent, &**launch)),
            _ => None,
        };
        let ancestors = self.ancestors.iter().rev();
        let covered = (below.into_iter()).chain(ancestors.map(|(t, launch, _)| (*t, &**launch)));
        top.into_iter()
            .chain(covered.filter(|(token, _)| !self.task.finishing.contains(token)))
    }

    /// `ActivityStarter.recycleTask` and `deliverToCurrentTopIfNeeded`.
    fn reuse(&self, launch: &LaunchActivity) -> Result<Reuse, Refusal> {
        let intent = &launch.intent;
        let has = |flag: i32| intent.flags & flag != 0;
        let wanted = class(launch);
        let mode = launch.info.launch_mode;
        let mut live = self.live().peekable();
        if live.peek().is_none() {
            return Ok(Reuse::New);
        }
        if has(NEW_TASK) && has(CLEAR_TASK) {
            let (lowest, _) = live.last().expect("nonempty task");
            return Ok(Reuse::Replace(lowest));
        }
        let found = live.enumerate().find(|(_, (_, live))| class(live) == wanted);
        let found = found.map(|(depth, (token, _))| (depth == 0, token));
        // ActivityStarter.isDocumentLaunchesIntoExisting: this task is the one
        // of the document. Task.performClearTop then keeps its Activity.
        let document = has(NEW_DOCUMENT) && has(NEW_TASK);
        if has(CLEAR_TOP) || document || matches!(mode, 2 | 3) {
            return Ok(match found {
                Some((_, token)) if mode == 0 && !document && !has(SINGLE_TOP) => {
                    Reuse::Replace(token)
                }
                Some((_, token)) => Reuse::Deliver(token),
                None => Reuse::New,
            });
        }
        if let (true, Some((top, token))) = (has(REORDER_TO_FRONT), found) {
            return if top {
                Ok(Reuse::Deliver(token))
            } else {
                Err(unanswered("an Activity moved to the front of the task"))
            };
        }
        if let Some((true, token)) = found
            && (has(SINGLE_TOP) || mode == 1)
        {
            return Ok(Reuse::Deliver(token));
        }
        // Task.isSameIntentFilter, with the component that opened the task.
        let same = has(NEW_TASK)
            && (self.task.root.as_ref()).is_some_and(|(root, first)| {
                Some(root.as_str()) == wanted
                    && first.action == intent.action
                    && first.categories.len() == intent.categories.len()
                    && (first.categories.iter()).all(|name| intent.categories.contains(name))
                    && first.uri == intent.uri
                    && first.mime_type == intent.mime_type
                    && first.identifier == intent.identifier
            });
        Ok(if same { Reuse::Front } else { Reuse::New })
    }

    /// The Intent that opens the task, for `reuse`.
    pub(super) fn opened(&mut self) {
        let launch = &self.start.launch;
        let alone = !matches!(self.handoff, Handoff::Visiting { .. });
        let clears = launch.intent.flags & (NEW_TASK | CLEAR_TASK) == NEW_TASK | CLEAR_TASK;
        if (alone && self.task.root.is_none()) || clears {
            let class = class(launch).unwrap_or_default().to_owned();
            // Only the task filter survives the opening Activity. Its extras
            // may own Binder references and are never part of the comparison.
            let first = &launch.intent;
            let intent = Intent {
                action: first.action.clone(),
                categories: first.categories.clone(),
                uri: first.uri.clone(),
                mime_type: first.mime_type.clone(),
                identifier: first.identifier.clone(),
                ..Default::default()
            };
            self.task.root = Some((class, intent));
        }
    }

    fn deliver_to_top(
        &mut self,
        launch: Box<LaunchActivity>,
        request: Option<i32>,
    ) -> Result<i32, Refusal> {
        let token = self.token();
        if let Some(request) = request {
            self.deliver(token, request, 0, None)?;
        }
        self.schedule(&[Item::NewIntent {
            token,
            intent: Box::new(launch.intent),
            referrer: launch.referrer,
        }])?;
        Ok(START_DELIVERED_TO_TOP)
    }

    /// Finish every one above `target`, which gets the Intent and resumes.
    fn deliver_below(&mut self, target: u64, intent: Intent) -> Result<i32, Refusal> {
        self.task.intents.push((target, Box::new(intent)));
        let above: Vec<u64> = (self.live().map(|(token, _)| token))
            .take_while(|token| *token != target)
            .filter(|token| *token != self.handoff.node())
            .collect();
        for token in above {
            self.finish_covered(token, 0, None);
        }
        self.sweep();
        if let Handoff::Visiting { phase, request, .. } = &mut self.handoff {
            *phase = Visit::Returning(request.map(|request| ActivityResult {
                who: None,
                request,
                code: 0,
                data: None,
            }));
            self.pause(true)?;
        }
        Ok(START_DELIVERED_TO_TOP)
    }

    /// The top Activity is on screen, or leaves without ever being, and every
    /// one below it has stopped.
    fn settled(&self) -> bool {
        self.state == State::Resumed
            && (self.window_drawn || self.top_leaves())
            && matches!(
                self.handoff,
                Handoff::Initial
                    | Handoff::Complete(_)
                    | Handoff::Visiting {
                        phase: Visit::Stopped,
                        ..
                    }
            )
    }

    pub(super) fn takes_another(&self) -> bool {
        self.settled() && self.task.deferred.is_empty() && !self.closing()
    }

    /// The Activity that the one on top pauses for.
    pub(super) fn arriving(&self) -> Option<u64> {
        match self.handoff {
            Handoff::Pushing { child, .. } => Some(child),
            _ => None,
        }
    }

    /// What another app asked to open in this one.
    pub(super) fn own_screen_launch(&self, intent: Intent) -> Result<Box<LaunchActivity>, Refusal> {
        match self.own_destination(intent, None, self.start.uid)? {
            Destination::Private(launch, _) => Ok(launch),
            _ => Err(denied()),
        }
    }

    /// One that finishes in `onCreate` never adds a window, so there is no
    /// first frame to wait for. The one below was hidden when this one opened:
    /// it stops before it can come back.
    fn leave_undrawn(&mut self) -> Result<(), Refusal> {
        if self.state == State::Resumed && !self.window_drawn && self.top_leaves() {
            self.stop_covered()?;
            self.settle();
        }
        Ok(())
    }

    /// Pause the top Activity so that another one covers it.
    pub(super) fn visit(&mut self, launch: Box<LaunchActivity>, request: Option<i32>) -> Result<i32, Refusal> {
        let reuse = self.reuse(&launch)?;
        self.visit_resolved(launch, request, reuse)
    }

    // Only an immediate open can reuse its decision. A queued visit resolves
    // against the stack it actually encounters when the task settles.
    fn visit_resolved(
        &mut self,
        launch: Box<LaunchActivity>,
        request: Option<i32>,
        reuse: Reuse,
    ) -> Result<i32, Refusal> {
        let replaced: Vec<u64> = match reuse {
            Reuse::Front => return Ok(START_DELIVERED_TO_TOP),
            Reuse::Deliver(token) if token == self.handoff.node() => {
                return self.deliver_to_top(launch, request);
            }
            Reuse::Deliver(token) => return self.deliver_below(token, launch.intent),
            Reuse::New => Vec::new(),
            Reuse::Replace(last) => {
                let mut tokens = Vec::new();
                for (token, _) in self.live() {
                    tokens.push(token);
                    if token == last {
                        break;
                    }
                }
                tokens
            }
        };
        // Each ancestor retains a base window, as do the current
        // Activity and its immediate parent. Never pause past the budget.
        if matches!(self.handoff, Handoff::Visiting { .. })
            && self.ancestors.len() + 2 >= crate::android::display::MAX_WINDOWS
        {
            return Ok(START_ABORTED);
        }
        self.free_token()?;
        self.pause_for(false, launch.intent.flags & NO_USER_ACTION == 0)?;
        // r1 finishes a noHistory Activity once another one covers it.
        let vanishes = self.leaves_no_history();
        self.push_above(launch, request)?;
        if vanishes {
            self.finish_covered(self.handoff.node(), 0, None);
        }
        for token in replaced {
            self.finish_covered(token, 0, None);
        }
        Ok(0)
    }

    fn push_above(
        &mut self,
        launch: Box<LaunchActivity>,
        request: Option<i32>,
    ) -> Result<(), Refusal> {
        let parent = self.handoff.node();
        let child = self.free_token()?;
        if let Handoff::Visiting {
            parent,
            launch,
            request,
            ..
        } = std::mem::take(&mut self.handoff)
        {
            self.ancestors.push((parent, launch, request));
        }
        self.next_token += 4;
        self.handoff = Handoff::Pushing {
            parent,
            child,
            launch,
            request,
        };
        Ok(())
    }

    /// Apply what waited for the transition to end.
    pub(super) fn settle(&mut self) {
        self.close_if_asked();
        self.sweep();
        while self.settled()
            && let Some(next) = self.task.deferred.pop_front()
        {
            #[cfg(feature = "counter-audit")]
            eprintln!("activity-authority: applying a deferred request");
            let applied = match next {
                Deferred::Start(launch, request) => self.visit(launch, request).map(drop),
                Deferred::Finish(token, code, data) => self.finish_token(token, code, data),
            };
            if let Err(Refusal::Exception(_, reason)) = applied {
                eprintln!("activity-authority: deferred request refused: {reason}");
            }
        }
    }

    /// On top or below it, and not on its way out.
    pub(super) fn lives(&self, token: Token) -> bool {
        matches!(token, Token::Node(node) if node == self.handoff.node() || self.covered(node))
    }

    /// Whether this session gave `token` to an Activity, live or gone.
    fn issued(&self, token: u64) -> bool {
        let alone = matches!(self.handoff, Handoff::Initial | Handoff::Requested { .. });
        token == ACTIVITY_TOKEN
            || (!alone || token != NEXT)
                && ((NEXT..self.next_token).contains(&token) && (token - NEXT) % 4 == 0)
    }

    /// Whether this Activity already asked to finish.
    fn leaves(&self, token: u64) -> bool {
        let asked = |item: &Deferred| matches!(item, Deferred::Finish(t, ..) if *t == token);
        (token == self.handoff.node() && self.top_leaves())
            || self.task.finishing.contains(&token)
            || self.task.deferred.iter().any(asked)
    }

    /// Whether `token` is a live Activity under the top one.
    pub(super) fn covered(&self, token: u64) -> bool {
        matches!(self.handoff, Handoff::Visiting { parent, .. } if parent == token)
            || self.ancestors.iter().any(|(live, ..)| *live == token)
    }

    /// `ActivityRecord.finishIfPossible` for one that is not on top. Its
    /// result goes to whoever opened it, which receives it when it resumes.
    fn finish_covered(&mut self, token: u64, code: i32, data: Option<Box<Intent>>) {
        if self.task.finishing.contains(&token) {
            return;
        }
        self.task.finishing.push(token);
        let at = (self.ancestors.iter())
            .position(|(live, ..)| *live == token)
            .unwrap_or(self.ancestors.len());
        if let Some((caller, _, request)) = at.checked_sub(1).map(|i| &mut self.ancestors[i])
            && let Some(request) = request.take()
        {
            let result = ActivityResult {
                who: None,
                request,
                code,
                data,
            };
            self.task.results.push((*caller, result));
        }
    }

    /// Destroy the covered callers that finished.
    fn sweep(&mut self) {
        while matches!(
            self.handoff,
            Handoff::Visiting {
                phase: Visit::Stopped,
                ..
            }
        ) && let Some(at) = (self.task.finishing.iter())
            // The window of the one on top stands on the window of this one.
            .rposition(|token| Some(*token) != self.task.awake)
        {
            let token = self.task.finishing.remove(at);
            if let Handoff::Visiting { parent, child, .. } = self.handoff
                && parent == token
            {
                self.restore_caller(child);
            } else if let Some(at) = self.ancestors.iter().position(|(live, ..)| *live == token) {
                self.ancestors.remove(at);
            } else {
                continue;
            }
            self.task.retired.push(token);
            let token = Token::Node(token);
            if (self.schedule(&[Item::Destroy {
                token,
                finished: true,
            }]))
            .is_err()
            {
                return;
            }
        }
    }

    /// The host asked the session to end and the last Activity is leaving.
    pub(super) fn closing(&self) -> bool {
        self.state != State::Resumed
            && (self.drain.as_ref()).is_some_and(|drain| drain.deadline.is_some())
    }

    /// The last Activity finished, and its window closes.
    pub(super) fn window_leaves(&self) -> bool {
        matches!(self.task.leaving, Leaving::Closing)
            || self.window_drawn && matches!(self.state, State::Destroying | State::Destroyed)
    }

    fn leaves_no_history(&self) -> bool {
        self.start.launch.info.flags & FLAG_NO_HISTORY != 0
    }

    fn free_token(&self) -> Result<u64, Refusal> {
        if self.next_token > cursor::FIRST_OPEN_NODE - 2 {
            return Err(unanswered("Activity tokens exhausted"));
        }
        Ok(self.next_token)
    }

    /// The top Activity asked to finish.
    fn top_leaves(&self) -> bool {
        let top = self.handoff.node();
        let asked = |item: &Deferred| matches!(item, Deferred::Finish(t, ..) if *t == top);
        self.task.leaving != Leaving::No
            || self.task.deferred.iter().any(asked)
            || matches!(
                self.handoff,
                Handoff::Visiting {
                    phase: Visit::Returning(_),
                    ..
                } | Handoff::Requested {
                    finishing: true,
                    ..
                }
            )
    }

    fn launch_caller(&self, request: &mut Reader<'_>) -> Result<u64, Refusal> {
        let caller = request.position();
        let bind = &self.start.bind;
        if Some(request.handle().map_err(malformed)?) != self.thread
            || request.string().map_err(malformed)? != bind.package_name
            || request.nullable_string().map_err(malformed)?.is_some()
            || request.i32().map_err(malformed)? != 1
        {
            return Err(denied());
        }
        Ok(caller)
    }

    /// The Activity a `PendingIntent` names, with no Activity as its caller.
    pub(super) fn open_pending(&mut self, mut intent: Intent) -> Result<i32, Refusal> {
        if self.closing() || self.task.leaving == Leaving::Closing {
            return Ok(START_ABORTED);
        }
        if !matches!(self.state, State::Resumed | State::Pausing) {
            return Err(out_of_order(self.state));
        }
        if let Some(id) = self.confirmation_of(&intent) {
            return self.confirm_install(id, None);
        }
        intent.flags |= NEW_TASK;
        // Whose the Intent is was settled when the sender was created.
        intent.content_user_hint = -2;
        intent.clip = None;
        match self.own_destination(intent, None, self.start.uid)? {
            Destination::Private(launch, _) => self.open(launch, None),
            _ => Err(unanswered("Activity of another app from a PendingIntent")),
        }
    }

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

    /// The only other object of a launch: a live `PendingIntent` of the app,
    /// inside the extra that the chooser reads. The Mac does not name an
    /// Android component, so it is never sent.
    pub(super) fn chooser_sender(&self, call: &Call<'_>, intent: &Intent, object: u64) -> bool {
        let Some((value, offset)) = intent.chosen_callback() else {
            return false;
        };
        let place = usize::try_from(object).ok().and_then(|object| {
            let start = object.checked_sub(offset)?;
            call.parcel.get(start..start.checked_add(value.len())?)
        });
        let mut sender = Reader::with_objects(&value[offset..], &[0]);
        place == Some(&value[..])
            && (sender.nullable_local_binder()).is_ok_and(|node| self.senders.owns(node))
    }

    /// Keep what the extras carry as long as a copy of the Intent is here.
    pub(super) fn keep_extras(&mut self, intent: &mut Intent) -> Result<(), Refusal> {
        (intent.extras.as_mut()).map_or(Ok(()), |extras| self.keep_bundle(extras))
    }

    pub(super) fn keep_bundle(&mut self, extras: &mut PrivateExtras) -> Result<(), Refusal> {
        // The accepted prefix is the rollback log. Repeated handles
        // each own a hold, even when the service has only one watch.
        let held = extras.handles();
        for (i, &handle) in held.iter().enumerate() {
            if let Err(refusal) = self.services.hold(self.app, handle) {
                for &previous in &held[..i] {
                    self.services.release(self.app, previous);
                }
                return Err(refusal);
            }
        }
        let (senders, accounts) = (&self.senders, &self.accounts);
        extras.keep(Kept::new(held, &self.released), |node| {
            senders.owns(Some(node)) || accounts.passes(node)
        });
        Ok(())
    }

    /// Whether these are not all references of the app, its live senders or
    /// null, in the extras. A file is not passed on.
    pub(super) fn strange_extras(&self, intent: &Intent, objects: usize) -> bool {
        let owns = |node| self.senders.owns(Some(node)) || self.accounts.passes(node);
        (intent.extras.as_ref()).map_or(objects != 0, |extras| extras.strange(objects, owns))
    }

    fn destination(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<Destination, Refusal> {
        let mut only_here = false;
        let found = self.find_destination(call, request, &mut only_here)?;
        match found {
            Destination::Private(..)
            | Destination::Neighbor(..)
            | Destination::Consent(..)
            | Destination::Unresolved(_) => Ok(found),
            // The Mac cannot take an object of the app.
            _ if only_here => Err(denied()),
            _ => Ok(found),
        }
    }

    fn find_destination(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        only_here: &mut bool,
    ) -> Result<Destination, Refusal> {
        let caller = self.launch_caller(request)?;
        let bind = &self.start.bind;
        let place = request.position();
        let mut intent = match Intent::read_activity(request) {
            // Fields that only another application could consume.
            Err(error) if error.kind() == io::ErrorKind::Unsupported => {
                return Ok(Destination::Unresolved(START_INTENT_NOT_RESOLVED));
            }
            intent => intent.map_err(malformed)?,
        };
        let end = request.position();
        // An own component receives the data like any other extra.
        let (tag, data) = match intent.uri.take_if(|_| intent.component.is_none()) {
            Some((tag, uri)) => (Some(tag), Some(uri)),
            None => (None, None),
        };
        if data.is_some() && !self.window_drawn {
            // Nobody asked for another application before the first frame.
            return Err(unanswered("external Activity before the first frame"));
        }
        #[cfg(feature = "counter-audit")]
        if data.is_some() {
            eprintln!(
                "activity-authority: VIEW flags={:#x} extended={} type={} id={} package={} component={} categories={} user={} objects={}",
                intent.flags,
                intent.extended_flags,
                intent.mime_type.is_some(),
                intent.identifier.is_some(),
                intent.package.is_some(),
                intent.component.is_some(),
                intent.categories.len(),
                intent.content_user_hint,
                call.objects.len()
            );
        }
        // Intent.resolveTypeIfNeeded: its own type, or what the provider of a
        // content URI answered to the caller.
        let resolved = request.nullable_string().map_err(malformed)?;
        let content = |uri: &String| uri.starts_with("content:");
        let provided = intent.component.is_none()
            && intent.mime_type.is_none()
            && data.as_ref().is_some_and(content);
        if resolved != intent.mime_type && !provided {
            return Err(denied());
        }
        // What the extras carry stays with the Intent. `carried` says whether
        // that is something only an app of this session can take.
        let (inside, outside): (Vec<u64>, Vec<u64>) = (call.objects.iter())
            .partition(|at| (place..end).contains(*at));
        let carried = !inside.is_empty();
        if carried && self.strange_extras(&intent, inside.len()) {
            return Err(denied());
        }
        let result_to = request.position();
        // A service, a receiver or the application itself names no Activity.
        // r1 then opens it in a task, and there is nobody to get a result.
        let named = request.nullable_local_binder().map_err(malformed)?;
        // `ActivityStarter` finds no record for one that is already gone and
        // goes on as if none was named. One that is finishing still counts,
        // but both open in a task (`computeLaunchingTaskFlags`).
        if named.is_some_and(|node| !self.issued(node)) {
            return Err(Refusal::Exception(EX_SECURITY, "unknown activity".into()));
        }
        let source = named.filter(|node| self.lives(Token::Node(*node)));
        if source.is_none_or(|node| self.leaves(node)) {
            intent.flags |= NEW_TASK;
        }
        let who = request.nullable_string().map_err(malformed)?;
        let asks = source.is_some()
            && intent.action.as_deref() == Some(REQUEST_PERMISSIONS)
            && who
                .as_ref()
                .is_some_and(|who| who.starts_with(PERMISSIONS_WHO));
        let chooses =
            matches!(inside[..], [sender] if self.chooser_sender(call, &intent, sender));
        *only_here = carried && !chooses;
        if who.is_some() && !asks {
            return Err(denied());
        }
        let wanted = request.i32().map_err(malformed)?;
        // START_FLAG_ONLY_IF_NEEDED says something only to an Activity that
        // opens itself again.
        let only_if_needed = match request.i32().map_err(malformed)? {
            0 => false,
            1 => true,
            _ => return Err(denied()),
        };
        // profilerInfo.
        if request.i32().map_err(malformed)? != 0 {
            return Err(denied());
        }
        let itself = |class: &str| {
            let top = &self.start.launch;
            only_if_needed && self::class(top) == Some(class)
        };
        if (intent.component.as_ref())
            .is_some_and(|(name, class)| *name == bind.package_name && itself(class))
        {
            return Err(unanswered("start only if needed of the same Activity"));
        }
        // ActivityOptions say how to show the start and where. The only place
        // is the display of the session, and the change is at once.
        let options = request.position();
        match request.i32().map_err(malformed)? {
            0 => {}
            1 => elsewhere(request)?,
            _ => return Err(denied()),
        }
        // A transition between the two screens brings who hears about it. The
        // change here is at once, so r1's own time limit ends what waits.
        let options = options..request.position();
        finish(request)?;
        let around = outside.into_iter().filter(|at| !options.contains(at));
        if !around.eq([caller].into_iter().chain(named.map(|_| result_to))) {
            return Err(denied());
        }
        let wanted = (wanted >= 0 && source.is_some()).then_some(wanted);
        if let (true, Some(who)) = (asks, who) {
            // PackageManager.buildRequestPermissionsIntent. The package is null
            // without a PermissionController in the session.
            return match wanted {
                Some(code) if data.is_none() && intent.component.is_none() && intent.flags == 0 => {
                    let names = (intent.extras.as_ref())
                        .ok_or_else(denied)?
                        .strings(NAMES, (PERMISSION_DEVICE, 0))
                        .map_err(malformed)?;
                    Ok(Destination::Permissions(code, who, names))
                }
                _ => Err(denied()),
            };
        }
        if intent.component.is_none()
            && intent.asks_own_settings(data.as_deref(), &bind.package_name)
        {
            let reason = match intent.action.as_deref() {
                Some(
                    "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION"
                    | "android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION",
                ) => Some("all_files"),
                Some("android.settings.MANAGE_UNKNOWN_APP_SOURCES") => Some("install_packages"),
                Some("android.settings.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS") => {
                    Some("battery_optimization")
                }
                _ => None,
            };
            eprintln!(
                "activity-authority: settings handoff action={:?}",
                intent.action
            );
            return Ok(Destination::Settings(wanted, reason));
        }
        if let (None, Some(id)) = (&data, self.confirmation_of(&intent)) {
            return Ok(Destination::Confirm(id, wanted));
        }
        if intent.component.is_none()
            && intent.package.is_none()
            && data.as_ref().is_some_and(content)
        {
            intent.uri = tag.zip(data.clone());
            if let Some(uri) = intent.install_apk_uri(resolved.as_deref()) {
                return Ok(Destination::InstallApk(uri.to_owned(), wanted));
            }
        }
        if let Some(class) = self.matching_activity(&intent, resolved.as_deref(), data.as_deref()) {
            if itself(&class) {
                return Err(unanswered("start only if needed of the same Activity"));
            }
            // `ActivityTaskSupervisor.resolveActivity` names what it found.
            intent.component = Some((bind.package_name.clone(), class));
            intent.uri = tag.zip(data);
            return self.own_destination(intent, wanted, call.uid);
        }
        if data.as_ref().is_some_and(content) {
            intent.uri = tag.zip(data);
            intent.mime_type = resolved;
            return Ok(match intent.host_request() {
                Some(asked) => Destination::Host(asked, wanted),
                None => Destination::Unresolved(START_INTENT_NOT_RESOLVED),
            });
        }
        if let Some(url) = data {
            if wanted.is_some() {
                return Ok(Destination::Unresolved(START_INTENT_NOT_RESOLVED));
            }
            // FLAG_ACTIVITY_NEW_TASK is valid on an external VIEW. It
            // never changes the hosted task or grants access to URI data.
            intent.flags &= !NEW_TASK;
            if intent
                == (Intent {
                    action: Some("android.settings.APP_LOCALE_SETTINGS".into()),
                    content_user_hint: -2,
                    ..Default::default()
                })
            {
                return if url.strip_prefix("package:") == Some(bind.package_name.as_str()) {
                    Ok(Destination::Languages)
                } else {
                    Err(denied())
                };
            }
            if intent
                != (Intent {
                    action: Some("android.intent.action.VIEW".into()),
                    content_user_hint: -2,
                    ..Default::default()
                })
            {
                return Ok(Destination::Unresolved(START_INTENT_NOT_RESOLVED));
            }
            return Ok(Destination::Web(url));
        }
        if let Some(asked) = intent.host_request() {
            return Ok(Destination::Host(asked, wanted));
        }
        if is_screen(&intent) {
            return Ok(Destination::Accounts(Box::new(intent), wanted));
        }
        if let Some(id) = self.accounts.consent_of(&intent) {
            let tasked = intent.flags & NEW_TASK != 0;
            return Ok(Destination::Consent(id, wanted, tasked));
        }
        if intent.clip.is_some() {
            // Relaying it would drop content without telling the app.
            return Ok(Destination::Unresolved(START_INTENT_NOT_RESOLVED));
        }
        self.own_destination(intent, wanted, call.uid)
    }

    /// The only Activity of this app that takes an implicit `intent`, when no
    /// program of the Mac would be asked first.
    fn matching_activity(
        &self,
        intent: &Intent,
        mime_type: Option<&str>,
        data: Option<&str>,
    ) -> Option<String> {
        let bind = &self.start.bind;
        let scheme = match data {
            Some(uri) => Some(uri.split_once(':')?.0),
            None => None,
        };
        if intent.component.is_some()
            || intent
                .package
                .as_ref()
                .is_some_and(|name| *name != bind.package_name)
            || intent.clip.is_some()
            || matches!(scheme, Some("http" | "https"))
            || (data.is_none() && intent.host_request().is_some())
        {
            return None;
        }
        let wanted = Wanted {
            action: intent.action.as_deref()?,
            categories: &intent.categories,
            mime_type,
            scheme,
        };
        (self.start.packages.as_ref()?)
            .matching_activity(&bind.info, &bind.process_name, &wanted)
            .ok()?
    }

    /// An Activity of this app that `intent` names.
    fn own_destination(
        &self,
        mut intent: Intent,
        wanted: Option<i32>,
        uid: u32,
    ) -> Result<Destination, Refusal> {
        let bind = &self.start.bind;
        let extras = intent.extras.take();
        let Some((package, class)) = intent.component.take() else {
            return Ok(Destination::Unresolved(START_INTENT_NOT_RESOLVED));
        };
        if package != bind.package_name {
            intent.component = Some((package, class));
            intent.extras = extras;
            return Ok(Destination::Neighbor(Box::new(intent), wanted));
        }
        let first = &self.start.launch;
        if intent.package.as_ref().is_some_and(|name| *name != package)
            || intent.extended_flags != 0
            || intent.content_user_hint != -2
        {
            return Err(denied());
        }
        // The component is explicit and private to the caller. Action, type
        // and categories are only data for it. `reuse` reads the flags.
        const PLACED: i32 = NEW_TASK
            | SINGLE_TOP
            | CLEAR_TOP
            | NO_ANIMATION
            | RESET_TASK_IF_NEEDED
            | CLEAR_TASK
            | EXCLUDE_FROM_RECENTS
            | REORDER_TO_FRONT
            | NO_USER_ACTION;
        // Read and write grants say nothing to the app that holds the data.
        let grants = match &intent.uri {
            Some((_, uri)) if uri.starts_with("content://") => 0b11,
            _ => 0,
        };
        if intent.flags & !(PLACED | NEW_DOCUMENT | grants) != 0 {
            return Err(unanswered(format!(
                "private Activity launch flags={:#x}",
                intent.flags
            )));
        }
        let packages = self.start.packages.as_ref().ok_or_else(denied)?;
        let mut info = packages
            .own_activity(&bind.info, &bind.process_name, &class)
            .map_err(|e| unanswered(e.to_string()))?;
        // The session has one task, so singleInstance shares it too.
        if matches!(info.launch_mode, 2 | 3) {
            // ActivityStarter.computeLaunchingTaskFlags, before the first
            // window and with no other instance in the private task.
            intent.flags |= NEW_TASK;
        }
        // ActivityStarter.adjustLaunchFlagsToDocumentMode: these modes and
        // "never" win over the flag.
        if matches!(info.launch_mode, 2 | 3) || info.document_launch_mode == 3 {
            intent.flags &= !NEW_DOCUMENT;
        }
        // Then a document that nobody waits for goes to a task of its own.
        // One with a result stays in the task that asks.
        let document = intent.flags & NEW_DOCUMENT != 0;
        if document && wanted.is_none() {
            intent.flags |= NEW_TASK;
        }
        scope_affinity(&mut info, bind.info.uid);
        intent.component = Some((package, class));
        let mut launch = Box::new(first.clone());
        launch.info = info;
        launch.intent = intent;
        launch.referrer = Some(bind.package_name.clone());
        launch.ident = first.ident.checked_add(1).ok_or_else(denied)?;
        launch.proc_state = PROCESS_STATE_TOP;
        // `RootWindowContainer.FindTaskResult`: a document with the component
        // and the data of the one that opened the task is this same task.
        let same = |(root, first): &(String, Intent)| {
            Some(root.as_str()) == self::class(&launch) && first.uri == launch.intent.uri
        };
        let tasked = launch.intent.flags & NEW_TASK != 0;
        if document && tasked && !self.task.root.as_ref().is_some_and(same) {
            // The data may be private, so only its presence is said.
            let (root, first) = (self.task.root.as_ref()).map_or(("none", false), |(root, i)| {
                (root.as_str(), i.uri.is_some())
            });
            return Err(unanswered(format!(
                "a document in a task of its own flags={:#x} class={} data={} root={root} data={first}",
                launch.intent.flags,
                self::class(&launch).unwrap_or("none"),
                launch.intent.uri.is_some(),
            )));
        }
        if !valid_application(uid, bind, &launch) {
            return Err(denied());
        }
        if let Some(extras) = extras {
            // A request can fit through Binder while its expanded launch
            // (including ActivityInfo and configuration) cannot. Check the
            // actual wire size before pausing. Tokens are fixed-width.
            launch.intent.extras = Some(extras);
            let items = Self::launch_items(launch, self.token());
            let fits = transaction::schedule(&items).0.len() <= crate::android::binder::MAX_PARCEL;
            if !fits {
                return Err(unanswered("private Activity launch exceeds Binder limit"));
            }
            let [Item::Launch(checked), _] = items else {
                unreachable!("launch_items starts with the admitted Activity");
            };
            launch = checked;
        }
        Ok(Destination::Private(launch, wanted))
    }

    pub(super) fn finish_activity(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let Some((_, carried)) = (call.objects.split_first())
            .filter(|(first, _)| **first == request.position())
        else {
            return Err(denied());
        };
        let token = (request.nullable_local_binder().map_err(malformed)?).ok_or_else(denied)?;
        let code = request.i32().map_err(malformed)?;
        let data = match request.i32().map_err(malformed)? {
            0 if carried.is_empty() => None,
            1 => {
                let mut intent = Intent::read_activity(request).map_err(malformed)?;
                if intent.clip.is_some() {
                    return Err(unanswered("result with clip data"));
                }
                if !carried.is_empty() && self.strange_extras(&intent, carried.len()) {
                    return Err(denied());
                }
                self.keep_extras(&mut intent)?;
                Some(Box::new(intent))
            }
            _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
        };
        /// `Activity.FINISH_TASK_WITH_ROOT_ACTIVITY`.
        const WITH_ROOT: i32 = 1;
        const WITH_ACTIVITY: i32 = 2;
        let task = request.i32().map_err(malformed)?;
        if !(0..=WITH_ACTIVITY).contains(&task) {
            return Err(denied());
        }
        finish(request)?;
        self.screen_finished(token, code, data.as_deref());
        self.adding_finished(token, code, data.as_deref());
        let top = self.handoff.node();
        let below = self.below();
        let root = below.first().copied().unwrap_or(top);
        let known = token == top || below.contains(&token);
        if known && (task == WITH_ACTIVITY || task == WITH_ROOT && token == root) {
            // The whole task goes, without a result.
            self.finish_with(top, &below)?;
        } else {
            self.finish_token(token, code, data)?;
        }
        self.leave_undrawn()
    }

    /// Every Activity under the one on top, from the root up.
    fn below(&self) -> Vec<u64> {
        let mut below: Vec<u64> = self.ancestors.iter().map(|(live, ..)| *live).collect();
        if let Handoff::Visiting { parent, .. } = self.handoff {
            below.push(parent);
        }
        below
    }

    fn finish_with(&mut self, token: u64, below: &[u64]) -> Result<(), Refusal> {
        for live in below {
            self.finish_covered(*live, 0, None);
        }
        self.sweep();
        self.finish_token(token, 0, None)
    }

    /// `ActivityClientController.finishActivityAffinity`: this Activity and
    /// every one below it. The private task has a single affinity.
    pub(super) fn finish_affinity(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        if call.objects != [request.position()] {
            return Err(denied());
        }
        let token = (request.nullable_local_binder().map_err(malformed)?).ok_or_else(denied)?;
        finish(request)?;
        let mut below = self.below();
        if let Some(at) = below.iter().position(|live| *live == token) {
            below.truncate(at);
        } else if token != self.handoff.node() {
            return Ok(());
        }
        self.finish_with(token, &below)?;
        self.leave_undrawn()
    }

    /// One that is gone, or already leaving, has nothing else to do. r1
    /// answers that it finished.
    fn finish_token(
        &mut self,
        token: u64,
        code: i32,
        data: Option<Box<Intent>>,
    ) -> Result<(), Refusal> {
        if self.closing() {
            return Ok(());
        }
        let resumed = self.state == State::Resumed;
        let idle = self.task.deferred.is_empty();
        let top = self.handoff.node() == token;
        let covered = self.covered(token);
        match &mut self.handoff {
            Handoff::Requested {
                finishing, launch, ..
            } if token == ACTIVITY_TOKEN => {
                if !*finishing {
                    launch.intent.inherit_reset(&self.start.launch.intent);
                    *finishing = true;
                }
            }
            Handoff::Pushing { parent, .. } if *parent == token => {
                self.finish_covered(token, code, data);
            }
            Handoff::Covering { .. } if token == ACTIVITY_TOKEN => {
                self.finish_covered(token, code, data);
            }
            Handoff::Visiting { parent, child, .. }
                if *child == token
                    && self.task.awake == Some(*parent)
                    && self.task.finishing.contains(parent)
                    && resumed
                    && idle =>
            {
                // It only waited for this one to leave.
                self.task.awake = None;
                self.sweep();
                return self.finish_token(token, code, data);
            }
            Handoff::Visiting {
                child,
                phase,
                request,
                ..
            } if *child == token && *phase == Visit::Stopped && resumed && idle => {
                // ActivityRecord.finishActivityResults. Without a request there
                // is no resultTo and the result is dropped.
                *phase = Visit::Returning(request.map(|request| ActivityResult {
                    who: None,
                    request,
                    code,
                    data,
                }));
                return self.pause(true);
            }
            Handoff::Initial | Handoff::Complete(_) if top && resumed && idle => {
                self.task.leaving = Leaving::Pausing;
                return self.pause(true);
            }
            _ if covered => {
                self.finish_covered(token, code, data);
                self.sweep();
            }
            _ if top && resumed => {
                let known =
                    |item: &Deferred| matches!(item, Deferred::Finish(t, ..) if *t == token);
                if !self.task.deferred.iter().any(known) {
                    (self.task.deferred).push_back(Deferred::Finish(token, code, data));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The last Activity paused to finish. Either something it opened takes
    /// its place or the session ends through the host window.
    fn leave(&mut self) -> Result<(), Refusal> {
        while let Some(next) = self.task.deferred.pop_front() {
            let Deferred::Start(launch, _) = next else {
                continue;
            };
            self.task.leaving = Leaving::No;
            if !self.window_drawn && matches!(self.handoff, Handoff::Initial) {
                self.handoff = Handoff::Requested {
                    launch,
                    finishing: true,
                    request: None,
                };
                return self.paused();
            }
            let token = self.handoff.node();
            self.push_above(launch, None)?;
            self.finish_covered(token, 0, None);
            return self.push_activity();
        }
        // Another app waits for a screen, and this window can show it.
        if self.window_drawn
            && !self.closing()
            && let Some(launch) = self.waiting_screen()
        {
            let token = self.handoff.node();
            self.push_above(launch, None)?;
            self.waiting_screen_opens();
            self.finish_covered(token, 0, None);
            return self.push_activity();
        }
        if !self.closing()
            && let Some(actions) = &mut self.start.actions
            && matches!(actions.close(), Ok(true))
        {
            self.task.leaving = Leaving::Closing;
            return Ok(());
        }
        self.task.leaving = Leaving::No;
        self.destroy_last()
    }

    fn destroy_last(&mut self) -> Result<(), Refusal> {
        self.state = State::Destroying;
        self.schedule(&[Item::Destroy {
            token: self.token(),
            finished: true,
        }])
    }

    /// The host closed the window. The last Activity may be paused already.
    pub(super) fn finish_paused(&mut self) -> Option<Result<(), Refusal>> {
        match self.task.leaving {
            Leaving::No => None,
            Leaving::Pausing => Some(Ok(())),
            Leaving::Closing => {
                self.task.leaving = Leaving::No;
                Some(self.destroy_last())
            }
        }
    }

    /// Whether the next Activity took the place of one that has no window.
    fn replace_without_window(&mut self) -> Result<bool, Refusal> {
        let window = self.window.as_ref();
        match (self.app).change_activity(WindowChange::Replace, window, ACTIVITY_TOKEN, NEXT) {
            Ok(()) => {
                self.window_drawn = false;
                self.window_presented = false;
                Ok(true)
            }
            Err(error) if error.kind() == io::ErrorKind::ResourceBusy => Ok(false),
            Err(error) => {
                self.state = State::Lost;
                let reason = format!("window transfer: {error}");
                Err(Refusal::Exception(EX_ILLEGAL_STATE, reason))
            }
        }
    }

    /// Whether the window changed. A dialog or a queued frame can hold it
    /// for a moment, except when there is no window to wait for.
    fn transfer(&mut self, change: WindowChange, old: u64, new: u64) -> Result<bool, Refusal> {
        const ATTEMPTS: u8 = 8;
        let changed = (self.app).change_activity(change, self.window.as_ref(), old, new);
        self.window_presented = false;
        match changed {
            Ok(()) => {
                self.task.waiting = 0;
                self.window_drawn = false;
                Ok(true)
            }
            Err(error)
                if error.kind() == io::ErrorKind::ResourceBusy
                    && (change != WindowChange::Replace
                        || matches!(self.handoff, Handoff::Pushing { .. }))
                    && self.task.waiting < ATTEMPTS =>
            {
                self.task.waiting += 1;
                Ok(false)
            }
            Err(error) => {
                self.state = State::Lost;
                let reason = format!("window transfer: {error}");
                Err(Refusal::Exception(EX_ILLEGAL_STATE, reason))
            }
        }
    }

    /// The Activity that is leaving opened another one after it finished.
    /// That one takes its place, and the caller below never resumes, unless
    /// the launch is for the caller itself.
    fn next_takes_over(&mut self) -> Result<bool, Refusal> {
        let Some(Deferred::Start(launch, _)) = self.task.deferred.front() else {
            return Ok(false);
        };
        let below = matches!(self.handoff, Handoff::Visiting { parent, .. }
            if !self.task.finishing.contains(&parent));
        let replaced: Vec<u64> = match self.reuse(launch)? {
            Reuse::Front if below => {
                self.task.deferred.pop_front();
                return Ok(false);
            }
            Reuse::Deliver(token) if below && self.covering(token) => {
                if let Some(Deferred::Start(launch, _)) = self.task.deferred.pop_front() {
                    self.task.intents.push((token, Box::new(launch.intent)));
                }
                return Ok(false);
            }
            Reuse::Replace(last) => {
                let mut tokens: Vec<u64> = self.live().map(|(token, _)| token).collect();
                let count = tokens.iter().position(|token| *token == last);
                tokens.truncate(count.map_or(0, |at| at + 1));
                tokens
            }
            _ => Vec::new(),
        };
        if self.ancestors.len() + 2 >= crate::android::display::MAX_WINDOWS {
            return Ok(false);
        }
        self.free_token()?;
        let Handoff::Visiting { child, phase, .. } = &mut self.handoff else {
            return Ok(false);
        };
        let token = *child;
        let (code, data) = match std::mem::replace(phase, Visit::Stopped) {
            Visit::Returning(Some(result)) => (result.code, result.data),
            _ => (0, None),
        };
        // A finishing caller receives no result.
        if let Some(Deferred::Start(launch, _)) = self.task.deferred.pop_front() {
            self.push_above(launch, None)?;
        }
        self.finish_covered(token, code, data);
        for token in replaced {
            self.finish_covered(token, 0, None);
        }
        Ok(true)
    }

    /// Whether the top Activity is directly above `token`.
    fn covering(&self, token: u64) -> bool {
        matches!(self.handoff, Handoff::Visiting { parent, .. } if parent == token)
    }

    /// One see-through Activity shows the one below. Another above it covers
    /// both, which r1 does not do: only two images are composed here.
    fn push_change(&self, parent: u64, launch: &LaunchActivity) -> WindowChange {
        let packages = self.start.packages.as_ref();
        if self.window_drawn
            && self.task.awake.is_none()
            && !self.task.finishing.contains(&parent)
            && packages.is_some_and(|p| p.see_through(&self.start.bind.info, &launch.info))
        {
            WindowChange::PushSeeThrough
        } else {
            WindowChange::Push
        }
    }

    fn push_activity(&mut self) -> Result<(), Refusal> {
        let Handoff::Pushing {
            parent,
            child,
            ref launch,
            ..
        } = self.handoff
        else {
            unreachable!()
        };
        let push = self.push_change(parent, launch);
        // The only one of the task left without a window of its own.
        let bare = !self.window_drawn && !self.window_presented && self.ancestors.is_empty();
        let change = if bare {
            WindowChange::Replace
        } else {
            push
        };
        if !self.transfer(change, parent, child)? {
            return Ok(());
        }
        if change == WindowChange::PushSeeThrough {
            self.task.awake = Some(parent);
        }
        let Handoff::Pushing {
            mut launch,
            request,
            ..
        } = std::mem::take(&mut self.handoff)
        else {
            unreachable!()
        };
        std::mem::swap(&mut self.start.launch, &mut launch);
        self.handoff = Handoff::Visiting {
            parent,
            child,
            launch,
            phase: Visit::Drawing,
            request,
        };
        self.launch()
    }

    /// Close the last Activity that a transition was still changing when
    /// the host closed the window.
    pub(super) fn close_if_asked(&mut self) {
        if self.task.close
            && self.state == State::Resumed
            && !self.in_between()
            && self.finish().is_err()
        {
            self.state = State::Lost;
        }
    }

    /// Two Activities change places and neither can be closed alone.
    pub(super) fn in_between(&self) -> bool {
        matches!(
            self.handoff,
            Handoff::Restoring { .. } | Handoff::AwaitingResume | Handoff::Retiring
        )
    }

    /// The compositor put the paused Activity on screen, so the one it
    /// opened can cover it. A frame queued meanwhile refuses the change and
    /// the compositor reports again when the window settles.
    pub(super) fn cover(&mut self) -> Result<(), Refusal> {
        if self.state != State::Pausing || !self.window_presented {
            return Ok(());
        }
        self.cover_now()
    }

    fn cover_now(&mut self) -> Result<(), Refusal> {
        // One at the pause and eight as the window settles.
        const ATTEMPTS: u8 = 9;
        if self.task.waiting > 0 {
            return match &self.handoff {
                Handoff::Pushing { .. } => self.push_activity(),
                _ => self.pop_activity(),
            };
        }
        let child = self.free_token()?;
        let push = match &self.handoff {
            Handoff::Covering { launch, .. } => self.push_change(ACTIVITY_TOKEN, launch),
            _ => return Ok(()),
        };
        let Handoff::Covering { attempts, .. } = &mut self.handoff else {
            return Ok(());
        };
        self.window_presented = false;
        *attempts += 1;
        let last = *attempts == ATTEMPTS;
        let change = self.app.change_activity(
            push,
            self.window.as_ref(),
            ACTIVITY_TOKEN,
            child,
        );
        if let Err(error) = change {
            if last {
                self.state = State::Lost;
                return Err(Refusal::Exception(
                    EX_ILLEGAL_STATE,
                    format!("window transfer: {error}"),
                ));
            }
            return Ok(());
        }
        let Handoff::Covering {
            mut launch,
            request,
            ..
        } = std::mem::take(&mut self.handoff)
        else {
            unreachable!()
        };
        if push == WindowChange::PushSeeThrough {
            self.task.awake = Some(ACTIVITY_TOKEN);
        }
        self.next_token += 4;
        self.window_drawn = false;
        std::mem::swap(&mut self.start.launch, &mut launch);
        self.handoff = Handoff::Visiting {
            parent: ACTIVITY_TOKEN,
            child,
            launch,
            phase: Visit::Drawing,
            request,
        };
        self.launch()
    }

    /// A live Activity of this task, on top or covered.
    pub(super) fn task_member(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<Option<u64>, Refusal> {
        if call.objects.first() != Some(&request.position()) {
            return Err(denied());
        }
        let token = (request.nullable_local_binder().map_err(malformed)?).ok_or_else(denied)?;
        Ok((token == self.handoff.node() || self.covered(token)).then_some(token))
    }

    /// The same, for calls that r1 only answers to an Activity it knows.
    pub(super) fn live_activity(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        match self.task_member(call, request)? {
            Some(_) => Ok(()),
            None => Err(Refusal::Exception(EX_SECURITY, "unknown activity".into())),
        }
    }

    /// `ActivityRecord.setRequestedOrientation`. The window of the task belongs
    /// to the user, who gives it its shape, as r1 does for a freeform one: the
    /// request is kept and answered, and turns nothing.
    pub(super) fn request_orientation(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let token = self.task_member(call, request)?;
        let orientation = request.i32().map_err(malformed)?;
        finish(request)?;
        if let Some(token) = token {
            self.task.orientations.retain(|(kept, _)| *kept != token);
            self.task.orientations.push((token, orientation));
        }
        Ok(())
    }

    /// The last one asked for, or the one of the manifest.
    pub(super) fn requested_orientation(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<i32, Refusal> {
        let token = self.task_member(call, request)?;
        finish(request)?;
        let kept = (self.task.orientations.iter())
            .find(|(kept, _)| Some(*kept) == token)
            .map(|(_, orientation)| *orientation);
        let declared = || {
            let (_, launch) = self.live().find(|(live, _)| Some(*live) == token)?;
            Some(launch.info.screen_orientation)
        };
        Ok(kept.or_else(declared).unwrap_or(-1))
    }

    /// Whether no other live Activity of the task is below this one.
    pub(super) fn is_root(&self, token: u64) -> bool {
        if let Some(root) = self.screen_is_root(token) {
            return root;
        }
        let below = match self.handoff {
            Handoff::Visiting { parent, .. } => Some(parent),
            _ => None,
        };
        let lowest = (self.ancestors.first().map(|(live, ..)| *live)).or(below);
        lowest.unwrap_or(self.handoff.node()) == token
    }

    /// `ActivityClientController.shouldMoveTaskToBack`: the last Activity, if
    /// it is the one that the launcher opened and not one that replaced it.
    fn moves_to_back(&self, token: u64) -> bool {
        let main = |intent: &Intent| {
            intent.action.as_deref() == Some(crate::android::package::ACTION_MAIN)
                && intent.categories == [crate::android::package::CATEGORY_LAUNCHER]
                && intent.uri.is_none()
                && intent.mime_type.is_none()
        };
        token == ACTIVITY_TOKEN
            && self.is_root(token)
            && (self.task.root.as_ref()).is_none_or(|(_, first)| main(first))
    }

    /// `ActivityClientController.onBackPressed`. r1 moves the task of the one
    /// opened by the launcher to the back and keeps it alive. The host window
    /// stays where it is. Any other one is asked to finish.
    pub(super) fn back_pressed(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let Some(token) = self.task_member(call, request)? else {
            return Ok(());
        };
        if call.objects.get(1) != Some(&request.position()) || call.objects.len() != 2 {
            return Err(denied());
        }
        let callback = request.handle().map_err(malformed)?;
        finish(request)?;
        if self.moves_to_back(token) {
            return Ok(());
        }
        let mut writer = Writer::default();
        writer.interface(REQUEST_FINISH);
        (self.app)
            .send(callback, 1, Parcel::new(writer.bytes, Vec::new()))
            .map_err(|_| unanswered("finish callback unavailable"))
    }

    /// Task.willActivityBeVisible. The Activity on top stays visible until
    /// the one it opened covers it, which waits for its first frame.
    pub(super) fn will_be_visible(&self, token: u64) -> bool {
        token == self.handoff.node() && matches!(self.state, State::Resumed | State::Pausing)
    }

    /// Who receives the result of a live Activity, if anyone asked for it.
    pub(super) fn result_caller(&self, token: u64) -> Option<&LaunchActivity> {
        if token != self.handoff.node() {
            let above = (self.ancestors.iter()).position(|(live, ..)| *live == token);
            let caller = above.unwrap_or(self.ancestors.len()).checked_sub(1)?;
            let (_, launch, request) = &self.ancestors[caller];
            return request.is_some().then_some(launch);
        }
        match &self.handoff {
            Handoff::Visiting {
                launch,
                request: Some(_),
                ..
            } => Some(launch),
            _ => None,
        }
    }

    pub(super) fn stop_covered(&mut self) -> Result<(), Refusal> {
        if let Handoff::Visiting { parent, phase, .. } = &mut self.handoff
            && *phase == Visit::Drawing
        {
            if self.task.awake == Some(*parent) {
                *phase = Visit::Stopped;
                return Ok(());
            }
            *phase = Visit::Stopping;
            let token = Token::Node(*parent);
            let mut items = vec![Item::Stop { token }];
            self.task.stopping = self.task.awake.take();
            if let Some(awake) = self.task.stopping {
                items.push(Item::Stop {
                    token: Token::Node(awake),
                });
            }
            self.schedule(&items)?;
        }
        Ok(())
    }

    pub(super) fn stopped(&mut self, call: &Call<'_>, r: &mut Reader<'_>) -> bool {
        if call.objects != [r.position()] {
            return false;
        }
        let Ok(Some(token)) = r.nullable_local_binder() else {
            return false;
        };
        let below = self.task.stopping == Some(token);
        let covered = matches!(
            self.handoff,
            Handoff::Visiting { parent, phase: Visit::Stopping, .. } if parent == token
        );
        if !below && !covered {
            return false;
        }
        // Only the still-live instance can resume here. No class loading,
        // replay or retention of application-supplied Parcelable contents.
        match r.i32() {
            Ok(0) => {}
            Ok(1)
                if crate::android::binder::bundle::envelope(r).is_ok_and(|body| body.is_some()) => {
            }
            _ => return false,
        }
        // No persistable state or TaskDescription text in this profile.
        if r.i32().ok() != Some(0) || r.i32().ok() != Some(0) || !r.is_empty() {
            return false;
        }
        if below {
            self.task.stopping = None;
            return true;
        }
        if let Handoff::Visiting { phase, .. } = &mut self.handoff {
            *phase = Visit::Stopped;
        }
        self.settle();
        true
    }

    // One turn of the original queue delivers matching items in order and
    // retains every other caller in order. Both Vec conversions reuse storage.
    fn deliver_queued<T>(queue: &mut Vec<(u64, T)>, parent: u64, mut deliver: impl FnMut(T)) {
        if !queue.iter().any(|(token, _)| *token == parent) {
            return;
        }
        let mut pending = std::collections::VecDeque::from(std::mem::take(queue));
        for _ in 0..pending.len() {
            let (token, item) = pending.pop_front().expect("one turn of the queue");
            if token == parent {
                deliver(item);
            } else {
                pending.push_back((token, item));
            }
        }
        if !pending.is_empty() {
            *queue = pending.into();
        }
    }

    fn pop_activity(&mut self) -> Result<(), Refusal> {
        let Handoff::Visiting { parent, child, .. } = self.handoff else {
            unreachable!()
        };
        let stayed = self.task.awake == Some(parent);
        let change = if stayed {
            WindowChange::PopSeeThrough
        } else {
            WindowChange::Pop
        };
        if !self.transfer(change, child, parent)? {
            return Ok(());
        }
        if stayed {
            self.task.awake = None;
            // Its first frame is on screen already.
            self.window_drawn = true;
        }
        let Handoff::Visiting { launch, phase, .. } = std::mem::take(&mut self.handoff) else {
            unreachable!()
        };
        let sequence = self.start.launch.override_config.seq;
        self.start.launch = *launch;
        self.handoff = Handoff::Restoring {
            parent,
            child,
            retiring: false,
        };
        // TransactionExecutor cycles the existing stopped record through
        // restart and start before executing ResumeActivityItem.
        // A caller that missed a new language reaches it first.
        let token = Token::Node(parent);
        let mut items = Vec::from_iter(self.reconfigure(sequence));
        // The result precedes the resume, as in resumeTopActivity.
        Self::deliver_queued(&mut self.task.results, parent, |result| {
            items.push(Item::Result { token, result });
        });
        if let Visit::Returning(Some(result)) = phase {
            items.push(Item::Result { token, result });
        }
        Self::deliver_queued(&mut self.task.intents, parent, |intent| {
            items.push(Item::NewIntent {
                token,
                intent,
                referrer: Some(self.start.bind.package_name.clone()),
            });
        });
        items.push(Item::Resume {
            token,
            proc_state: -1,
            update_proc_state: false,
            forward: false,
            send_compat_fake_focus: false,
        });
        self.schedule(&items)?;
        self.schedule(&[Item::TopResumedChange {
            token,
            on_top: true,
        }])?;
        self.state = State::Resumed;
        Ok(())
    }

    pub(super) fn paused(&mut self) -> Result<(), Refusal> {
        #[cfg(feature = "counter-audit")]
        eprintln!(
            "activity-authority: paused {:?}, {}",
            self.state,
            self.handoff.name()
        );
        if self.state != State::Pausing {
            return Err(out_of_order(self.state));
        }
        match &self.handoff {
            Handoff::Pushing { .. } => return self.push_activity(),
            Handoff::Visiting {
                phase: Visit::Returning(_),
                ..
            } => {
                return if self.next_takes_over()? {
                    self.push_activity()
                } else {
                    self.pop_activity()
                };
            }
            // Paused once already. Only the compositor moves it on.
            Handoff::Covering { .. } => return Err(out_of_order(self.state)),
            _ => {}
        }
        if matches!(self.handoff, Handoff::Requested { .. }) {
            let Handoff::Requested {
                launch,
                finishing,
                request,
            } = std::mem::replace(&mut self.handoff, Handoff::AwaitingResume)
            else {
                unreachable!()
            };
            // r1 finishes a noHistory Activity once another one covers it.
            let finishes = finishing || self.leaves_no_history();
            // One that finishes after it added a window keeps it until the next
            // one covers it, as in r1. Only without a window is it replaced.
            if !finishes || !self.replace_without_window()? {
                self.handoff = Handoff::Covering {
                    launch,
                    request,
                    attempts: 0,
                };
                if finishes {
                    self.finish_covered(ACTIVITY_TOKEN, 0, None);
                }
                // r1 `completePause` goes on without a frame of this one, which
                // may never come. A window that is drawing refuses for now.
                return self.cover_now();
            }
            self.start.launch = *launch;
            return self.launch();
        }
        if self.task.leaving != Leaving::No {
            return self.leave();
        }
        self.destroy_last()
    }

    pub(super) fn resumed(&mut self, call: &Call<'_>, request: &mut Reader<'_>) -> bool {
        if call.objects != [request.position()]
            || self.activity(request).is_err()
            || !matches!(request.i32(), Ok(0 | 1))
            || !request.is_empty()
        {
            return false;
        }
        if let Handoff::Restoring {
            child, retiring, ..
        } = &mut self.handoff
        {
            if *retiring || self.state != State::Resumed {
                return false;
            }
            *retiring = true;
            let token = Token::Node(*child);
            return self
                .schedule(&[Item::Destroy {
                    token,
                    finished: true,
                }])
                .is_ok();
        }
        if matches!(self.handoff, Handoff::AwaitingResume) {
            self.handoff = Handoff::Retiring;
            return self
                .schedule(&[Item::Destroy {
                    token: Token::Node(ACTIVITY_TOKEN),
                    finished: true,
                }])
                .is_ok();
        }
        true
    }

    fn restore_caller(&mut self, child: u64) {
        self.handoff = match self.ancestors.pop() {
            Some((parent, launch, request)) => Handoff::Visiting {
                parent,
                child,
                launch,
                phase: Visit::Stopped,
                request,
            },
            None => root(child),
        };
    }

    pub(super) fn destroyed(&mut self, call: &Call<'_>, request: &mut Reader<'_>) -> bool {
        if call.objects != [request.position()] {
            return false;
        }
        let Ok(Some(node)) = request.nullable_local_binder() else {
            return false;
        };
        if !request.is_empty() {
            return false;
        }
        if let Some(at) = self.task.retired.iter().position(|gone| *gone == node) {
            self.task.retired.swap_remove(at);
            return true;
        }
        if let Handoff::Restoring {
            parent,
            child,
            retiring: true,
        } = self.handoff
            && node == child
        {
            self.restore_caller(parent);
            self.settle();
            return true;
        }
        if let Handoff::Visiting { parent, child, .. } = self.handoff
            && node == child
            && self.state == State::Destroying
        {
            self.restore_caller(parent);
            return self
                .schedule(&[Item::Destroy {
                    token: Token::Node(parent),
                    finished: true,
                }])
                .is_ok();
        }
        if matches!(self.handoff, Handoff::Retiring) && node == ACTIVITY_TOKEN {
            self.handoff = Handoff::Complete(NEXT);
            self.settle();
            return true;
        }
        if self.windowless
            && !self.closing()
            && node == self.handoff.node()
            && matches!(self.handoff, Handoff::Initial)
            && self.state == State::Destroying
        {
            self.task = Task::default();
            self.window_drawn = false;
            self.window_presented = false;
            self.state = State::Attached;
            // It served another app without a window, and may serve the next.
            // One that opened meanwhile has nothing to show, and ends all.
            if self.close_late_window() {
                return true;
            }
            self.show_screens();
            return self.state != State::Attached
                || self.set_process_state(PROCESS_STATE_CACHED_EMPTY).is_ok();
        }
        if node != self.handoff.node()
            || !matches!(self.handoff, Handoff::Initial | Handoff::Complete(_))
            || self.state != State::Destroying
            || !self
                .drain
                .as_ref()
                .is_none_or(|d| d.deadline.is_some_and(|limit| Instant::now() < limit))
        {
            return false;
        }
        self.state = State::Destroyed;
        true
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
