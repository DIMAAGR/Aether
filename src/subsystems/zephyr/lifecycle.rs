//! Zero-allocation QGK-aligned lifecycle state machine for graphics components.

use crate::core::contracts::graphics::{
    GraphicsComponent, LifecycleState, MemoryPressure, PressureAction, TransitionError,
};
use std::sync::atomic::{AtomicU8, Ordering};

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

/// Fixed-size stack table tracking every graphics component independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentTable {
    states: [SessionLifecycle; GraphicsComponent::COUNT],
}

impl Default for ComponentTable {
    fn default() -> Self {
        Self::new()
    }
}

impl ComponentTable {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            states: [SessionLifecycle::new(); GraphicsComponent::COUNT],
        }
    }

    #[must_use]
    pub const fn state(self, component: GraphicsComponent) -> LifecycleState {
        self.states[component as usize].state()
    }

    pub fn transition(
        &mut self,
        component: GraphicsComponent,
        next: LifecycleState,
    ) -> Result<(), TransitionError> {
        self.states[component as usize].transition_to(next)
    }

    /// Suspends only idle components eligible under the host pressure level.
    /// Active GPU-bound components are never destroyed by pressure trimming.
    pub fn apply_pressure(&mut self, pressure: MemoryPressure) -> PressureAction {
        match pressure {
            MemoryPressure::Normal => PressureAction::Keep,
            MemoryPressure::Warning => {
                let mut suspended = 0;
                for component in GraphicsComponent::ALL {
                    if component.is_optional_under_warning()
                        && self.state(component) == LifecycleState::Idle
                        && self
                            .states[component as usize]
                            .suspend()
                            .is_ok()
                    {
                        suspended += 1;
                    }
                }
                PressureAction::TrimIdle { suspended }
            }
            MemoryPressure::Critical => {
                let mut suspended = 0;
                for component in GraphicsComponent::ALL {
                    if component != GraphicsComponent::Presenter
                        && self.state(component) == LifecycleState::Idle
                        && self
                            .states[component as usize]
                            .suspend()
                            .is_ok()
                    {
                        suspended += 1;
                    }
                }
                PressureAction::SuspendOptional { suspended }
            }
        }
    }
}

/// Lock-free single-byte gate preventing duplicate concurrent initialization.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug)]
pub struct InitGate {
    state: AtomicU8,
}

impl Default for InitGate {
    fn default() -> Self {
        Self::new()
    }
}

impl InitGate {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: AtomicU8::new(LifecycleState::Dormant as u8),
        }
    }

    /// Claims ownership of initialization (`Ok(true)` for exactly one caller).
    /// Returns `Ok(false)` when already initializing/active/idle/suspended, and
    /// `Err` if the component has already been released.
    pub fn try_begin_init(&self) -> Result<bool, TransitionError> {
        let current = LifecycleState::from_u8(self.state.load(Ordering::Acquire))
            .unwrap_or(LifecycleState::Released);
        if current == LifecycleState::Released {
            return Err(TransitionError {
                from: LifecycleState::Released,
                to: LifecycleState::Initializing,
            });
        }
        if current != LifecycleState::Dormant {
            return Ok(false);
        }
        match self.state.compare_exchange(
            LifecycleState::Dormant as u8,
            LifecycleState::Initializing as u8,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => Ok(true),
            Err(observed) => {
                let observed =
                    LifecycleState::from_u8(observed).unwrap_or(LifecycleState::Released);
                if observed == LifecycleState::Released {
                    Err(TransitionError {
                        from: LifecycleState::Released,
                        to: LifecycleState::Initializing,
                    })
                } else {
                    Ok(false)
                }
            }
        }
    }

    pub fn finish_init(&self, succeeded: bool) -> Result<(), TransitionError> {
        let target = if succeeded {
            LifecycleState::Active
        } else {
            LifecycleState::Dormant
        };
        // A concurrent release is terminal. A separate load and store
        // would let a late completion resurrect the component.
        self.state
            .compare_exchange(
                LifecycleState::Initializing as u8,
                target as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map(|_| ())
            .map_err(|observed| TransitionError {
                from: LifecycleState::from_u8(observed).unwrap_or(LifecycleState::Released),
                to: target,
            })
    }

    pub fn release(&self) {
        self.state
            .store(LifecycleState::Released as u8, Ordering::Release);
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

    #[test]
    fn pressure_suspends_only_eligible_idle_components_never_active_gpu_work() {
        let mut table = ComponentTable::new();
        for c in [
            GraphicsComponent::AngleProvider,
            GraphicsComponent::ShaderCache,
            GraphicsComponent::BufferPool,
            GraphicsComponent::Presenter,
            GraphicsComponent::VideoDecoder,
        ] {
            table.transition(c, LifecycleState::Initializing).unwrap();
            table.transition(c, LifecycleState::Active).unwrap();
        }
        // Only ShaderCache, AngleProvider, and Presenter become idle; VideoDecoder stays active.
        for c in [
            GraphicsComponent::ShaderCache,
            GraphicsComponent::AngleProvider,
            GraphicsComponent::Presenter,
        ] {
            table.transition(c, LifecycleState::Idle).unwrap();
        }

        assert_eq!(table.apply_pressure(MemoryPressure::Normal), PressureAction::Keep);
        assert_eq!(
            table.apply_pressure(MemoryPressure::Warning),
            PressureAction::TrimIdle { suspended: 1 }
        );
        assert_eq!(table.state(GraphicsComponent::ShaderCache), LifecycleState::Suspended);
        assert_eq!(table.state(GraphicsComponent::AngleProvider), LifecycleState::Idle);
        assert_eq!(table.state(GraphicsComponent::VideoDecoder), LifecycleState::Active);

        assert_eq!(
            table.apply_pressure(MemoryPressure::Critical),
            PressureAction::SuspendOptional { suspended: 1 }
        );
        assert_eq!(table.state(GraphicsComponent::AngleProvider), LifecycleState::Suspended);
        // Active work and Presenter are never torn down by pressure trimming.
        assert_eq!(table.state(GraphicsComponent::VideoDecoder), LifecycleState::Active);
        assert_eq!(table.state(GraphicsComponent::Presenter), LifecycleState::Idle);
    }

    #[test]
    fn init_gate_prevents_duplicate_initialization_and_rejects_released() {
        let gate = InitGate::new();
        assert!(gate.try_begin_init().unwrap());
        assert!(!gate.try_begin_init().unwrap());
        gate.finish_init(false).unwrap();
        assert!(gate.try_begin_init().unwrap());
        gate.finish_init(true).unwrap();
        assert!(!gate.try_begin_init().unwrap());
        gate.release();
        assert!(gate.try_begin_init().is_err());
    }
}
