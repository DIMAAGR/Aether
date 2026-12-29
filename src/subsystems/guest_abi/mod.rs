//! The ABI shared by the Android authorities and the Linux syscall adapters.
//!
//! Keeping this module independent of either consumer lets Binder allocate its
//! receive arena and LMKD interpret thresholds without importing a dispatcher.
//! The host can have a different mapping granularity.

pub(crate) mod errno;
pub(crate) mod iovec;
pub(crate) mod network;

/// Bytes per guest page, also advertised to Bionic through AT_PAGESZ.
/// This is a property of the supported guest profile, not a host query.
pub const PAGE_SIZE: usize = 16 * 1024;
