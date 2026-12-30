//! Fundamentos do Aether sem I/O externo.

mod failure;
pub(crate) mod identity;
mod monitor_results;

pub use failure::FailureClass;
pub(crate) use monitor_results::MonitorResults;
