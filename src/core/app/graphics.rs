//! Core composition over the Zephyr graphics subsystem (ADR 113, Z01–Z02).
//! Keeps graphics policy, backend selection, QGK pressure mapping, and session
//! supervision in Core without introducing dynamic dispatch, locks, or heap allocation.

use crate::core::contracts::graphics::{
    GraphicsBackend, GraphicsEngine, MemoryPressure, PresenterBackend,
};
use crate::platforms::memory_pressure::PressureLevel;
use crate::subsystems::zephyr::{
    DEFAULT_BUDGET, DEFAULT_RETENTION, GraphicsSession, effective_budget, retention_cli_arg,
};

/// Returns the single-source-of-truth QGK retention policy passed to host workers.
#[must_use]
pub fn zephyr_angle_arg() -> String {
    retention_cli_arg(DEFAULT_RETENTION)
}

/// Reads the persisted user-selected graphics pipeline (`Legacy` by default).
#[must_use]
pub fn configured_engine() -> GraphicsEngine {
    crate::core::app::display::graphics_engine().unwrap_or(GraphicsEngine::Legacy)
}

/// Maps the host macOS pressure level into the platform-neutral Zephyr contract.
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

/// Returns the active host presenter backend (single A/B seam for Z03).
#[must_use]
pub const fn presenter_backend() -> PresenterBackend {
    PresenterBackend::SwiftAppKit
}

/// Constructs a dormant Zephyr session sized for the supplied host pressure.
#[must_use]
pub const fn session_for_pressure(
    backend: GraphicsBackend,
    pressure: MemoryPressure,
) -> GraphicsSession {
    GraphicsSession::new(
        backend,
        presenter_backend(),
        effective_budget(DEFAULT_BUDGET, pressure),
    )
}

/// Constructs a dormant Zephyr session sized for the live host pressure.
#[must_use]
pub fn session_for_current_pressure(backend: GraphicsBackend) -> GraphicsSession {
    session_for_pressure(backend, current_pressure())
}

/// Maps a producer's initial ANGLE display probe to the session backend.
#[must_use]
pub const fn backend_for_angle_request(requested: bool) -> GraphicsBackend {
    if requested {
        GraphicsBackend::AngleMetal
    } else {
        GraphicsBackend::Software
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::contracts::graphics::{GraphicsComponent, LifecycleState, PressureAction};

    #[test]
    fn core_graphics_defaults_match_allocator_and_current_presenter() {
        assert_eq!(presenter_backend(), PresenterBackend::SwiftAppKit);
        assert_eq!(
            backend_for_angle_request(true),
            GraphicsBackend::AngleMetal
        );
        assert_eq!(backend_for_angle_request(false), GraphicsBackend::Software);
        assert_eq!(map_pressure(PressureLevel::Normal), MemoryPressure::Normal);
        assert_eq!(
            map_pressure(PressureLevel::Warning),
            MemoryPressure::Warning
        );
        assert_eq!(
            map_pressure(PressureLevel::Critical),
            MemoryPressure::Critical
        );

        let mut session =
            session_for_pressure(GraphicsBackend::AngleMetal, MemoryPressure::Warning);
        assert_eq!(session.state(), LifecycleState::Dormant);
        assert_eq!(session.descriptor().budget.max_outstanding_buffers, 256);
        assert_eq!(session.descriptor().budget.shader_cache_bytes, 16 << 20);
        session.begin_init().unwrap();
        session.activate().unwrap();
        session
            .transition_component(GraphicsComponent::ShaderCache, LifecycleState::Initializing)
            .unwrap();
        session
            .transition_component(GraphicsComponent::ShaderCache, LifecycleState::Active)
            .unwrap();
        session
            .transition_component(GraphicsComponent::ShaderCache, LifecycleState::Idle)
            .unwrap();
        assert_eq!(
            session.apply_pressure(MemoryPressure::Warning),
            PressureAction::TrimIdle { suspended: 1 }
        );
        session.mark_idle().unwrap();
        session.release().unwrap();
        assert_eq!(
            session.descriptor().budget.max_buffer_bytes,
            crate::subsystems::android::graphics_allocator::MAX_SIZE
        );
    }
}
