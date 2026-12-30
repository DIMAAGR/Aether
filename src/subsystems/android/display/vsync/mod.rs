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

mod cadence;
mod subscriptions;

#[cfg(test)]
use cadence::{acquired_limit, monotonic_ns};
pub(super) use cadence::{latest, max_acquired_buffers};
pub(super) use subscriptions::connect;

use crate::core::constants::units::NANOS_PER_SECOND;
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
}

#[test]
fn acquired_limit_rounds_up_partial_pipeline_stages() {
    assert_eq!(max_acquired_buffers(Refresh::DEFAULT), 1);
    assert_eq!(acquired_limit(10, 20), 1);
    assert_eq!(acquired_limit(10, 21), 2);
    assert_eq!(acquired_limit(10, 40), 3);
}

struct Connection(Arc<AtomicUsize>);

// BitTube gives the consumer a dup of the sender for local events. Shut
// down the shared write side when the service loses its grant or the node.
pub(super) struct BitTubeSender(PacketStream);

pub(super) struct Events {
    control: Connected,
    pair: Option<[File; 2]>,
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
