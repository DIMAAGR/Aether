//! Concrete services shared by runtime entry points. Construction stays in
//! core/app so calling a service never starts a process or opens a UI implicitly.
pub(super) mod configuration;
pub(super) mod observation;
pub(super) mod supervision;
#[cfg(feature = "telemetry")]
pub(crate) mod telemetry;
