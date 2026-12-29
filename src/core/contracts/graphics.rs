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

/// User-selectable graphics pipeline mode (A/B seam shared by CLI and Settings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsEngine {
    /// Existing ANGLE Metal pbuffer + Swift presenter baseline.
    Legacy,
    /// Zephyr QGK pipeline with active buffer reclamation (incremental Z02–Z08).
    Zephyr,
}

impl GraphicsEngine {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Legacy => "legacy",
            Self::Zephyr => "zephyr",
        }
    }

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        // The CLI and stored setting share Unicode padding and ASCII names.
        let raw = raw.trim();
        if raw.eq_ignore_ascii_case(Self::Legacy.as_str()) {
            Some(Self::Legacy)
        } else if raw.eq_ignore_ascii_case(Self::Zephyr.as_str()) {
            Some(Self::Zephyr)
        } else {
            None
        }
    }
}

/// Host presentation implementation consuming frames from SurfaceFlinger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresenterBackend {
    /// Existing AppKit + Metal presenter (`src/platforms/macos/android_window.swift`).
    SwiftAppKit,
    /// The one in Rust, a mode of this executable. It draws nothing yet.
    RustAppKit,
}

/// Independent QGK-aligned lifecycle states for graphics components (Z02-ready).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleState {
    Dormant = 0,
    Initializing = 1,
    Active = 2,
    Idle = 3,
    Suspended = 4,
    Released = 5,
}

impl LifecycleState {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Dormant),
            1 => Some(Self::Initializing),
            2 => Some(Self::Active),
            3 => Some(Self::Idle),
            4 => Some(Self::Suspended),
            5 => Some(Self::Released),
            _ => None,
        }
    }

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

/// Platform-independent memory pressure signal consumed by Zephyr QGK policies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryPressure {
    Normal,
    Warning,
    Critical,
}

/// Concrete graphics subsystems tracked independently by the QGK lifecycle table.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsComponent {
    MetalDevice = 0,
    AngleProvider = 1,
    ShaderCache = 2,
    Compositor = 3,
    Presenter = 4,
    BufferPool = 5,
    VideoDecoder = 6,
    Diagnostics = 7,
}

impl GraphicsComponent {
    pub const COUNT: usize = 8;
    pub const ALL: [Self; Self::COUNT] = [
        Self::MetalDevice,
        Self::AngleProvider,
        Self::ShaderCache,
        Self::Compositor,
        Self::Presenter,
        Self::BufferPool,
        Self::VideoDecoder,
        Self::Diagnostics,
    ];

    /// Optional components may be suspended first under `Warning` pressure when idle.
    #[must_use]
    pub const fn is_optional_under_warning(self) -> bool {
        matches!(
            self,
            Self::ShaderCache | Self::BufferPool | Self::VideoDecoder | Self::Diagnostics
        )
    }
}

/// Action selected when applying host memory pressure to idle graphics state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressureAction {
    Keep,
    TrimIdle { suspended: usize },
    SuspendOptional { suspended: usize },
}

/// Canonical QGK buffer-retention policy (single source of truth shared with
/// host workers like `angle_display` once at spawn — zero per-frame IPC).
/// `idle_warning_ms` is deliberately set to 1500 ms so it never resonates with
/// Android's 500 ms `Editor.Blink` cursor timer (`Z02`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetentionPolicy {
    pub idle_normal_ms: u32,
    pub idle_warning_ms: u32,
    pub idle_critical_ms: u32,
    pub shrink_streak: u32,
    pub mapped_threshold_bytes: usize,
}

impl RetentionPolicy {
    #[must_use]
    pub const fn idle_ms_for(self, pressure: MemoryPressure) -> u32 {
        match pressure {
            MemoryPressure::Normal => self.idle_normal_ms,
            MemoryPressure::Warning => self.idle_warning_ms,
            MemoryPressure::Critical => self.idle_critical_ms,
        }
    }
}

/// Returned when a lifecycle transition violates the QGK state graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransitionError {
    pub from: LifecycleState,
    pub to: LifecycleState,
}

impl From<TransitionError> for std::io::Error {
    fn from(TransitionError { from, to }: TransitionError) -> Self {
        Self::other(format!("graphics lifecycle: {from:?} to {to:?}"))
    }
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
