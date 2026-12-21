//! Backend Darwin.

// Only the Core's hosted workers compose and apply a profile.
#[cfg(feature = "keystore")]
pub(crate) mod confinement;
pub(crate) mod core_foundation;
pub(crate) mod fd_events;
pub(crate) mod idle_sleep;
#[cfg(feature = "keystore")]
pub(crate) mod key_wrapping;
#[cfg(feature = "keystore")]
pub(crate) mod legacy_digest;
pub mod memory;
pub(crate) mod memory_pressure;
pub(crate) mod packet_stream;
pub(crate) mod power_source;
pub(crate) mod private_files;
pub(crate) mod process;
pub(crate) mod process_identity;
pub(crate) mod signals;
pub(crate) mod thread_pointer;
pub(crate) mod thread_policy;
#[cfg(feature = "keystore")]
pub(crate) mod trace;
pub(crate) mod unix_rights;
pub(crate) mod unix_stream;
pub(crate) mod wait_address;
pub(crate) mod window_actions;
