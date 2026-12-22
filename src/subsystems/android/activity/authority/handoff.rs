//! An initial, finishing handoff or a private, same-process visit
//! with a bounded stack of stopped callers. No Activity token is recycled.
use super::*;
use crate::android::binder::bundle::PrivateExtras;
use crate::android::{activity::transaction::ActivityResult, package::app_info::FLAG_NO_HISTORY};

pub(super) const NEXT: u64 = MOUNT_NODE + 1;
/// `Activity.REQUEST_PERMISSIONS_WHO_PREFIX`.
const REQUEST_PERMISSIONS: &str = "android.content.pm.action.REQUEST_PERMISSIONS";
const PERMISSION_NAMES: &str = "android.content.pm.extra.REQUEST_PERMISSIONS_NAMES";
const PERMISSION_DEVICE: &str = "android.content.pm.extra.REQUEST_PERMISSIONS_DEVICE_ID";
const PERMISSION_RESULTS: &str = "android.content.pm.extra.REQUEST_PERMISSIONS_RESULTS";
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
    Complete,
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

impl Handoff {
    pub(super) fn node(&self) -> u64 {
        match self {
            Self::Initial | Self::Requested { .. } | Self::Covering { .. } => ACTIVITY_TOKEN,
            Self::Pushing { parent, .. } | Self::Restoring { parent, .. } => *parent,
            Self::Visiting { child, .. } => *child,
            _ => NEXT,
        }
    }
}

fn root(parent: u64) -> Handoff {
    if parent == ACTIVITY_TOKEN {
        Handoff::Initial
    } else {
        Handoff::Complete
    }
}

fn denied() -> Refusal {
    Refusal::Exception(EX_SECURITY, "invalid Activity handoff".into())
}

enum Destination {
    Private(Box<LaunchActivity>, Option<i32>),
    Web(String),
    Languages,
    /// `Activity.requestPermissions`: the request code, `resultWho` and the
    /// permission names.
    Permissions(i32, String, Vec<String>),
}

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
        const START_ABORTED: i32 = 102;
        if self.closing() {
            // The app may still resume once more while the session ends.
            return Ok(START_ABORTED);
        }
        if self.state != State::Resumed {
            return Err(out_of_order(self.state));
        }
        let blocked = if self.window_drawn {
            (!matches!(
                self.handoff,
                Handoff::Initial
                    | Handoff::Complete
                    | Handoff::Visiting {
                        phase: Visit::Stopped,
                        ..
                    }
            ))
            .then_some("Activity transition in progress")
        } else {
            (!matches!(self.handoff, Handoff::Initial))
                .then_some("initial Activity handoff already consumed")
        };
        let destination = match (self.destination(call, request), blocked) {
            // The session has no prompt and grants nothing at run time. That is
            // a permission fixed by policy, which the r1 PermissionController
            // answers at once with the current state. The Activity on top does
            // not change, not even in a transition.
            (Ok(Destination::Permissions(request, who, names)), _) => {
                let uid = call.uid;
                let states = names
                    .iter()
                    .map(|name| self.start.permissions.check(Some(name), uid, 0, uid))
                    .collect::<io::Result<Vec<_>>>()
                    .map_err(|_| unanswered("permission outside the admitted profile"))?;
                eprintln!(
                    "activity-authority: permission request without a prompt, granted {} of {}",
                    states.iter().filter(|state| **state == 0).count(),
                    names.len()
                );
                let answer = Intent {
                    action: Some(REQUEST_PERMISSIONS.into()),
                    content_user_hint: -2,
                    extras: Some(PrivateExtras::answers(
                        (PERMISSION_NAMES, &names),
                        (PERMISSION_RESULTS, &states),
                    )),
                    ..Default::default()
                };
                let token = Token::Node(self.handoff.node());
                self.schedule(&[Item::Result {
                    token,
                    result: ActivityResult {
                        who: Some(who),
                        request,
                        code: -1, // RESULT_OK
                        data: Some(Box::new(answer)),
                    },
                }])?;
                return Ok(0);
            }
            (_, Some(reason)) => return Err(unanswered(reason)),
            (destination, None) => destination?,
        };
        let (launch, wanted) = match destination {
            Destination::Permissions(..) => return Err(denied()),
            Destination::Private(launch, wanted) => (launch, wanted),
            Destination::Languages => {
                let (Some(languages), Some(actions)) =
                    (&self.start.languages, &mut self.start.actions)
                else {
                    return Ok(-91);
                };
                if self.picker.is_some() {
                    return Ok(START_ABORTED);
                }
                let tags = (languages.choices)().map_err(malformed)?;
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
                    Err(_) => -91,
                });
            }
            Destination::Web(url) => {
                const START_INTENT_NOT_RESOLVED: i32 = -91;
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
        if self.window_drawn {
            if self.start.packages.is_none() {
                return Err(unanswered("no private Activity catalog"));
            }
            // Each ancestor retains a base window, as do the current
            // Activity and its immediate parent. Never pause past the budget.
            if matches!(self.handoff, Handoff::Visiting { .. })
                && self.ancestors.len() + 2 >= crate::android::display::MAX_WINDOWS
            {
                return Ok(START_ABORTED);
            }
            if self.leaves_no_history() {
                return Err(unanswered("covering a noHistory Activity"));
            }
            let parent = self.handoff.node();
            let child = self.free_token()?;
            self.pause(false)?;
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
                request: wanted,
            };
            return Ok(0);
        }
        self.pause(false)?;
        self.handoff = Handoff::Requested {
            launch,
            finishing: false,
            request: wanted,
        };
        Ok(0)
    }

    /// The host asked the session to end and the last Activity is leaving.
    fn closing(&self) -> bool {
        self.state != State::Resumed
            && (self.drain.as_ref()).is_some_and(|drain| drain.deadline.is_some())
    }

    fn leaves_no_history(&self) -> bool {
        self.start.launch.info.flags & FLAG_NO_HISTORY != 0
    }

    fn free_token(&self) -> Result<u64, Refusal> {
        if self.next_token > FIRST_FACADE_NODE - 4 {
            return Err(unanswered("Activity tokens exhausted"));
        }
        Ok(self.next_token)
    }

    /// The class names of every live Activity of the task, top first.
    fn stack(&self) -> impl Iterator<Item = &str> {
        let below = match &self.handoff {
            Handoff::Visiting { launch, .. } => Some(launch),
            _ => None,
        };
        std::iter::once(&self.start.launch)
            .chain(below.map(|launch| &**launch))
            .chain(self.ancestors.iter().rev().map(|(_, launch, _)| &**launch))
            .filter_map(|launch| launch.info.component.item.name.as_deref())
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

    // Resolve the private component against the live caller. No lifecycle
    // or window state changes until the transition itself is admitted.
    #[cfg(test)]
    pub(super) fn private_launch(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<Box<LaunchActivity>, Refusal> {
        match self.destination(call, request)? {
            Destination::Private(launch, _) => Ok(launch),
            _ => Err(denied()),
        }
    }

    fn destination(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<Destination, Refusal> {
        let caller = self.launch_caller(request)?;
        let bind = &self.start.bind;
        let (mut intent, data) = Intent::read_activity(request).map_err(malformed)?;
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
        if request.nullable_string().map_err(malformed)?.is_some() {
            return Err(denied());
        }
        let result_to = request.position();
        self.activity(request)?;
        let who = request.nullable_string().map_err(malformed)?;
        let asks = intent.action.as_deref() == Some(REQUEST_PERMISSIONS)
            && who
                .as_ref()
                .is_some_and(|who| who.starts_with(PERMISSIONS_WHO));
        if call.objects != [caller, result_to] || (who.is_some() && !asks) {
            return Err(denied());
        }
        let wanted = request.i32().map_err(malformed)?;
        // startFlags, profilerInfo and options.
        for _ in 0..3 {
            if request.i32().map_err(malformed)? != 0 {
                return Err(denied());
            }
        }
        finish(request)?;
        let wanted = (wanted >= 0).then_some(wanted);
        if let (true, Some(who)) = (asks, who) {
            // PackageManager.buildRequestPermissionsIntent. The package is null
            // without a PermissionController in the session.
            return match wanted {
                Some(code) if data.is_none() && intent.component.is_none() && intent.flags == 0 => {
                    let names = (intent.extras.as_ref())
                        .ok_or_else(denied)?
                        .strings(PERMISSION_NAMES, (PERMISSION_DEVICE, 0))
                        .map_err(malformed)?;
                    Ok(Destination::Permissions(code, who, names))
                }
                _ => Err(denied()),
            };
        }
        if let Some(url) = data {
            if wanted.is_some() {
                return Err(unanswered("result from another application"));
            }
            // FLAG_ACTIVITY_NEW_TASK is valid on an external VIEW. It
            // never changes the hosted task or grants access to URI data.
            const NEW_TASK: i32 = 0x1000_0000;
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
                return Err(denied());
            }
            return Ok(Destination::Web(url));
        }
        let extras = intent.extras.take();
        let (package, class) = intent.component.take().ok_or_else(denied)?;
        let first = &self.start.launch;
        if package != bind.package_name
            || first.info.component.item.name.as_ref() == Some(&class)
            || first.info.target_activity.as_ref() == Some(&class)
            || intent.package.as_ref().is_some_and(|name| *name != package)
            || intent.extended_flags != 0
            || intent.content_user_hint != -2
        {
            return Err(denied());
        }
        // The component is explicit and private to the caller. Action, type
        // and categories are only data for it. These flags place a standard
        // Activity on top of the only task while it has no other instance.
        const NEW_TASK: i32 = 0x1000_0000;
        const SINGLE_TOP: i32 = 0x2000_0000;
        const CLEAR_TOP: i32 = 0x0400_0000;
        const NO_ANIMATION: i32 = 0x0001_0000;
        let reuses = intent.flags & (SINGLE_TOP | CLEAR_TOP) != 0;
        if intent.flags & !(NEW_TASK | SINGLE_TOP | CLEAR_TOP | NO_ANIMATION) != 0
            || (reuses && self.stack().any(|live| live == class))
        {
            return Err(unanswered("private Activity launch flags"));
        }
        if wanted.is_some() && intent.flags & NEW_TASK != 0 {
            return Err(unanswered("result from a new task"));
        }
        let packages = self.start.packages.as_ref().ok_or_else(denied)?;
        let mut info = packages
            .own_activity(&bind.info, &class)
            .map_err(|e| unanswered(e.to_string()))?;
        if info.launch_mode != 0 && self.stack().any(|live| live == class) {
            return Err(unanswered("private Activity already in the task"));
        }
        if info.launch_mode == 2 {
            if wanted.is_some() {
                return Err(unanswered("result from a new task"));
            }
            // ActivityStarter.computeLaunchingTaskFlags, before the first
            // window and with no other instance in the private task.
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
        if !valid_application(call.uid, bind, &launch) {
            return Err(denied());
        }
        if let Some(extras) = extras {
            // A request can fit through Binder while its expanded launch
            // (including ActivityInfo and configuration) cannot. Check the
            // actual wire size before pausing. Tokens are fixed-width.
            launch.intent.extras = Some(extras);
            let items = Self::launch_items(launch.clone(), self.token());
            let fits = transaction::schedule(&items).0.len() <= crate::android::binder::MAX_PARCEL;
            if !fits {
                return Err(unanswered("private Activity launch exceeds Binder limit"));
            }
        }
        Ok(Destination::Private(launch, wanted))
    }

    pub(super) fn finish_activity(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        if call.objects != [request.position()] {
            return Err(denied());
        }
        self.activity(request)?;
        let code = request.i32().map_err(malformed)?;
        let data = match request.i32().map_err(malformed)? {
            0 => None,
            1 => match Intent::read_activity(request).map_err(malformed)? {
                (intent, None) => Some(Box::new(intent)),
                _ => return Err(unanswered("result with a data URI")),
            },
            _ => return Err(malformed(io::ErrorKind::InvalidData.into())),
        };
        // finishTask: DONT_FINISH_TASK_WITH_ACTIVITY.
        if request.i32().map_err(malformed)? != 0 {
            return Err(denied());
        }
        finish(request)?;
        if let Handoff::Visiting { phase, request, .. } = &mut self.handoff {
            if self.state != State::Resumed || *phase != Visit::Stopped {
                return Err(denied());
            }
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
        let Handoff::Requested {
            finishing, launch, ..
        } = &mut self.handoff
        else {
            return Err(denied());
        };
        if *finishing {
            return Err(denied());
        }
        launch.intent.inherit_reset(&self.start.launch.intent);
        *finishing = true;
        Ok(())
    }

    fn transfer(&mut self, change: WindowChange, old: u64, new: u64) -> Result<(), Refusal> {
        self.app
            .change_activity(change, self.window.as_ref(), old, new)
            .map_err(|e| {
                self.state = State::Lost;
                Refusal::Exception(EX_ILLEGAL_STATE, format!("window transfer: {e}"))
            })?;
        self.window_drawn = false;
        self.window_presented = false;
        Ok(())
    }

    fn push_activity(&mut self) -> Result<(), Refusal> {
        let Handoff::Pushing {
            parent,
            child,
            mut launch,
            request,
        } = std::mem::take(&mut self.handoff)
        else {
            unreachable!()
        };
        self.transfer(WindowChange::Push, parent, child)?;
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

    /// The compositor put the paused Activity on screen, so the one it
    /// opened can cover it. A frame queued meanwhile refuses the change and
    /// the compositor reports again when the window settles.
    pub(super) fn cover(&mut self) -> Result<(), Refusal> {
        const ATTEMPTS: u8 = 8;
        if self.state != State::Pausing || !self.window_presented {
            return Ok(());
        }
        let child = self.free_token()?;
        let Handoff::Covering { attempts, .. } = &mut self.handoff else {
            return Ok(());
        };
        self.window_presented = false;
        *attempts += 1;
        let last = *attempts == ATTEMPTS;
        let change = self.app.change_activity(
            WindowChange::Push,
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

    /// Task.willActivityBeVisible. The Activity on top stays visible until
    /// the one it opened covers it, which waits for its first frame.
    pub(super) fn will_be_visible(&self) -> bool {
        matches!(self.state, State::Resumed | State::Pausing)
    }

    /// Who receives the result of the current visit, if anyone asked for it.
    pub(super) fn result_caller(&self) -> Option<&LaunchActivity> {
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
            *phase = Visit::Stopping;
            let token = Token::Node(*parent);
            self.schedule(&[Item::Stop { token }])?;
        }
        Ok(())
    }

    pub(super) fn stopped(&mut self, call: &Call<'_>, r: &mut Reader<'_>) -> bool {
        let Handoff::Visiting { parent, phase, .. } = &mut self.handoff else {
            return false;
        };
        if *phase != Visit::Stopping
            || call.objects != [r.position()]
            || r.nullable_local_binder().ok() != Some(Some(*parent))
        {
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
        *phase = Visit::Stopped;
        true
    }

    fn pop_activity(&mut self) -> Result<(), Refusal> {
        let Handoff::Visiting {
            parent,
            child,
            launch,
            phase,
            ..
        } = std::mem::take(&mut self.handoff)
        else {
            unreachable!()
        };
        self.transfer(WindowChange::Pop, child, parent)?;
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
        if let Visit::Returning(Some(result)) = phase {
            items.push(Item::Result { token, result });
        }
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
        if self.state != State::Pausing {
            return Err(out_of_order(self.state));
        }
        match &self.handoff {
            Handoff::Pushing { .. } => return self.push_activity(),
            Handoff::Visiting {
                phase: Visit::Returning(_),
                ..
            } => return self.pop_activity(),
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
            if !finishing && !self.leaves_no_history() {
                self.handoff = Handoff::Covering {
                    launch,
                    request,
                    attempts: 0,
                };
                return self.cover();
            }
            self.transfer(WindowChange::Replace, ACTIVITY_TOKEN, NEXT)?;
            self.start.launch = *launch;
            return self.launch();
        }
        self.state = State::Destroying;
        self.schedule(&[Item::Destroy {
            token: self.token(),
            finished: true,
        }])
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
        if let Handoff::Restoring {
            parent,
            child,
            retiring: true,
        } = self.handoff
            && node == child
        {
            self.restore_caller(parent);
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
            self.handoff = Handoff::Complete;
            return true;
        }
        if node != self.handoff.node()
            || !matches!(self.handoff, Handoff::Initial | Handoff::Complete)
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
