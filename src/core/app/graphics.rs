//! Core composition over the Zephyr graphics subsystem (ADR 113, Z01).
//! Keeps graphics policy, backend selection, and session supervision in Core
//! without introducing dynamic dispatch, locks, or heap allocation.

use crate::core::contracts::graphics::{GraphicsBackend, PresenterBackend};
use crate::subsystems::zephyr::{DEFAULT_BUDGET, GraphicsSession};

/// Returns the active host presenter backend (single A/B seam for Z03).
#[must_use]
pub const fn presenter_backend() -> PresenterBackend {
    PresenterBackend::SwiftAppKit
}

/// Constructs a dormant Zephyr session wrapping the existing production path.
#[must_use]
pub const fn session_for_backend(backend: GraphicsBackend) -> GraphicsSession {
    GraphicsSession::new(backend, presenter_backend(), DEFAULT_BUDGET)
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
    use crate::core::contracts::graphics::LifecycleState;

    #[test]
    fn core_graphics_defaults_match_allocator_and_current_presenter() {
        assert_eq!(presenter_backend(), PresenterBackend::SwiftAppKit);
        assert_eq!(
            backend_for_angle_request(true),
            GraphicsBackend::AngleMetal
        );
        assert_eq!(backend_for_angle_request(false), GraphicsBackend::Software);

        let mut session = session_for_backend(GraphicsBackend::AngleMetal);
        assert_eq!(session.state(), LifecycleState::Dormant);
        session.begin_init().unwrap();
        session.activate().unwrap();
        session.release().unwrap();
        assert_eq!(
            session.descriptor().budget.max_buffer_bytes,
            crate::subsystems::android::graphics_allocator::MAX_SIZE
        );
    }
}
