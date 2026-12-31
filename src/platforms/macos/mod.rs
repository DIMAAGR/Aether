//! Backend Darwin.

#[cfg(feature = "alloc-profile")]
pub mod alloc_profile;
#[cfg(feature = "keystore")]
pub(crate) mod app_launcher;
// Only the Core's hosted workers compose and apply a profile. Without the
// Core, only the guest side of a grant is used.
#[cfg_attr(not(feature = "keystore"), allow(dead_code))]
pub(crate) mod confinement;
pub(crate) mod core_foundation;
pub(crate) mod directory_changes;
pub(crate) mod fd_events;
pub(crate) mod idle_sleep;
mod in_transit;
pub(crate) mod inet;
#[cfg(feature = "keystore")]
pub(crate) mod iosurface_hub;
#[cfg(feature = "keystore")]
pub(crate) mod key_wrapping;
#[cfg(feature = "keystore")]
pub(crate) mod legacy_digest;
pub(crate) mod locale;
pub mod memory;
pub(crate) mod memory_pressure;
#[cfg(feature = "zephyr-core")]
pub(crate) mod metal;
pub(crate) mod packet_stream;
pub(crate) mod power_source;
pub(crate) mod private_files;
pub(crate) mod process;
pub(crate) mod process_identity;
mod process_usage;
#[cfg(feature = "keystore")]
pub(crate) mod runtime;
#[cfg(feature = "keystore")]
pub(crate) mod session_control;
pub(crate) mod session_meeting;
pub(crate) mod signals;
pub mod stages;
mod sysctl;
pub(crate) mod table_query;
pub(crate) mod thread_pointer;
pub(crate) mod thread_policy;
#[cfg(feature = "keystore")]
pub(crate) mod trace;
pub(crate) mod tree_changes;
#[cfg(feature = "keystore")]
pub(crate) mod trust_store;
pub(crate) mod unix_rights;
pub(crate) mod unix_stream;
#[cfg(feature = "keystore")]
pub(crate) mod user_display;
pub(crate) mod wait_address;
#[cfg(feature = "zephyr-core")]
mod window;
#[cfg(feature = "rust-window")]
pub(crate) use window::shell::run as run_window;
pub(crate) mod window_actions;
