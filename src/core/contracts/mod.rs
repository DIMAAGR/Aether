pub(super) mod diagnostic_event;
pub mod graphics;
pub(crate) mod profile_storage;
pub(super) mod supervision;
#[cfg(feature = "telemetry")]
pub(crate) mod telemetry;

// Chave do canal de observação de ativação, inclusive sem a coleta de telemetria.
pub(crate) use crate::core::constants::environment::TEST_ACTIVATION_TRACE;
