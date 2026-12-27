//! Core composition over the Zephyr graphics subsystem (ADR 113, Z01–Z02).
//! Keeps graphics policy, backend selection, QGK pressure mapping, and session
//! supervision in Core without introducing dynamic dispatch, locks, or heap allocation.

use crate::core::contracts::graphics::{
    GraphicsBackend, GraphicsEngine, MemoryPressure, PresenterBackend,
};
use crate::subsystems::zephyr::{
    DEFAULT_BUDGET, DEFAULT_RETENTION, GraphicsSession, current_pressure, retention_cli_arg,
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

/// The window of a session (AET-211). Whoever names one gets that one or an
/// error, never the other.
///
/// # Errors
/// A name that is not `swift` or `rust`, or `rust` in a build without it.
pub fn presenter_backend() -> std::io::Result<PresenterBackend> {
    chosen_presenter(std::env::var_os("AETHER_PRESENTER").as_deref())
}

fn chosen_presenter(name: Option<&std::ffi::OsStr>) -> std::io::Result<PresenterBackend> {
    let refused = |kind, text| Err(std::io::Error::new(kind, text));
    match name.map(std::ffi::OsStr::to_str) {
        None | Some(Some("swift")) => Ok(PresenterBackend::SwiftAppKit),
        Some(Some("rust")) if cfg!(feature = "rust-window") => Ok(PresenterBackend::RustAppKit),
        Some(Some("rust")) => refused(
            std::io::ErrorKind::Unsupported,
            "este Aether foi compilado sem a janela em Rust",
        ),
        _ => refused(
            std::io::ErrorKind::InvalidInput,
            "AETHER_PRESENTER aceita swift ou rust",
        ),
    }
}

/// Constructs a dormant Zephyr session sized for the supplied host pressure.
#[must_use]
pub fn session_for_pressure(backend: GraphicsBackend, pressure: MemoryPressure) -> GraphicsSession {
    // A refused choice stops the session when its window starts.
    let presenter = presenter_backend().unwrap_or(PresenterBackend::SwiftAppKit);
    let mut session = GraphicsSession::new(backend, presenter, DEFAULT_BUDGET);
    session.apply_pressure(pressure);
    session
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
    use crate::platforms::memory_pressure::PressureLevel;
    use crate::subsystems::zephyr::map_pressure;

    #[test]
    fn core_graphics_defaults_match_allocator_and_current_presenter() {
        let chosen = |name: Option<&str>| chosen_presenter(name.map(std::ffi::OsStr::new));
        for swift in [None, Some("swift")] {
            assert_eq!(chosen(swift).unwrap(), PresenterBackend::SwiftAppKit);
        }
        assert_eq!(
            chosen(Some("rust")).ok(),
            cfg!(feature = "rust-window").then_some(PresenterBackend::RustAppKit)
        );
        for unknown in ["", "Rust", "swift "] {
            assert!(chosen(Some(unknown)).is_err(), "{unknown:?}");
        }
        assert_eq!(backend_for_angle_request(true), GraphicsBackend::AngleMetal);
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
        session.release().unwrap();
        assert_eq!(
            session.descriptor().budget.max_buffer_bytes,
            crate::subsystems::android::graphics_allocator::MAX_SIZE
        );
    }
}
