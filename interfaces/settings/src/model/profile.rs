//! The app page owns this observation. Only an explicit action crosses
//! the worker channel, and the Core remains the authority on eligibility.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileAction {
    Status,
    Aggregate,
    Detailed,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileState {
    Off,
    Aggregate,
    Detailed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileRequest {
    id: u64,
    pub package: String,
    pub action: ProfileAction,
}

/// A single app page owns the observation. Returning to the same package
/// after a refresh must never revive an earlier worker reply.
#[derive(Default)]
pub struct ProfilePanel {
    serial: u64,
    pending: Option<ProfileRequest>,
    observed: Option<Result<ProfileState, ()>>,
}

impl ProfilePanel {
    pub fn invalidate(&mut self) {
        self.pending = None;
        self.observed = None;
    }

    pub fn permits(&self, action: ProfileAction) -> bool {
        if self.pending.is_some() {
            return false;
        }
        match (action, self.observed) {
            (ProfileAction::Status, _) => true,
            (ProfileAction::Aggregate, Some(Ok(state))) => state != ProfileState::Aggregate,
            (ProfileAction::Detailed, Some(Ok(state))) => state != ProfileState::Detailed,
            (ProfileAction::Cancel, Some(Ok(state))) => state != ProfileState::Off,
            _ => false,
        }
    }

    pub fn begin(&mut self, package: &str, action: ProfileAction) -> Option<ProfileRequest> {
        if !self.permits(action) {
            return None;
        }
        self.serial = self.serial.checked_add(1)?;
        let request = ProfileRequest {
            id: self.serial,
            package: package.to_owned(),
            action,
        };
        self.pending = Some(request.clone());
        Some(request)
    }

    pub fn finish(&mut self, request: &ProfileRequest, result: Result<ProfileState, ()>) -> bool {
        if self.pending.as_ref() != Some(request) {
            return false;
        }
        self.pending = None;
        self.observed = Some(result);
        true
    }

    pub fn description(&self) -> &'static str {
        if self.pending.is_some() {
            return "Waiting for Aether…";
        }
        match self.observed {
            None => "Check whether the next launch will be profiled.",
            Some(Err(())) => {
                "Status unavailable. This command may be unsupported or refused. Check again before making changes."
            }
            Some(Ok(ProfileState::Off)) => "Last checked: Off",
            Some(Ok(ProfileState::Aggregate)) => "Last checked: Aggregate",
            Some(Ok(ProfileState::Detailed)) => "Last checked: Detailed",
        }
    }
}
