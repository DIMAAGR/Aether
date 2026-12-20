//! One same-process transition before the initial window is drawn.
//! The old Activity must finish before it acknowledges its pause.
use super::*;

pub(super) const NEXT: u64 = MOUNT_NODE + 1;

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
}

impl Handoff {
    pub(super) fn node(&self) -> u64 {
        match self {
            Self::Initial | Self::Requested { .. } => ACTIVITY_TOKEN,
            _ => NEXT,
        }
    }
}

fn denied() -> Refusal {
    Refusal::Exception(EX_SECURITY, "invalid Activity handoff".into())
}

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn start_activity(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        if !self.session_client(call)
            || !FixturePrincipal::matches_visual_context(call.security_context)
        {
            return Err(denied());
        }
        if self.state != State::Resumed {
            return Err(out_of_order(self.state));
        }
        if self.window_drawn {
            return Err(unanswered(
                "startActivity after first draw requires a task stack",
            ));
        }
        if !matches!(self.handoff, Handoff::Initial) {
            return Err(unanswered("initial Activity handoff already consumed"));
        }
        let caller = request.position();
        let bind = &self.start.bind;
        if Some(request.handle().map_err(malformed)?) != self.thread
            || request.string().map_err(malformed)? != bind.package_name
            || request.nullable_string().map_err(malformed)?.is_some()
            || request.i32().map_err(malformed)? != 1
        {
            return Err(denied());
        }
        let mut intent = Intent::read(request).map_err(malformed)?;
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
            || request.nullable_string().map_err(malformed)?.is_some()
        {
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
        let packages = self.start.packages.as_ref().ok_or_else(denied)?;
        let mut info = packages
            .private_activity(&bind.info, &class)
            .map_err(|e| unanswered(e.to_string()))?;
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
        self.pause(false)?;
        self.handoff = Handoff::Requested {
            launch,
            finishing: false,
        };
        Ok(())
    }

    pub(super) fn finish_activity(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        if !FixturePrincipal::matches_visual_context(call.security_context)
            || call.objects != [request.position()]
        {
            return Err(denied());
        }
        self.activity(request)?;
        for _ in 0..3 {
            if request.i32().map_err(malformed)? != 0 {
                return Err(denied());
            }
        }
        finish(request)?;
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

    pub(super) fn paused(&mut self, call: &Call<'_>) -> Result<(), Refusal> {
        if self.state != State::Pausing {
            return Err(out_of_order(self.state));
        }
        if matches!(self.handoff, Handoff::Requested { .. }) {
            if !FixturePrincipal::matches_visual_context(call.security_context)
                || call.objects.len() != 1
            {
                return Err(denied());
            }
            let Handoff::Requested {
                launch,
                finishing: true,
            } = std::mem::replace(&mut self.handoff, Handoff::AwaitingResume)
            else {
                self.state = State::Lost;
                return Err(unanswered("cannot retain the preceding Activity"));
            };
            self.app
                .replace_activity(self.window.take(), ACTIVITY_TOKEN, NEXT)
                .map_err(|error| {
                    self.state = State::Lost;
                    Refusal::Exception(EX_ILLEGAL_STATE, format!("window transfer: {error}"))
                })?;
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
        if matches!(self.handoff, Handoff::AwaitingResume) {
            if !FixturePrincipal::matches_visual_context(call.security_context) {
                return false;
            }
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
        if matches!(self.handoff, Handoff::Retiring)
            && node == ACTIVITY_TOKEN
            && FixturePrincipal::matches_visual_context(call.security_context)
        {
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
