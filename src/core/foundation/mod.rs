//! Fundamentos do Aether sem I/O externo.

mod failure;
pub(crate) mod identity;
pub(crate) mod synchronization;
pub(crate) mod time;

pub use failure::FailureClass;
