//! Static-dispatch graphics session descriptor and current Z00-verified defaults.

use super::lifecycle::{ComponentTable, SessionLifecycle};
use crate::core::contracts::graphics::{
    GraphicsBackend, GraphicsCapabilities, GraphicsComponent, GraphicsSessionDescriptor,
    LifecycleState, MemoryPressure, PresenterBackend, PressureAction, ResourceBudget,
    RetentionPolicy, TransitionError,
};
use crate::platforms::memory_pressure::PressureLevel;

/// Verified Z00 defaults matching `graphics_allocator.rs` (512 MiB / 64 MiB / 512)
/// and `angle_display.c` (`CACHE_TOTAL = 32 MiB`).
pub const DEFAULT_BUDGET: ResourceBudget = ResourceBudget {
    session_bytes: 512 << 20,
    max_buffer_bytes: 64 << 20,
    max_outstanding_buffers: 512,
    shader_cache_bytes: 32 << 20,
};

/// Single source of truth for QGK adaptive buffer retention (`Z02`).
/// Warning idle timeout is 1500 ms (3x Android's 500 ms `Editor.Blink` timer)
/// to avoid thrashing `munmap`/`mmap` on blinking text cursors.
pub const DEFAULT_RETENTION: RetentionPolicy = RetentionPolicy {
    idle_normal_ms: 2500,
    idle_warning_ms: 1500,
    idle_critical_ms: 250,
    shrink_streak: 8,
    mapped_threshold_bytes: 64 << 10,
};

/// Maps the host macOS pressure level into the platform-neutral contract.
#[must_use]
pub const fn map_pressure(level: PressureLevel) -> MemoryPressure {
    match level {
        PressureLevel::Normal => MemoryPressure::Normal,
        PressureLevel::Warning => MemoryPressure::Warning,
        PressureLevel::Critical => MemoryPressure::Critical,
    }
}

/// Reads current host memory pressure, defaulting to `Normal` if unavailable.
#[must_use]
pub fn current_pressure() -> MemoryPressure {
    PressureLevel::current().map_or(MemoryPressure::Normal, map_pressure)
}

/// Encodes `RetentionPolicy` once at worker spawn (zero per-frame IPC).
#[must_use]
pub fn retention_cli_arg(policy: RetentionPolicy) -> String {
    format!(
        "--zephyr={},{},{},{},{}",
        policy.idle_normal_ms,
        policy.idle_warning_ms,
        policy.idle_critical_ms,
        policy.shrink_streak,
        policy.mapped_threshold_bytes
    )
}

/// Computes the effective QGK resource budget under host memory pressure.
/// `max_buffer_bytes` stays intact so a single legal 4096×4096 frame still fits.
#[must_use]
pub const fn effective_budget(base: ResourceBudget, pressure: MemoryPressure) -> ResourceBudget {
    match pressure {
        MemoryPressure::Normal => base,
        MemoryPressure::Warning => ResourceBudget {
            session_bytes: base.session_bytes,
            max_buffer_bytes: base.max_buffer_bytes,
            max_outstanding_buffers: base.max_outstanding_buffers / 2,
            shader_cache_bytes: base.shader_cache_bytes / 2,
        },
        MemoryPressure::Critical => ResourceBudget {
            session_bytes: base.session_bytes / 2,
            max_buffer_bytes: base.max_buffer_bytes,
            max_outstanding_buffers: base.max_outstanding_buffers / 4,
            shader_cache_bytes: 0,
        },
    }
}

/// Both paths share the presentation and buffer limits. Only ANGLE has a shader cache.
const fn capabilities(backend: GraphicsBackend, budget: ResourceBudget) -> GraphicsCapabilities {
    GraphicsCapabilities {
        zero_copy_host_presentation: true,
        zero_copy_gpu_readback: false,
        async_fences: false,
        vulkan: false,
        shader_cache_bytes_limit: match backend {
            GraphicsBackend::AngleMetal => budget.shader_cache_bytes,
            GraphicsBackend::Software => 0,
        },
        // A larger session budget cannot increase the verified backend ceiling.
        max_buffer_bytes: if budget.max_buffer_bytes < DEFAULT_BUDGET.max_buffer_bytes {
            budget.max_buffer_bytes
        } else {
            DEFAULT_BUDGET.max_buffer_bytes
        },
    }
}

/// Lightweight Copy handle combining descriptor, session lifecycle, and component table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphicsSession {
    descriptor: GraphicsSessionDescriptor,
    /// What the session may use without pressure. The budget in the
    /// descriptor is always derived from it, never from another reduced one.
    base: ResourceBudget,
    lifecycle: SessionLifecycle,
    components: ComponentTable,
}

impl GraphicsSession {
    #[must_use]
    pub const fn new(
        backend: GraphicsBackend,
        presenter: PresenterBackend,
        budget: ResourceBudget,
    ) -> Self {
        Self {
            descriptor: GraphicsSessionDescriptor {
                backend,
                presenter,
                capabilities: capabilities(backend, budget),
                budget,
            },
            base: budget,
            lifecycle: SessionLifecycle::new(),
            components: ComponentTable::new(),
        }
    }

    #[must_use]
    pub const fn descriptor(self) -> GraphicsSessionDescriptor {
        self.descriptor
    }

    #[must_use]
    pub const fn state(self) -> LifecycleState {
        self.lifecycle.state()
    }

    #[must_use]
    pub const fn component_state(self, component: GraphicsComponent) -> LifecycleState {
        self.components.state(component)
    }

    pub fn begin_init(&mut self) -> Result<(), TransitionError> {
        self.lifecycle.begin_init()
    }

    pub fn activate(&mut self) -> Result<(), TransitionError> {
        self.lifecycle.activate()
    }

    /// Ends the session and every component that was started. A session ends once.
    pub fn release(&mut self) -> Result<(), TransitionError> {
        self.lifecycle.release()?;
        for component in GraphicsComponent::ALL {
            // A component may have finished before its session. Neither it
            // nor a never-requested component needs another transition.
            if !matches!(
                self.component_state(component),
                LifecycleState::Dormant | LifecycleState::Released
            ) {
                self.components
                    .transition(component, LifecycleState::Released)?;
            }
        }
        Ok(())
    }

    pub fn transition_component(
        &mut self,
        component: GraphicsComponent,
        next: LifecycleState,
    ) -> Result<(), TransitionError> {
        if self.state() == LifecycleState::Released {
            return Err(TransitionError {
                from: LifecycleState::Released,
                to: next,
            });
        }
        self.components.transition(component, next)
    }

    pub fn apply_pressure(&mut self, pressure: MemoryPressure) -> PressureAction {
        self.descriptor.budget = effective_budget(self.base, pressure);
        self.descriptor.capabilities =
            capabilities(self.descriptor.backend, self.descriptor.budget);
        self.components.apply_pressure(pressure)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod reconstrucao {
        use super::*;

        #[test]
        fn capabilities_obey_both_the_session_and_the_backend() {
            for limit in [0, 1, 64 << 20, u64::MAX] {
                let budget = ResourceBudget {
                    max_buffer_bytes: limit,
                    shader_cache_bytes: 17,
                    ..DEFAULT_BUDGET
                };
                for (backend, cache) in [
                    (GraphicsBackend::Software, 0),
                    (GraphicsBackend::AngleMetal, 17),
                ] {
                    let mut session =
                        GraphicsSession::new(backend, PresenterBackend::SwiftAppKit, budget);
                    for (level, expected) in [
                        (MemoryPressure::Warning, cache / 2),
                        (MemoryPressure::Critical, 0),
                        (MemoryPressure::Normal, cache),
                    ] {
                        session.apply_pressure(level);
                        let descriptor = session.descriptor();
                        assert_eq!(
                            descriptor.capabilities,
                            capabilities(backend, descriptor.budget)
                        );
                        assert_eq!(descriptor.capabilities.shader_cache_bytes_limit, expected);
                        assert_eq!(
                            descriptor.capabilities.max_buffer_bytes,
                            limit.min(64 << 20)
                        );
                        assert!(descriptor.capabilities.zero_copy_host_presentation);
                        assert!(!descriptor.capabilities.zero_copy_gpu_readback);
                        assert!(!descriptor.capabilities.async_fences);
                        assert!(!descriptor.capabilities.vulkan);
                    }
                }
            }
        }
    }

    #[test]
    fn angle_and_software_descriptors_report_truthful_z00_capabilities() {
        let angle = GraphicsSession::new(
            GraphicsBackend::AngleMetal,
            PresenterBackend::SwiftAppKit,
            DEFAULT_BUDGET,
        );
        assert_eq!(angle.state(), LifecycleState::Dormant);
        assert!(angle.descriptor().capabilities.zero_copy_host_presentation);
        assert!(!angle.descriptor().capabilities.zero_copy_gpu_readback);
        assert!(!angle.descriptor().capabilities.async_fences);
        assert!(!angle.descriptor().capabilities.vulkan);
        assert_eq!(
            angle.descriptor().capabilities.shader_cache_bytes_limit,
            32 << 20
        );

        let sw = GraphicsSession::new(
            GraphicsBackend::Software,
            PresenterBackend::SwiftAppKit,
            DEFAULT_BUDGET,
        );
        assert_eq!(sw.descriptor().capabilities.shader_cache_bytes_limit, 0);
        assert_eq!(
            sw.component_state(GraphicsComponent::AngleProvider),
            LifecycleState::Dormant
        );
    }

    #[test]
    fn pressure_scales_budget_while_preserving_single_max_buffer() {
        let warn = effective_budget(DEFAULT_BUDGET, MemoryPressure::Warning);
        assert_eq!(warn.max_buffer_bytes, 64 << 20);
        assert_eq!(warn.max_outstanding_buffers, 256);
        assert_eq!(warn.shader_cache_bytes, 16 << 20);

        let crit = effective_budget(DEFAULT_BUDGET, MemoryPressure::Critical);
        assert_eq!(crit.max_buffer_bytes, 64 << 20);
        assert_eq!(crit.session_bytes, 256 << 20);
        assert_eq!(crit.max_outstanding_buffers, 128);
        assert_eq!(crit.shader_cache_bytes, 0);

        let mut session = GraphicsSession::new(
            GraphicsBackend::AngleMetal,
            PresenterBackend::SwiftAppKit,
            DEFAULT_BUDGET,
        );
        assert_eq!(
            session.apply_pressure(MemoryPressure::Critical),
            PressureAction::SuspendOptional { suspended: 0 }
        );
        assert_eq!(
            session.descriptor().capabilities.shader_cache_bytes_limit,
            0
        );
    }

    #[test]
    fn pressure_is_measured_from_the_budget_of_the_session() {
        let base = ResourceBudget {
            session_bytes: 96 << 20,
            max_buffer_bytes: 24 << 20,
            max_outstanding_buffers: 40,
            shader_cache_bytes: 6 << 20,
        };
        let mut session = GraphicsSession::new(
            GraphicsBackend::AngleMetal,
            PresenterBackend::SwiftAppKit,
            base,
        );
        let mut at = |pressure| {
            session.apply_pressure(pressure);
            let seen = session.descriptor();
            assert_eq!(
                seen.capabilities.shader_cache_bytes_limit,
                seen.budget.shader_cache_bytes
            );
            seen.budget
        };
        assert_eq!(at(MemoryPressure::Normal), base);
        let warning = at(MemoryPressure::Warning);
        assert_eq!(warning.max_outstanding_buffers, 20);
        assert_eq!(warning.shader_cache_bytes, 3 << 20);
        // The same level again is the same budget, not half of the half.
        assert_eq!(at(MemoryPressure::Warning), warning);
        let critical = at(MemoryPressure::Critical);
        assert_eq!(critical.session_bytes, 48 << 20);
        assert_eq!(critical.max_outstanding_buffers, 10);
        assert_eq!(critical.max_buffer_bytes, base.max_buffer_bytes);
        assert_eq!(at(MemoryPressure::Normal), base);
    }

    #[test]
    fn a_session_ends_once_with_the_components_it_started() {
        let mut session = GraphicsSession::new(
            GraphicsBackend::AngleMetal,
            PresenterBackend::SwiftAppKit,
            DEFAULT_BUDGET,
        );
        assert!(session.activate().is_err());
        session.begin_init().unwrap();
        session
            .transition_component(
                GraphicsComponent::AngleProvider,
                LifecycleState::Initializing,
            )
            .unwrap();
        session.activate().unwrap();
        session.release().unwrap();
        assert_eq!(session.state(), LifecycleState::Released);
        let state = |component| session.component_state(component);
        assert_eq!(
            state(GraphicsComponent::AngleProvider),
            LifecycleState::Released
        );
        assert_eq!(
            state(GraphicsComponent::VideoDecoder),
            LifecycleState::Dormant
        );
        let error = std::io::Error::from(session.release().unwrap_err());
        assert_eq!(
            error.to_string(),
            "graphics lifecycle: Released to Released"
        );
    }
}
