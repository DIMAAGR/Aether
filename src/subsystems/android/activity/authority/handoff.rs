//! An initial, finishing handoff or a private, same-process visit
//! with a bounded stack of stopped callers. No Activity token is recycled.
use super::*;

pub(super) const NEXT: u64 = MOUNT_NODE + 1;

#[derive(PartialEq)]
pub(super) enum Visit {
    Drawing,
    Stopping,
    Stopped,
    Returning,
}

#[derive(Default)]
pub(super) enum Handoff {
    #[default]
    Initial,
    Requested {
        launch: Box<LaunchActivity>,
        finishing: bool,
    },
    AwaitingResume,
    Retiring,
    Complete,
    Pushing {
        parent: u64,
        child: u64,
        launch: Box<LaunchActivity>,
    },
    Visiting {
        parent: u64,
        child: u64,
        launch: Box<LaunchActivity>,
        phase: Visit,
    },
    Restoring {
        parent: u64,
        child: u64,
        retiring: bool,
    },
}

impl Handoff {
    pub(super) fn node(&self) -> u64 {
        match self {
            Self::Initial | Self::Requested { .. } => ACTIVITY_TOKEN,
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
    Private(Box<LaunchActivity>),
    Web(String),
    Languages,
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
        if self.state != State::Resumed {
            return Err(out_of_order(self.state));
        }
        const START_ABORTED: i32 = 102;
        if self.window_drawn {
            if !matches!(
                self.handoff,
                Handoff::Initial
                    | Handoff::Complete
                    | Handoff::Visiting {
                        phase: Visit::Stopped,
                        ..
                    }
            ) {
                return Err(unanswered("Activity transition in progress"));
            }
        } else if !matches!(self.handoff, Handoff::Initial) {
            return Err(unanswered("initial Activity handoff already consumed"));
        }
        let launch = match self.destination(call, request)? {
            Destination::Private(launch) => launch,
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
            let parent = self.handoff.node();
            let child = self.next_token;
            if child > FIRST_FACADE_NODE - 4 {
                return Err(unanswered("Activity tokens exhausted"));
            }
            self.pause(false)?;
            if let Handoff::Visiting { parent, launch, .. } = std::mem::take(&mut self.handoff) {
                self.ancestors.push((parent, launch));
            }
            self.next_token += 4;
            self.handoff = Handoff::Pushing {
                parent,
                child,
                launch,
            };
            return Ok(0);
        }
        self.pause(false)?;
        self.handoff = Handoff::Requested {
            launch,
            finishing: false,
        };
        Ok(0)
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
            Destination::Private(launch) => Ok(launch),
            Destination::Web(_) | Destination::Languages => Err(denied()),
        }
    }

    fn destination(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<Destination, Refusal> {
        let caller = self.launch_caller(request)?;
        let bind = &self.start.bind;
        let (mut intent, data) = if self.window_drawn {
            Intent::read_activity(request).map_err(malformed)?
        } else {
            (Intent::read(request).map_err(malformed)?, None)
        };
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
        if call.objects != [caller, result_to]
            || request.nullable_string().map_err(malformed)?.is_some()
            || request.i32().map_err(malformed)? != -1
            || request.i32().map_err(malformed)? != 0
            || request.i32().map_err(malformed)? != 0
            || request.i32().map_err(malformed)? != 0
        {
            return Err(denied());
        }
        finish(request)?;
        if let Some(url) = data {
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
            || intent
                != (Intent {
                    content_user_hint: -2,
                    ..Default::default()
                })
        {
            return Err(denied());
        }
        let packages = self.start.packages.as_ref().ok_or_else(denied)?;
        let mut info = if self.window_drawn {
            packages.own_activity(&bind.info, &class)
        } else {
            packages.initial_destination(&bind.info, &class)
        }
        .map_err(|e| unanswered(e.to_string()))?;
        if info.launch_mode == 2 {
            // ActivityStarter.computeLaunchingTaskFlags, before the first
            // window and with no other instance in the private task.
            intent.flags |= 0x1000_0000; // FLAG_ACTIVITY_NEW_TASK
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
        Ok(Destination::Private(launch))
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
        for _ in 0..3 {
            if request.i32().map_err(malformed)? != 0 {
                return Err(denied());
            }
        }
        finish(request)?;
        if let Handoff::Visiting { phase, .. } = &mut self.handoff {
            if self.state != State::Resumed || *phase != Visit::Stopped {
                return Err(denied());
            }
            *phase = Visit::Returning;
            return self.pause(true);
        }
        let Handoff::Requested { finishing, launch } = &mut self.handoff else {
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
        Ok(())
    }

    fn push_activity(&mut self) -> Result<(), Refusal> {
        let Handoff::Pushing {
            parent,
            child,
            mut launch,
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
        };
        self.launch()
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
                phase: Visit::Returning,
                ..
            } => return self.pop_activity(),
            _ => {}
        }
        if matches!(self.handoff, Handoff::Requested { .. }) {
            let Handoff::Requested {
                launch,
                finishing: true,
            } = std::mem::replace(&mut self.handoff, Handoff::AwaitingResume)
            else {
                self.state = State::Lost;
                return Err(unanswered("cannot retain the preceding Activity"));
            };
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
            Some((parent, launch)) => Handoff::Visiting {
                parent,
                child,
                launch,
                phase: Visit::Stopped,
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
