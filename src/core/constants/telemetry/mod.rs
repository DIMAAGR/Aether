//! Orçamentos da captura. A capacidade em eventos depende do layout do contrato.

use super::units;
use std::time::Duration;

mod wire;
pub(crate) use wire::MAX_TRACE_BYTES;

pub(crate) const QUEUE_BYTES: usize = 4 * units::MIB as usize;
pub(crate) const RETAINED_BYTES: usize = 2 * units::MIB as usize;
pub(crate) const DEFAULT_REPORT_BYTES: usize = 4 * units::MIB as usize;
pub(crate) const TRACE_REPORT_BYTES: usize = 20 * units::MIB as usize;
pub(crate) const MAX_DURATION: Duration = Duration::from_secs(600);
