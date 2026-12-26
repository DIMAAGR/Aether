//! Logical frame timing. This clock predicts frame opportunities and owns no
//! display buffers or presentation fences.
use super::DisplayLifetime;
use crate::platforms::{
    fd_events::ReadQueue,
    packet_stream::PacketStream,
    process::{Clock, clock_time},
    unix_stream::Connected,
};
use std::{
    fs::File,
    io::{self, ErrorKind},
    os::{fd::AsFd, unix::net::UnixStream},
    sync::{
        Arc, Weak,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    time::Duration,
};

const NANOS_PER_SECOND: u64 = 1_000_000_000;
const MAX_CONNECTIONS: usize = 16;
const REQUEST_NEXT: u8 = 1;
const CLIENT: usize = 1;
const REVOKED: usize = 2;

/// How often the display shows a new frame, as an exact fraction: 59.94 Hz is
/// 60000 frames in 1001 seconds. Every consumer derives its period and phase
/// from here. Each boundary comes from its index, so no rounding accumulates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Refresh {
    frames: u32,
    seconds: u32,
}

impl Refresh {
    /// The logical rate of every display so far, whatever the monitor does.
    pub(super) const DEFAULT: Self = Self {
        frames: 60,
        seconds: 1,
    };

    fn phase(self, now: u64) -> u64 {
        let second = u128::from(self.seconds) * u128::from(NANOS_PER_SECOND);
        (u128::from(now) * u128::from(self.frames) / second) as u64
    }

    fn deadline(self, index: u64) -> u64 {
        let second = u128::from(self.seconds) * u128::from(NANOS_PER_SECOND);
        (u128::from(index) * second).div_ceil(u128::from(self.frames)) as u64
    }

    /// In nanoseconds, rounded up.
    pub(super) const fn period(self) -> i64 {
        (self.seconds as u64 * NANOS_PER_SECOND).div_ceil(self.frames as u64) as i64
    }

    pub(super) fn hz(self) -> f32 {
        (f64::from(self.frames) / f64::from(self.seconds)) as f32
    }
}

// Android 15 SurfaceFlinger::calculateMaxAcquiredBufferCount. Our only
// timeline gives the application until the next pulse and schedules no
// separate scanout stage. The platform minimum is one acquired buffer.
pub(super) fn max_acquired_buffers(refresh: Refresh) -> i32 {
    let period = refresh.period() as u64;
    let app_budget = period;
    let compositor_budget = 0;
    acquired_limit(period, app_budget + compositor_budget)
}

fn acquired_limit(period: u64, latency: u64) -> i32 {
    latency.div_ceil(period).saturating_sub(1).max(1) as i32
}

#[test]
fn acquired_limit_rounds_up_partial_pipeline_stages() {
    assert_eq!(max_acquired_buffers(Refresh::DEFAULT), 1);
    assert_eq!(acquired_limit(10, 20), 1);
    assert_eq!(acquired_limit(10, 21), 2);
    assert_eq!(acquired_limit(10, 40), 3);
}

fn monotonic_ns() -> io::Result<u64> {
    let (seconds, nanos) = clock_time(Clock::Monotonic)?;
    Ok(seconds as u64 * NANOS_PER_SECOND + nanos as u64)
}

struct Connection(Arc<AtomicUsize>);

impl Drop for Connection {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

// BitTube gives the consumer a dup of the sender for local events. Shut
// down the shared write side when the service loses its grant or the node.
pub(super) struct BitTubeSender(PacketStream);

impl Drop for BitTubeSender {
    fn drop(&mut self) {
        let _ = self.0.shutdown(std::net::Shutdown::Write);
    }
}

// Android 15 r1 DisplayEventReceiver::Event, ARM64. Logical display 0,
// one predicted timeline, no claim about an actual presentation.
fn event(timestamp: u64, index: u64, next: u64) -> [u8; 216] {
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
pub(super) fn latest(
    view: &super::DisplayView,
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

pub(super) struct Events {
    control: Connected,
    pair: Option<[File; 2]>,
}

impl Events {
    pub(super) fn new(view: &super::DisplayView) -> io::Result<Self> {
        use std::os::fd::OwnedFd;
        let config = view.configuration().ok_or(ErrorKind::NotConnected)?;
        let revoked = view
            .disconnection
            .upgrade()
            .ok_or(ErrorKind::NotConnected)?
            .try_clone()?;
        let count = view
            .vsync_connections
            .upgrade()
            .ok_or(ErrorKind::NotConnected)?;
        let (rx, tx) = UnixStream::pair()?;
        let sender = PacketStream::new(tx.try_clone()?)?;
        let control = connect(
            revoked,
            view.lifetime.clone(),
            config.refresh,
            &count,
            Some(BitTubeSender(sender)),
        )?;
        Ok(Self {
            control: Connected::new(control)?,
            pair: Some([rx, tx].map(|s| File::from(OwnedFd::from(s)))),
        })
    }

    pub(super) fn steal(&mut self) -> Option<[File; 2]> {
        self.pair.take()
    }

    pub(super) fn request(&self) -> io::Result<()> {
        match self.control.send(&[REQUEST_NEXT])? {
            1 => Ok(()),
            _ => Err(ErrorKind::BrokenPipe.into()),
        }
    }
}

pub(super) fn connect(
    revoked: File,
    lifetime: Weak<DisplayLifetime>,
    refresh: Refresh,
    connections: &Arc<AtomicUsize>,
    tube: Option<BitTubeSender>,
) -> io::Result<UnixStream> {
    let owner = lifetime.upgrade().ok_or(ErrorKind::NotConnected)?;
    let mut live = owner.lock().unwrap_or_else(|error| error.into_inner());
    if live.writer.is_none() {
        return Err(ErrorKind::NotConnected.into());
    }
    let mut collection = if let Some(collection) = &mut live.vsync_workers {
        // Limit retained completions as well as live subscriptions. Join
        // only finished workers when opening another connection.
        while let Some(index) = collection
            .workers
            .iter()
            .position(|worker| worker.is_finished())
        {
            if collection.workers.swap_remove(index).join().is_err() {
                collection.failed = true;
                return Err(io::Error::other("vsync worker"));
            }
        }
        if collection.workers.len() >= MAX_CONNECTIONS {
            return Err(ErrorKind::WouldBlock.into());
        }
        Some(live)
    } else {
        // The reference display retains its original detached workers.
        drop(live);
        None
    };
    // Keep the MSRV until AtomicUsize::try_update is available there.
    #[allow(deprecated)]
    let reserved = connections.fetch_update(Relaxed, Relaxed, |count| {
        (count < MAX_CONNECTIONS).then_some(count + 1)
    });
    reserved.map_err(|_| ErrorKind::WouldBlock)?;
    let connection = Connection(Arc::clone(connections));
    let (host, guest) = UnixStream::pair()?;
    let host = Connected::new(host)?;
    let queue = ReadQueue::new()?;
    queue.change(host.as_fd(), Some(CLIENT))?;
    queue.change(revoked.as_fd(), Some(REVOKED))?;
    let worker = std::thread::Builder::new()
        .name("android-display-vsync".into())
        .spawn(move || {
            let _connection = connection;
            let _ = serve(host, revoked, lifetime, queue, refresh, tube);
        })?;
    if let Some(live) = &mut collection {
        live.vsync_workers.as_mut().unwrap().workers.push(worker);
    }
    Ok(guest)
}

fn serve(
    host: Connected,
    revoked: File,
    lifetime: Weak<DisplayLifetime>,
    queue: ReadQueue,
    cadence: Refresh,
    tube: Option<BitTubeSender>,
) -> io::Result<()> {
    // Keep the registered descriptor alive until after the wait loop.
    let _revoked = revoked;
    let mut pending = None;
    loop {
        let timeout = if let Some(index) = pending {
            Some(Duration::from_nanos(
                cadence.deadline(index).saturating_sub(monotonic_ns()?),
            ))
        } else {
            None
        };
        let ready = match queue.wait(2, timeout) {
            Ok(ready) => ready,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if ready
            .iter()
            .any(|event| event.token == REVOKED || event.error || event.hangup)
        {
            return Ok(());
        }
        if !ready.is_empty() {
            let mut requests = [0; 64];
            let count = host.receive(&mut requests, false, false)?.count;
            if count == 0 {
                return Ok(());
            }
            if requests[..count]
                .iter()
                .any(|&request| request != REQUEST_NEXT)
            {
                return Err(ErrorKind::InvalidData.into());
            }
            if pending.is_none() {
                pending = Some(cadence.phase(monotonic_ns()?) + 1);
            }
        }
        if let Some(index) = pending {
            let current = cadence.phase(monotonic_ns()?);
            if current >= index {
                // Collapse a missed wakeup into the most recent elapsed pulse.
                let timestamp = cadence.deadline(current);
                let next = cadence.deadline(current + 1);
                let mut record = [0; 24];
                for (field, value) in record.chunks_exact_mut(8).zip([timestamp, current, next]) {
                    field.copy_from_slice(&value.to_le_bytes());
                }
                let Some(lifetime) = lifetime.upgrade() else {
                    return Ok(());
                };
                let live = lifetime.lock().unwrap_or_else(|error| error.into_inner());
                if live.writer.is_none() {
                    return Ok(());
                }
                // Serialize the nonblocking send with revocation. The queue
                // may have timed out just before the disconnect arrived.
                if let Some(sender) = &tube {
                    sender.0.try_send_record(&event(timestamp, current, next))?;
                } else if host.send(&record)? != record.len() {
                    return Err(ErrorKind::BrokenPipe.into());
                }
                pending = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn fixture() -> super::super::PrivateDisplay {
        super::super::PrivateDisplay::new(
            super::super::DisplayConfiguration::new(1080, 2400, 420).unwrap(),
            [0; 16],
            crate::platforms::fd_events::pipe(true)
                .map_err(io::Error::from)
                .unwrap(),
        )
    }

    fn client(display: &super::super::PrivateDisplay) -> UnixStream {
        let stream = display.connect_vsync().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        stream
    }

    fn receive(stream: &mut UnixStream) -> [u64; 3] {
        let mut record = [0; 24];
        stream.read_exact(&mut record).unwrap();
        std::array::from_fn(|i| u64::from_le_bytes(record[8 * i..8 * (i + 1)].try_into().unwrap()))
    }

    fn quiet(stream: &mut UnixStream) {
        stream
            .set_read_timeout(Some(Duration::from_millis(35)))
            .unwrap();
        assert!(matches!(
            stream.read(&mut [0]),
            Err(error) if matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)
        ));
        stream
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
    }

    #[test]
    fn native_tube_is_single_use_one_shot_and_revocable_even_with_a_sender_dup() {
        use std::os::fd::OwnedFd;
        let display = fixture();
        let mut events = Events::new(&display.view()).unwrap();
        let [rx, _tx] = events.steal().unwrap();
        assert!(events.steal().is_none());
        let mut rx = UnixStream::from(OwnedFd::from(rx));
        quiet(&mut rx);
        let mut last = 0;
        for _ in 0..2 {
            events.request().unwrap();
            let mut packet = [0; 220];
            rx.read_exact(&mut packet).unwrap();
            assert_eq!(&packet[..4], &216u32.to_le_bytes());
            assert_eq!(&packet[4..8], b"nysv");
            let word = |i: usize| u64::from_le_bytes(packet[i + 4..i + 12].try_into().unwrap());
            assert!(word(16) > last && word(16) <= monotonic_ns().unwrap());
            last = word(16);
            assert_eq!(word(40), 1 << 32);
            assert_eq!(word(64), last + word(32));
            assert_eq!(word(56), word(64));
            quiet(&mut rx);
        }
        display.revocation().revoke();
        assert_eq!(rx.read(&mut [0]).unwrap(), 0);
        assert!(Events::new(&display.view()).is_err());
    }

    #[test]
    fn latest_data_shares_the_tube_phase_without_scheduling_a_pulse() {
        use crate::subsystems::android::binder::wire::{Reader, Writer};
        use std::os::fd::OwnedFd;
        let display = fixture();
        let view = display.view();
        let mut events = Events::new(&view).unwrap();
        let [rx, _tx] = events.steal().unwrap();
        let mut rx = UnixStream::from(OwnedFd::from(rx));
        let cadence = Refresh::DEFAULT;
        let mut previous = 0;
        for _ in 0..8 {
            let mut w = Writer::default();
            let start = monotonic_ns().unwrap();
            latest(&view, &mut w).unwrap();
            let end = monotonic_ns().unwrap();
            let mut r = Reader::new(&w.bytes);
            assert_eq!(r.i32().unwrap(), 1);
            let interval = r.i64().unwrap() as u64;
            assert_eq!(r.i32().unwrap(), 0);
            assert_eq!(r.i32().unwrap(), 1);
            let id = r.i64().unwrap() as u64;
            let deadline = r.i64().unwrap() as u64;
            assert!(id >= previous && (cadence.phase(start)..=cadence.phase(end)).contains(&id));
            assert_eq!(deadline, cadence.deadline(id + 1));
            assert_eq!(deadline - interval, cadence.deadline(id));
            assert_eq!(r.i64().unwrap() as u64, deadline);
            assert!(r.is_empty());
            previous = id;
        }
        quiet(&mut rx);
        display.revocation().revoke();
        let mut w = Writer::default();
        assert!(latest(&view, &mut w).is_err());
        assert!(w.bytes.is_empty());
    }

    #[test]
    fn cadence_rounds_each_boundary_without_drift() {
        let cadence = Refresh::DEFAULT;
        assert_eq!(cadence.deadline(60 * 60 * 60), 3_600 * NANOS_PER_SECOND);
        for index in 1..=120 {
            assert_eq!(cadence.phase(cadence.deadline(index)), index);
            assert_eq!(cadence.phase(cadence.deadline(index) - 1), index - 1);
        }
    }

    #[test]
    fn fractional_rates_keep_their_phase_for_a_month() {
        for (frames, seconds, period) in [
            (24_000, 1001, 41_708_334),
            (30_000, 1001, 33_366_667),
            (60_000, 1001, 16_683_334),
            (120_000, 1001, 8_341_667),
            (60, 1, 16_666_667),
            (240, 1, 4_166_667),
        ] {
            let refresh = Refresh { frames, seconds };
            assert_eq!(refresh.period(), period);
            let cycles = 30 * 24 * 3600 / u64::from(seconds);
            // Whole cycles end exactly, however many went by.
            let last = cycles * u64::from(frames);
            assert_eq!(
                refresh.deadline(last),
                cycles * u64::from(seconds) * NANOS_PER_SECOND
            );
            for index in last..last + 500 {
                let at = refresh.deadline(index);
                assert_eq!(refresh.phase(at), index);
                assert_eq!(refresh.phase(at - 1), index - 1);
                assert!(
                    (period - 1..=period).contains(&((refresh.deadline(index + 1) - at) as i64))
                );
            }
        }
        assert_eq!(Refresh::DEFAULT.hz(), 60.0);
        let ntsc = Refresh {
            frames: 60_000,
            seconds: 1001,
        };
        assert!((ntsc.hz() - 59.94).abs() < 0.001);
        // The largest uptime does not overflow.
        assert!(ntsc.phase(u64::MAX) > 0);
    }

    #[test]
    fn requests_are_one_shot_ordered_and_phase_aligned() {
        let display = fixture();
        let mut stream = client(&display);
        quiet(&mut stream);
        let mut previous = 0;
        for _ in 0..5 {
            let requested = monotonic_ns().unwrap();
            stream.write_all(&[REQUEST_NEXT, REQUEST_NEXT]).unwrap();
            let [timestamp, index, next] = receive(&mut stream);
            let latency = monotonic_ns().unwrap() - requested;
            println!(
                "pulse {index} interval {} request latency {latency}",
                next - timestamp
            );
            assert!(timestamp >= requested && timestamp <= monotonic_ns().unwrap());
            assert!((16_666_666..=16_666_667).contains(&(next - timestamp)));
            assert!(index > previous);
            previous = index;
        }
        quiet(&mut stream);
    }

    #[test]
    fn receiver_close_and_session_revocation_leave_another_session_active() {
        let first = fixture();
        let second = fixture();
        let mut canceled = client(&first);
        let mut revoked = client(&first);
        let mut concurrent = client(&first);
        let mut independent = client(&second);
        canceled.write_all(&[REQUEST_NEXT]).unwrap();
        drop(canceled);
        revoked.write_all(&[REQUEST_NEXT]).unwrap();
        concurrent.write_all(&[REQUEST_NEXT]).unwrap();
        independent.write_all(&[REQUEST_NEXT]).unwrap();
        assert_ne!(receive(&mut concurrent)[1], 0);
        first.revocation().revoke();
        // A frame might already be queued at the time the grant is revoked.
        let mut remaining = Vec::new();
        revoked.read_to_end(&mut remaining).unwrap();
        assert!(remaining.is_empty() || remaining.len() == 24);
        assert_eq!(concurrent.read(&mut [0]).unwrap(), 0);
        assert_eq!(
            first.connect_vsync().unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
        assert_ne!(receive(&mut independent)[1], 0);
        independent.write_all(&[REQUEST_NEXT]).unwrap();
        assert_ne!(receive(&mut independent)[1], 0);
    }

    #[test]
    fn direct_display_collects_all_workers_and_closes_their_channels() -> io::Result<()> {
        use std::os::fd::OwnedFd;
        for revoke_first in [false, true] {
            let mut display = fixture();
            let receipt = display.collect_vsync_on_drop()?;
            let count = Arc::clone(&display.vsync_connections);
            let view = display.view();
            let mut pending = client(&display);
            let mut idle = client(&display);
            let mut events = Events::new(&view)?;
            let [rx, _sender_dup] = events.steal().unwrap();
            let mut rx = UnixStream::from(OwnedFd::from(rx));
            rx.set_read_timeout(Some(Duration::from_secs(1)))?;
            let other = fixture();
            let mut independent = client(&other);
            assert_eq!(count.load(Relaxed), 3);
            // A weak reader may have upgraded while the display owner
            // starts its withdrawal. It cannot keep its workers alive.
            let lifetime = view.lifetime.upgrade().unwrap();

            pending.write_all(&[REQUEST_NEXT])?;
            events.request()?;
            if revoke_first {
                display.revocation().revoke();
                assert_eq!(
                    display.connect_vsync().unwrap_err().kind(),
                    ErrorKind::PermissionDenied
                );
                assert!(Events::new(&view).is_err());
            }
            drop(display);
            receipt.finish()?;

            // The supervisor's collection has already joined the workers.
            // No retry or sleep is needed to observe their resource release.
            assert_eq!(count.load(Relaxed), 0);
            assert!(view.configuration().is_none());
            assert!(lifetime.lock().unwrap().vsync_workers.is_none());
            drop(lifetime);
            assert!(!view.alive());
            assert!(Events::new(&view).is_err());
            assert_eq!(idle.read(&mut [0])?, 0);
            let mut remaining = Vec::new();
            pending.read_to_end(&mut remaining)?;
            assert!(remaining.is_empty() || remaining.len() == 24);
            remaining.clear();
            rx.read_to_end(&mut remaining)?;
            assert!(remaining.is_empty() || remaining.len() == 220);
            independent.write_all(&[REQUEST_NEXT])?;
            assert_ne!(receive(&mut independent)[1], 0);
        }
        Ok(())
    }

    #[test]
    fn direct_display_reuses_completed_worker_slots() -> io::Result<()> {
        let mut display = fixture();
        let receipt = display.collect_vsync_on_drop()?;
        let count = Arc::clone(&display.vsync_connections);
        for _ in 0..MAX_CONNECTIONS * 2 {
            let deadline = std::time::Instant::now() + Duration::from_secs(1);
            let mut stream = loop {
                match display.connect_vsync() {
                    Ok(stream) => break stream,
                    Err(error)
                        if error.kind() == ErrorKind::WouldBlock
                            && std::time::Instant::now() < deadline =>
                    {
                        std::thread::yield_now();
                    }
                    Err(error) => return Err(error),
                }
            };
            stream.set_read_timeout(Some(Duration::from_secs(1)))?;
            stream.shutdown(std::net::Shutdown::Write)?;
            assert_eq!(stream.read(&mut [0])?, 0);
            let state = display.lifetime.lock().unwrap();
            assert!(state.vsync_workers.as_ref().unwrap().workers.len() <= MAX_CONNECTIONS);
        }
        drop(display);
        receipt.finish()?;
        assert_eq!(count.load(Relaxed), 0);
        Ok(())
    }

    #[test]
    fn direct_display_collection_requires_a_completed_successful_join() -> io::Result<()> {
        let mut pending = fixture();
        let receipt = pending.collect_vsync_on_drop()?;
        assert!(pending.collect_vsync_on_drop().is_err());
        assert!(receipt.finish().is_err());
        drop(pending);

        let mut display = fixture();
        let receipt = display.collect_vsync_on_drop()?;
        let count = Arc::clone(&display.vsync_connections);
        let mut stream = client(&display);
        let injected_failure = std::thread::spawn(|| panic!("injected vsync worker failure"));
        display
            .lifetime
            .lock()
            .unwrap()
            .vsync_workers
            .as_mut()
            .unwrap()
            .workers
            .push(injected_failure);
        drop(display);
        assert!(receipt.finish().is_err());
        assert_eq!(count.load(Relaxed), 0);
        assert_eq!(stream.read(&mut [0])?, 0);
        Ok(())
    }

    #[test]
    fn subscriptions_are_bounded_and_reused_after_close() {
        let display = fixture();
        let mut streams: Vec<_> = (0..MAX_CONNECTIONS).map(|_| client(&display)).collect();
        assert_eq!(
            display.connect_vsync().unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        streams.pop();
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        loop {
            match display.connect_vsync() {
                Ok(_) => break,
                Err(error)
                    if error.kind() == ErrorKind::WouldBlock
                        && std::time::Instant::now() < deadline =>
                {
                    std::thread::yield_now();
                }
                Err(error) => panic!("subscription not reusable: {error}"),
            }
        }
    }
}
