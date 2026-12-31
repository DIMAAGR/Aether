//! Checked, nonnegative timestamps independent of the clock source.
use crate::core::constants::units::NANOS_PER_SECOND;
use std::io;

/// Discard sub-millisecond precision only after validating the nanosecond field.
pub(crate) fn clock_millis(seconds: i64, nanos: i64) -> io::Result<i64> {
    if seconds < 0 || !(0..NANOS_PER_SECOND as i64).contains(&nanos) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    seconds
        .checked_mul(1000)
        .and_then(|s| s.checked_add(nanos / 1_000_000))
        .ok_or(io::ErrorKind::InvalidData.into())
}
