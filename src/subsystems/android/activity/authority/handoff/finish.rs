use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    pub(super) fn finish_covered(&mut self, token: u64, code: i32, data: Option<Box<Intent>>) {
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
    pub(super) fn sweep(&mut self) {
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

    pub(in super::super) fn finish_activity(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> Result<(), Refusal> {
        let Some((_, carried)) =
            (call.objects.split_first()).filter(|(first, _)| **first == request.position())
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
    pub(super) fn below(&self) -> Vec<u64> {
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
    pub(in super::super) fn finish_affinity(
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
    pub(super) fn finish_token(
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
    pub(in super::super) fn finish_paused(&mut self) -> Option<Result<(), Refusal>> {
        match self.task.leaving {
            Leaving::No => None,
            Leaving::Pausing => Some(Ok(())),
            Leaving::Closing => {
                self.task.leaving = Leaving::No;
                Some(self.destroy_last())
            }
        }
    }

    pub(in super::super) fn stop_covered(&mut self) -> Result<(), Refusal> {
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

    pub(in super::super) fn stopped(&mut self, call: &Call<'_>, r: &mut Reader<'_>) -> bool {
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

    pub(super) fn pop_activity(&mut self) -> Result<(), Refusal> {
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

    pub(in super::super) fn paused(&mut self) -> Result<(), Refusal> {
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

    pub(in super::super) fn resumed(&mut self, call: &Call<'_>, request: &mut Reader<'_>) -> bool {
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

    pub(in super::super) fn destroyed(
        &mut self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
    ) -> bool {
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
