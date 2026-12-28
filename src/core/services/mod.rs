//! Concrete services shared by runtime entry points. Construction stays in
//! core/app so calling a service never starts a process or opens a UI implicitly.
pub(super) mod configuration;
#[cfg(feature = "telemetry")]
pub(crate) mod telemetry;
