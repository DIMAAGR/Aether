use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    /// Place an admitted launch in the task, now or when it settles.
    pub(in super::super) fn open(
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
    pub(super) fn live(&self) -> impl Iterator<Item = (u64, &LaunchActivity)> {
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
    pub(super) fn reuse(&self, launch: &LaunchActivity) -> Result<Reuse, Refusal> {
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
        let found = live
            .enumerate()
            .find(|(_, (_, live))| class(live) == wanted);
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
    pub(in super::super) fn opened(&mut self) {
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

    pub(in super::super) fn takes_another(&self) -> bool {
        self.settled() && self.task.deferred.is_empty() && !self.closing()
    }

    /// The Activity that the one on top pauses for.
    pub(in super::super) fn arriving(&self) -> Option<u64> {
        match self.handoff {
            Handoff::Pushing { child, .. } => Some(child),
            _ => None,
        }
    }

    /// What another app asked to open in this one.
    pub(in super::super) fn own_screen_launch(
        &self,
        intent: Intent,
    ) -> Result<Box<LaunchActivity>, Refusal> {
        match self.own_destination(intent, None, self.start.uid)? {
            Destination::Private(launch, _) => Ok(launch),
            _ => Err(denied()),
        }
    }

    /// One that finishes in `onCreate` never adds a window, so there is no
    /// first frame to wait for. The one below was hidden when this one opened:
    /// it stops before it can come back.
    pub(super) fn leave_undrawn(&mut self) -> Result<(), Refusal> {
        if self.state == State::Resumed && !self.window_drawn && self.top_leaves() {
            self.stop_covered()?;
            self.settle();
        }
        Ok(())
    }

    /// Pause the top Activity so that another one covers it.
    pub(in super::super) fn visit(
        &mut self,
        launch: Box<LaunchActivity>,
        request: Option<i32>,
    ) -> Result<i32, Refusal> {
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

    pub(super) fn push_above(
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
    pub(in super::super) fn settle(&mut self) {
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
    pub(in super::super) fn lives(&self, token: Token) -> bool {
        matches!(token, Token::Node(node) if node == self.handoff.node() || self.covered(node))
    }

    /// Whether this session gave `token` to an Activity, live or gone.
    pub(super) fn issued(&self, token: u64) -> bool {
        let alone = matches!(self.handoff, Handoff::Initial | Handoff::Requested { .. });
        token == ACTIVITY_TOKEN
            || (!alone || token != NEXT)
                && ((NEXT..self.next_token).contains(&token) && (token - NEXT) % 4 == 0)
    }

    /// Whether this Activity already asked to finish.
    pub(in super::super) fn leaves(&self, token: u64) -> bool {
        let asked = |item: &Deferred| matches!(item, Deferred::Finish(t, ..) if *t == token);
        (token == self.handoff.node() && self.top_leaves())
            || self.task.finishing.contains(&token)
            || self.task.deferred.iter().any(asked)
    }

    /// Whether `token` is a live Activity under the top one.
    pub(in super::super) fn covered(&self, token: u64) -> bool {
        matches!(self.handoff, Handoff::Visiting { parent, .. } if parent == token)
            || self.ancestors.iter().any(|(live, ..)| *live == token)
    }

    /// `ActivityRecord.finishIfPossible` for one that is not on top. Its
    /// result goes to whoever opened it, which receives it when it resumes.

    pub(in super::super) fn closing(&self) -> bool {
        self.state != State::Resumed
            && (self.drain.as_ref()).is_some_and(|drain| drain.deadline.is_some())
    }

    /// The last Activity finished, and its window closes.
    pub(in super::super) fn window_leaves(&self) -> bool {
        matches!(self.task.leaving, Leaving::Closing)
            || self.window_drawn && matches!(self.state, State::Destroying | State::Destroyed)
    }

    pub(super) fn leaves_no_history(&self) -> bool {
        self.start.launch.info.flags & FLAG_NO_HISTORY != 0
    }

    pub(super) fn free_token(&self) -> Result<u64, Refusal> {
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

    /// A live Activity of this task, on top or covered.
    pub(in super::super) fn task_member(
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
    pub(in super::super) fn live_activity(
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
    pub(in super::super) fn request_orientation(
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
    pub(in super::super) fn requested_orientation(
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
    pub(in super::super) fn is_root(&self, token: u64) -> bool {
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
    pub(in super::super) fn back_pressed(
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
    pub(in super::super) fn will_be_visible(&self, token: u64) -> bool {
        token == self.handoff.node() && matches!(self.state, State::Resumed | State::Pausing)
    }

    /// Who receives the result of a live Activity, if anyone asked for it.
    pub(in super::super) fn result_caller(&self, token: u64) -> Option<&LaunchActivity> {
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
}
