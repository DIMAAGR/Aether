//! Zephyr dynamic graphics subsystem facade (ADR 113, Z01–Z02).
//! Only modules backed by live code are created here.

mod lifecycle;
mod runtime;

pub use runtime::{DEFAULT_BUDGET, GraphicsSession, effective_budget};
