//! Nomes usados na troca de opções entre os processos do Aether.

#[cfg(feature = "counter-audit")]
mod audit;
#[cfg(feature = "counter-audit")]
pub(crate) use audit::{APP_SCRIPT, COUNTER_CLICKS, TEST_CLIENT_FAULT};

#[cfg(any(feature = "keystore", feature = "counter-audit"))]
mod session;
#[cfg(any(feature = "keystore", feature = "counter-audit"))]
pub(crate) use session::*;

pub const LAUNCHER_CONTROL: &str = "AETHER_LAUNCHER_CONTROL";
pub const LAUNCHER_PACKAGE: &str = "AETHER_LAUNCHER_PACKAGE";
pub const TEST_ARTIFACT_IO: &str = "AETHER_TEST_ARTIFACT_IO";
pub const TEST_ACTIVATION_TRACE: &str = "AETHER_TEST_ACTIVATION_TRACE";
pub(crate) const BINDER_CAPTURE: &str = "AETHER_BINDER_CAPTURE";
pub(crate) const SESSION_FLAGS: [&str; 5] = [
    "AETHER_TEST_MEDIA_JNI",
    "AETHER_TEST_NO_WALLPAPER",
    "AETHER_TEST_PREPARE_AUDIO",
    "AETHER_TEST_NO_MEDIA_METRICS",
    "AETHER_TEST_LOCAL_CODECS",
];
pub(crate) const TEST_BINDER_CAPTURE: &str = "AETHER_TEST_BINDER_CAPTURE";
pub(crate) const TEST_BINDER_COUNT: &str = "AETHER_TEST_BINDER_COUNT";
pub(crate) const TEST_FIRST_USE: &str = "AETHER_TEST_FIRST_USE";
