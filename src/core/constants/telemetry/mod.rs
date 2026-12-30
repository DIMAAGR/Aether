//! Orçamentos da captura. A capacidade em eventos depende do layout do contrato.

use super::units;

mod wire;
pub(crate) use wire::MAX_TRACE_BYTES;

pub(crate) const QUEUE_BYTES: usize = 4 * units::MIB as usize;
pub(crate) const RETAINED_BYTES: usize = 2 * units::MIB as usize;
pub(crate) const DEFAULT_REPORT_BYTES: u64 = 4 * units::MIB;
pub(crate) const TRACE_REPORT_BYTES: u64 = 20 * units::MIB;
pub(crate) const MAX_DURATION_SECS: u64 = 600;
