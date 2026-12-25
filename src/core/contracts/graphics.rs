//! Minimal graphics contracts separating producers, Core policy, and Zephyr.
//! Static enums and Copy value types keep the hot rendering path lock- and
//! allocation-free (ADR 113).

/// Active rendering backend serving a graphical session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsBackend {
    /// Guest draws through `angle_display` (ANGLE Metal) over the Unix socket.
    AngleMetal,
    /// No GPU backend requested (software Canvas or headless service).
    Software,
}

/// Host presentation implementation consuming frames from SurfaceFlinger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresenterBackend {
    /// Existing AppKit + Metal presenter (`src/platforms/macos/android_window.swift`).
    SwiftAppKit,
}

/// Independent QGK-aligned lifecycle states for graphics components (Z02-ready).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleState {
    Dormant,
    Initializing,
    Active,
    Idle,
    Suspended,
    Released,
}

impl LifecycleState {
    /// Validates legal forward and suspension transitions without side effects.
    #[must_use]
    pub const fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Dormant, Self::Initializing | Self::Released)
                | (
                    Self::Initializing,
                    Self::Active | Self::Dormant | Self::Released
                )
                | (Self::Active, Self::Idle | Self::Suspended | Self::Released)
                | (Self::Idle, Self::Active | Self::Suspended | Self::Released)
                | (Self::Suspended, Self::Active | Self::Released)
        )
    }
}

/// Returned when a lifecycle transition violates the QGK state graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransitionError {
    pub from: LifecycleState,
    pub to: LifecycleState,
}

/// Verified capabilities of the active graphics path (never aspirational).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphicsCapabilities {
    pub zero_copy_host_presentation: bool,
    pub zero_copy_gpu_readback: bool,
    pub async_fences: bool,
    pub vulkan: bool,
    pub shader_cache_bytes_limit: u64,
    pub max_buffer_bytes: u64,
}

/// Explicit per-session resource budget shared with Core/QGK policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceBudget {
    pub session_bytes: u64,
    pub max_buffer_bytes: u64,
    pub max_outstanding_buffers: usize,
    pub shader_cache_bytes: u64,
}

/// Immutable value describing one graphics session configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphicsSessionDescriptor {
    pub backend: GraphicsBackend,
    pub presenter: PresenterBackend,
    pub capabilities: GraphicsCapabilities,
    pub budget: ResourceBudget,
}
