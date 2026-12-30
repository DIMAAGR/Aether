//! Unidades de tamanho e tempo.

mod bytes;

pub use bytes::MIB;
pub(crate) use bytes::{GIB, KIB};

/// Gigabyte decimal usado nas capacidades de armazenamento.
pub(crate) const GB: u64 = 1_000_000_000;

pub(crate) const NANOS_PER_SECOND: u64 = 1_000_000_000;
