//! Installation-private names shared by the reservation, report writer and
//! installer. Updates must retire both files even in builds without telemetry.
//! The lock belongs to the directory, not to any one generation.
pub(crate) const REQUEST_NAME: &std::ffi::CStr = c"profile.once";
pub(crate) const REPORT: &[u8] = b"profile-last.json";
