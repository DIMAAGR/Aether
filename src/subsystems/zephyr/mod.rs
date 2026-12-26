//! Zephyr dynamic graphics subsystem facade (ADR 113, Z01–Z02).
//! Only modules backed by live code are created here.

#[cfg(any(test, feature = "zephyr-core"))]
pub mod compositor;
mod lifecycle;
mod runtime;

#[cfg(test)]
pub use runtime::map_pressure;
pub use runtime::{
    DEFAULT_BUDGET, DEFAULT_RETENTION, GraphicsSession, current_pressure, retention_cli_arg,
};
