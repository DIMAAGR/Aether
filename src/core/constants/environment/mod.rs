//! Nomes usados na troca de opções entre os processos do Aether.

#[cfg(feature = "counter-audit")]
mod audit;
#[cfg(feature = "counter-audit")]
pub(crate) use audit::{APP_SCRIPT, COUNTER_CLICKS, TEST_CLIENT_FAULT};

#[cfg(any(feature = "keystore", feature = "counter-audit"))]
mod session;
#[cfg(any(feature = "keystore", feature = "counter-audit"))]
pub(crate) use session::*;

pub(crate) const TEST_ACTIVATION_TRACE: &str = "AETHER_TEST_ACTIVATION_TRACE";
pub(crate) const TEST_BINDER_CAPTURE: &str = "AETHER_TEST_BINDER_CAPTURE";
pub(crate) const TEST_BINDER_COUNT: &str = "AETHER_TEST_BINDER_COUNT";
pub(crate) const TEST_FIRST_USE: &str = "AETHER_TEST_FIRST_USE";
