use super::*;

impl<A: App> ActivityAuthority<'_, A> {
    /// Whether the next Activity took the place of one that has no window.
    pub(super) fn replace_without_window(&mut self) -> Result<bool, Refusal> {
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
    pub(super) fn transfer(
        &mut self,
        change: WindowChange,
        old: u64,
        new: u64,
    ) -> Result<bool, Refusal> {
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
    pub(super) fn next_takes_over(&mut self) -> Result<bool, Refusal> {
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

    pub(super) fn push_activity(&mut self) -> Result<(), Refusal> {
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
        let change = if bare { WindowChange::Replace } else { push };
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
    pub(in super::super) fn close_if_asked(&mut self) {
        if self.task.close
            && self.state == State::Resumed
            && !self.in_between()
            && self.finish().is_err()
        {
            self.state = State::Lost;
        }
    }

    /// Two Activities change places and neither can be closed alone.
    pub(in super::super) fn in_between(&self) -> bool {
        matches!(
            self.handoff,
            Handoff::Restoring { .. } | Handoff::AwaitingResume | Handoff::Retiring
        )
    }

    /// The compositor put the paused Activity on screen, so the one it
    /// opened can cover it. A frame queued meanwhile refuses the change and
    /// the compositor reports again when the window settles.
    pub(in super::super) fn cover(&mut self) -> Result<(), Refusal> {
        if self.state != State::Pausing || !self.window_presented {
            return Ok(());
        }
        self.cover_now()
    }

    pub(super) fn cover_now(&mut self) -> Result<(), Refusal> {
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
        let change = self
            .app
            .change_activity(push, self.window.as_ref(), ACTIVITY_TOKEN, child);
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
}
