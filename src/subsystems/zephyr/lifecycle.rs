//! Zero-allocation QGK-aligned lifecycle state machine for graphics components.

use crate::core::contracts::graphics::{LifecycleState, TransitionError};

/// Tracks one component's lifecycle without locks or heap allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionLifecycle {
    state: LifecycleState,
}

impl Default for SessionLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionLifecycle {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: LifecycleState::Dormant,
        }
    }

    #[must_use]
    pub const fn state(self) -> LifecycleState {
        self.state
    }

    pub fn transition_to(&mut self, next: LifecycleState) -> Result<(), TransitionError> {
        if !self.state.can_transition_to(next) {
            return Err(TransitionError {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        Ok(())
    }

    pub fn begin_init(&mut self) -> Result<(), TransitionError> {
        self.transition_to(LifecycleState::Initializing)
    }

    pub fn activate(&mut self) -> Result<(), TransitionError> {
        self.transition_to(LifecycleState::Active)
    }

    pub fn mark_idle(&mut self) -> Result<(), TransitionError> {
        self.transition_to(LifecycleState::Idle)
    }

    pub fn suspend(&mut self) -> Result<(), TransitionError> {
        self.transition_to(LifecycleState::Suspended)
    }

    pub fn release(&mut self) -> Result<(), TransitionError> {
        self.transition_to(LifecycleState::Released)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_qgk_lifecycle_and_rejects_illegal_jumps() {
        let mut lc = SessionLifecycle::new();
        assert_eq!(lc.state(), LifecycleState::Dormant);
        assert!(lc.activate().is_err());
        assert!(lc.mark_idle().is_err());
        assert!(lc.suspend().is_err());

        lc.begin_init().unwrap();
        lc.activate().unwrap();
        lc.mark_idle().unwrap();
        lc.suspend().unwrap();
        lc.activate().unwrap();
        lc.release().unwrap();

        assert_eq!(lc.state(), LifecycleState::Released);
        assert!(lc.begin_init().is_err());
        assert!(lc.activate().is_err());
        assert!(lc.release().is_err());
    }

    #[test]
    fn failed_init_can_return_to_dormant() {
        let mut lc = SessionLifecycle::new();
        lc.begin_init().unwrap();
        lc.transition_to(LifecycleState::Dormant).unwrap();
        assert_eq!(lc.state(), LifecycleState::Dormant);
    }
}
