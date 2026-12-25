//! Static-dispatch graphics session descriptor and current Z00-verified defaults.

use super::lifecycle::SessionLifecycle;
use crate::core::contracts::graphics::{
    GraphicsBackend, GraphicsCapabilities, GraphicsSessionDescriptor, LifecycleState,
    PresenterBackend, ResourceBudget, TransitionError,
};

/// Verified Z00 defaults matching `graphics_allocator.rs` (512 MiB / 64 MiB / 512)
/// and `angle_display.c` (`CACHE_TOTAL = 32 MiB`).
pub const DEFAULT_BUDGET: ResourceBudget = ResourceBudget {
    session_bytes: 512 << 20,
    max_buffer_bytes: 64 << 20,
    max_outstanding_buffers: 512,
    shader_cache_bytes: 32 << 20,
};

/// Verified Z00 capabilities for the current ANGLE Metal pbuffer + Swift presenter path.
#[must_use]
pub const fn angle_metal_capabilities() -> GraphicsCapabilities {
    GraphicsCapabilities {
        zero_copy_host_presentation: true,
        zero_copy_gpu_readback: false,
        async_fences: false,
        vulkan: false,
        shader_cache_bytes_limit: DEFAULT_BUDGET.shader_cache_bytes,
        max_buffer_bytes: DEFAULT_BUDGET.max_buffer_bytes,
    }
}

/// Verified capabilities when no ANGLE/GPU context is requested by the producer.
#[must_use]
pub const fn software_capabilities() -> GraphicsCapabilities {
    GraphicsCapabilities {
        zero_copy_host_presentation: true,
        zero_copy_gpu_readback: false,
        async_fences: false,
        vulkan: false,
        shader_cache_bytes_limit: 0,
        max_buffer_bytes: DEFAULT_BUDGET.max_buffer_bytes,
    }
}

/// Lightweight Copy handle combining immutable descriptor and lifecycle state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphicsSession {
    descriptor: GraphicsSessionDescriptor,
    lifecycle: SessionLifecycle,
}

impl GraphicsSession {
    #[must_use]
    pub const fn new(
        backend: GraphicsBackend,
        presenter: PresenterBackend,
        budget: ResourceBudget,
    ) -> Self {
        let capabilities = match backend {
            GraphicsBackend::AngleMetal => angle_metal_capabilities(),
            GraphicsBackend::Software => software_capabilities(),
        };
        Self {
            descriptor: GraphicsSessionDescriptor {
                backend,
                presenter,
                capabilities,
                budget,
            },
            lifecycle: SessionLifecycle::new(),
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

    pub fn begin_init(&mut self) -> Result<(), TransitionError> {
        self.lifecycle.begin_init()
    }

    pub fn activate(&mut self) -> Result<(), TransitionError> {
        self.lifecycle.activate()
    }

    pub fn return_dormant(&mut self) -> Result<(), TransitionError> {
        self.lifecycle.transition_to(LifecycleState::Dormant)
    }

    pub fn release(&mut self) -> Result<(), TransitionError> {
        self.lifecycle.release()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
