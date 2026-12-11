//! Backend Darwin.

pub(crate) mod core_foundation;
pub(crate) mod fd_events;
pub(crate) mod idle_sleep;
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
pub(crate) mod unix_rights;
pub(crate) mod unix_stream;
pub(crate) mod wait_address;
