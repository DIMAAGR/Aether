pub(crate) mod activity;
pub(crate) mod completion;
pub(super) mod diagnostic_event;
#[cfg(feature = "keystore")]
pub(super) mod gate_snapshot;
pub mod graphics;
pub(crate) mod install_receipt;
#[cfg(feature = "keystore")]
pub(super) mod launch;
pub(crate) mod presentation;
pub(crate) mod profile_storage;
pub(super) mod supervision;
#[cfg(feature = "telemetry")]
pub(crate) mod telemetry;

// Chave do canal de observação de ativação, inclusive sem a coleta de telemetria.
pub(crate) fn activation_trace_key() -> &'static std::ffi::OsStr {
    std::ffi::OsStr::new(crate::core::constants::environment::TEST_ACTIVATION_TRACE)
}

pub(crate) mod bytes;
pub(crate) mod guest_files;
