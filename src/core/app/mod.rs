//! Coordenação do processo que executa o código convidado.

#[cfg(feature = "keystore")]
pub mod activity;
#[cfg(feature = "keystore")]
pub mod admission_check;
mod apk_input;
pub mod display;
pub mod doctor;
pub mod graphics;
pub(crate) mod installed_app;
#[cfg(feature = "keystore")]
pub mod policy;
pub mod probe;
#[cfg(feature = "telemetry")]
pub(crate) mod profile;
pub mod supervisor;
pub(crate) mod worker;
