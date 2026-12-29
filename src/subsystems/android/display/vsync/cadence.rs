//! Fractional boundaries and the two projections of the same logical pulse.
use super::{Clock, ErrorKind, NANOS_PER_SECOND, Refresh, clock_time, io};

impl Refresh {
    pub(super) fn phase(self, now: u64) -> u64 {
        let second = u128::from(self.seconds) * u128::from(NANOS_PER_SECOND);
        (u128::from(now) * u128::from(self.frames) / second) as u64
    }

    pub(super) fn deadline(self, index: u64) -> u64 {
        let second = u128::from(self.seconds) * u128::from(NANOS_PER_SECOND);
        (u128::from(index) * second).div_ceil(u128::from(self.frames)) as u64
    }

    /// In nanoseconds, rounded up.
    pub(in super::super) const fn period(self) -> i64 {
        (self.seconds as u64 * NANOS_PER_SECOND).div_ceil(self.frames as u64) as i64
    }

    pub(in super::super) fn hz(self) -> f32 {
        (f64::from(self.frames) / f64::from(self.seconds)) as f32
    }
}

// Android 15 SurfaceFlinger::calculateMaxAcquiredBufferCount. Our only
// timeline gives the application until the next pulse and schedules no
// separate scanout stage. The platform minimum is one acquired buffer.
pub(in super::super) fn max_acquired_buffers(refresh: Refresh) -> i32 {
    let period = refresh.period() as u64;
    let app_budget = period;
    let compositor_budget = 0;
    acquired_limit(period, app_budget + compositor_budget)
}

pub(super) fn acquired_limit(period: u64, latency: u64) -> i32 {
    latency.div_ceil(period).saturating_sub(1).max(1) as i32
}

pub(super) fn monotonic_ns() -> io::Result<u64> {
    let (seconds, nanos) = clock_time(Clock::Monotonic)?;
    Ok(seconds as u64 * NANOS_PER_SECOND + nanos as u64)
}

// Android 15 r1 DisplayEventReceiver::Event, ARM64. Logical display 0,
// one predicted timeline, no claim about an actual presentation.
pub(super) fn event(timestamp: u64, index: u64, next: u64) -> [u8; 216] {
    let mut bytes = [0; 216];
    bytes[..4].copy_from_slice(b"nysv"); // fourcc('v','s','y','n') in little endian
    bytes[16..24].copy_from_slice(&timestamp.to_le_bytes());
    bytes[24..28].copy_from_slice(&(index as u32).to_le_bytes());
    bytes[32..40].copy_from_slice(&(next - timestamp).to_le_bytes());
    bytes[44..48].copy_from_slice(&1u32.to_le_bytes());
    bytes[48..56].copy_from_slice(&index.to_le_bytes());
    bytes[56..64].copy_from_slice(&next.to_le_bytes());
    bytes[64..72].copy_from_slice(&next.to_le_bytes());
    bytes
}

// Same logical timeline as the BitTube event, sampled synchronously.
// ParcelableVsyncEventData has a presence marker but no AIDL size prefix.
pub(in super::super) fn latest(
    view: &super::super::DisplayView,
    reply: &mut crate::subsystems::android::binder::wire::Writer,
) -> io::Result<()> {
    let config = view.configuration().ok_or(ErrorKind::NotConnected)?;
    let cadence = config.refresh;
    let index = cadence.phase(monotonic_ns()?);
    let next = cadence.deadline(index + 1);
    reply
        .i32(1)
        .i64((next - cadence.deadline(index)) as i64)
        .i32(0)
        .i32(1)
        .i64(index as i64)
        .i64(next as i64)
        .i64(next as i64);
    Ok(())
}
