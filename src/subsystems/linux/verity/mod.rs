//! Persistent authority for the subset of fs-verity used by Android VerityUtils.
//! Only the trusted compositor can supply the two directory capabilities.
mod digest;
mod store;
pub use store::IntegrityEnvironment;
