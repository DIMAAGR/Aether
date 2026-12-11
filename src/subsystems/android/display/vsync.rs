//! Logical frame timing. This clock predicts frame opportunities and owns no
//! display buffers or presentation fences.
use super::DisplayLifetime;
use crate::platforms::{
    fd_events::ReadQueue,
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

/// A single phase for all consumers of the configured logical refresh rate.
/// Compute each boundary from the index to avoid accumulating rounding drift.
#[derive(Clone, Copy)]
struct Cadence {
    hz: u64,
}

impl Cadence {
    fn phase(self, now: u64) -> u64 {
        (now / NANOS_PER_SECOND) * self.hz + (now % NANOS_PER_SECOND) * self.hz / NANOS_PER_SECOND
    }

    fn deadline(self, index: u64) -> u64 {
        (index / self.hz) * NANOS_PER_SECOND
            + ((index % self.hz) * NANOS_PER_SECOND).div_ceil(self.hz)
    }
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

pub(super) fn connect(
    revoked: File,
    lifetime: Weak<DisplayLifetime>,
    hz: u32,
    connections: &Arc<AtomicUsize>,
) -> io::Result<UnixStream> {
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
    std::thread::Builder::new()
        .name("android-display-vsync".into())
        .spawn(move || {
            let _connection = connection;
            let _ = serve(host, revoked, lifetime, queue, Cadence { hz: hz.into() });
        })?;
    Ok(guest)
}

fn serve(
    host: Connected,
    revoked: File,
    lifetime: Weak<DisplayLifetime>,
    queue: ReadQueue,
    cadence: Cadence,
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
                if live.is_none() {
                    return Ok(());
                }
                // Serialize the nonblocking send with revocation. The queue
                // may have timed out just before the disconnect arrived.
                if host.send(&record)? != record.len() {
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
    fn cadence_rounds_each_boundary_without_drift() {
        let cadence = Cadence { hz: 60 };
        assert_eq!(cadence.deadline(60 * 60 * 60), 3_600 * NANOS_PER_SECOND);
        for index in 1..=120 {
            assert_eq!(cadence.phase(cadence.deadline(index)), index);
            assert_eq!(cadence.phase(cadence.deadline(index) - 1), index - 1);
        }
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
