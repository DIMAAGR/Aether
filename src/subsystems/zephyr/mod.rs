//! Zephyr dynamic graphics subsystem facade (ADR 113, Z01).
//! Only modules backed by live code are created here.

mod lifecycle;
mod runtime;

pub use lifecycle::SessionLifecycle;
pub use runtime::{DEFAULT_BUDGET, GraphicsSession, angle_metal_capabilities, software_capabilities};
