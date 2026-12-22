//! Temporizador de Looper Linux sobre os relógios do kqueue.

use super::{
    FILES, Pending, SPACE,
    errno::{EBADF, EFAULT, EINVAL},
};
use crate::platforms::{
    fd_events::{Notification, ReadQueue},
    memory::copy,
    process::{Clock, clock_time},
};
use std::{
    io::ErrorKind,
    os::fd::{AsFd, BorrowedFd},
    sync::Mutex,
};

const CLOCK_REALTIME: u64 = 0;
const CLOCK_BOOTTIME: u64 = 7;
const CLOCK_MONOTONIC: u64 = 1;
const CLOCK_REALTIME_ALARM: u64 = 8;
const CLOCK_BOOTTIME_ALARM: u64 = 9;
const EPERM: i64 = 1;
const NONBLOCK: u32 = 0x800;
pub(super) const CLOEXEC: u32 = 0x80000;

pub(super) struct Timer {
    queue: ReadQueue,
    clock: u64,
    state: Mutex<State>,
    nonblocking: bool,
}

#[derive(Default)]
struct State {
    changes: Option<Notification>,
    deadline: i64,
    interval: i64,
    // kqueue repeats with the delay of the first expiration only. Any other
    // period is a chain of single expirations armed by each read.
    chained: bool,
}

impl AsFd for Timer {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.queue.as_fd()
    }
}

impl Timer {
    pub(super) fn read(&self, address: usize) -> Result<i64, Pending> {
        let count = match self.queue.read_timer(self.nonblocking) {
            Ok(Some(count)) => count,
            Ok(None) => {
                let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                let Some(changes) = &state.changes else {
                    return Ok(-11);
                };
                return match changes.consume() {
                    Ok(()) => Ok(-125), // ECANCELED
                    Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(-11),
                    Err(_) => Err(Pending("clock change notification failed")),
                };
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => return Ok(-4),
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(-11),
            Err(_) => return Err(Pending("leitura do temporizador recusada pelo host")),
        };
        let count = self.advance(count)?;
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        let bytes = count.to_le_bytes();
        if !space.accessible(address, bytes.len(), true)? {
            return Ok(-EFAULT);
        }
        // SAFETY: SPACE keeps this writable byte range valid until copy returns.
        Ok(if unsafe { copy::write(address, &bytes) } {
            8
        } else {
            -EFAULT
        })
    }
}

pub(super) fn create(args: [u64; 6]) -> Result<i64, Pending> {
    let [clock, flags, ..] = args;
    let flags = flags as u32;
    if flags & !(CLOEXEC | NONBLOCK) != 0 {
        return Ok(-EINVAL);
    }
    // Linux requires CAP_WAKE_ALARM for both clocks. A session currently
    // has no grant to wake the host from sleep.
    if matches!(clock, CLOCK_REALTIME_ALARM | CLOCK_BOOTTIME_ALARM) {
        return Ok(-EPERM);
    }
    if !matches!(clock, CLOCK_MONOTONIC | CLOCK_BOOTTIME | CLOCK_REALTIME) {
        return Err(Pending("relógio de timerfd fora do perfil"));
    }
    let queue = ReadQueue::new().map_err(|_| Pending("kqueue do temporizador indisponível"))?;
    let timer = Timer {
        queue,
        clock,
        state: Mutex::default(),
        nonblocking: flags & NONBLOCK != 0,
    };
    Ok(FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .publish_timer(timer, flags)
        .map(i64::from)
        .unwrap_or(-24))
}

fn duration_nanos(bytes: &[u8]) -> Option<i64> {
    let seconds = i64::from_le_bytes(bytes[..8].try_into().expect("tv_sec"));
    let nanos = i64::from_le_bytes(bytes[8..].try_into().expect("tv_nsec"));
    if seconds < 0 || !(0..1_000_000_000).contains(&nanos) {
        return None;
    }
    seconds.checked_mul(1_000_000_000)?.checked_add(nanos)
}

pub(super) fn set_time(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, flags, config, old, ..] = args;
    if !matches!(flags, 0 | 1 | 3) || old != 0 {
        return Err(Pending("timerfd_settime fora do recorte relativo"));
    }
    let Some(timer) = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .timer(fd as i32)
    else {
        return Ok(-EBADF);
    };
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut bytes = [0; 32];
    if !space.accessible(config as usize, bytes.len(), false)?
        || !copy::read(config as usize, &mut bytes)
    {
        return Ok(-EFAULT);
    }
    let (Some(interval), Some(first)) =
        (duration_nanos(&bytes[..16]), duration_nanos(&bytes[16..]))
    else {
        return Ok(-EINVAL);
    };
    drop(space);
    timer.program(flags, first, interval)
}

impl Timer {
    fn now(&self) -> Result<i64, Pending> {
        let clock = match self.clock {
            CLOCK_REALTIME => Clock::Realtime,
            CLOCK_BOOTTIME => Clock::BootTime,
            _ => Clock::Monotonic,
        };
        let (s, n) = clock_time(clock).map_err(|_| Pending("timer clock unavailable"))?;
        s.checked_mul(1_000_000_000)
            .and_then(|v| v.checked_add(n))
            .ok_or(Pending("timer clock overflow"))
    }

    fn program(&self, flags: u64, first: i64, interval: i64) -> Result<i64, Pending> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        // AlarmManager dedicates a disarmed realtime descriptor to clock changes.
        if flags == 3 && (self.clock != CLOCK_REALTIME || first != 0 || interval != 0) {
            return Err(Pending("armed CANCEL_ON_SET outside profile"));
        }
        // The service converts wall time to elapsed time before scheduling.
        // A relative kqueue delay cannot track a jump in the civil clock.
        if flags == 1 && self.clock == CLOCK_REALTIME && first != 0 {
            return Err(Pending("absolute realtime alarm outside profile"));
        }
        let now = self.now()?;
        let delay = if flags == 0 || first == 0 {
            first
        } else {
            (first - now).max(1)
        };
        let chained = interval != 0 && delay != 0 && interval != delay;
        // The chain follows this clock, and the civil one can jump.
        if chained && self.clock == CLOCK_REALTIME {
            return Err(Pending("asymmetric realtime timer period"));
        }
        let changes = if flags == 3 && state.changes.is_none() {
            Some(
                Notification::watch_clock(&self.queue)
                    .map_err(|_| Pending("clock notification unavailable"))?,
            )
        } else {
            None
        };
        self.queue
            .arm_timer(
                delay,
                interval != 0 && !chained,
                self.clock != CLOCK_MONOTONIC,
            )
            .map_err(|_| Pending("kqueue recusou programação do temporizador"))?;
        if flags != 3 {
            if let Some(previous) = state.changes.take() {
                self.queue.forget(previous.as_fd());
            }
        } else if changes.is_some() {
            state.changes = changes;
        }
        state.deadline = if first == 0 || flags != 0 {
            first
        } else {
            now.saturating_add(first)
        };
        state.interval = interval;
        state.chained = chained;
        Ok(0)
    }

    /// Expirations since the last read of a chained timer, as hrtimer_forward
    /// counts them, with the next one armed. A timer programmed again in the
    /// meantime has a later deadline and keeps it.
    fn advance(&self, count: u64) -> Result<u64, Pending> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !state.chained {
            return Ok(count);
        }
        let now = self.now()?;
        let Some((expired, deadline)) = elapsed(state.deadline, state.interval, now) else {
            return Ok(count);
        };
        self.queue
            .arm_timer(deadline - now, false, self.clock != CLOCK_MONOTONIC)
            .map_err(|_| Pending("kqueue recusou programação do temporizador"))?;
        state.deadline = deadline;
        Ok(expired)
    }
}

/// Expired periods and the next deadline of a repeating timer.
fn elapsed(deadline: i64, interval: i64, now: i64) -> Option<(u64, i64)> {
    let periods = now.checked_sub(deadline).filter(|late| *late >= 0)? / interval + 1;
    let next = deadline.saturating_add(interval.saturating_mul(periods));
    Some((periods as u64, next))
}

pub(super) fn get_time(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, out, ..] = args;
    let Some(timer) = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .timer(fd as i32)
    else {
        return Ok(-EBADF);
    };
    let mut bytes = [0u8; 32];
    {
        let state = timer.state.lock().unwrap_or_else(|e| e.into_inner());
        let now = timer.now()?;
        let left = if state.deadline == 0 {
            0
        } else if state.deadline <= now && state.interval != 0 {
            state.interval - (now - state.deadline) % state.interval
        } else {
            (state.deadline - now).max(0)
        };
        for (part, n) in bytes.chunks_exact_mut(16).zip([state.interval, left]) {
            part[..8].copy_from_slice(&(n / 1_000_000_000).to_le_bytes());
            part[8..].copy_from_slice(&(n % 1_000_000_000).to_le_bytes());
        }
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(out as usize, bytes.len(), true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: SPACE keeps the entire writable itimerspec live through the copy.
    Ok(if unsafe { copy::write(out as usize, &bytes) } {
        0
    } else {
        -EFAULT
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer() -> Timer {
        Timer {
            queue: ReadQueue::new().unwrap(),
            clock: CLOCK_MONOTONIC,
            state: Mutex::default(),
            nonblocking: false,
        }
    }

    fn expire(timer: &Timer) -> u64 {
        let count = timer.queue.read_timer(false).unwrap().unwrap();
        timer.advance(count).unwrap()
    }

    #[test]
    fn a_late_read_counts_every_period_and_keeps_the_phase() {
        assert_eq!(elapsed(100, 30, 99), None);
        assert_eq!(elapsed(100, 30, 100), Some((1, 130)));
        assert_eq!(elapsed(100, 30, 129), Some((1, 130)));
        assert_eq!(elapsed(100, 30, 161), Some((3, 190)));
        // Flutter uses the absolute deadline as the interval: once in practice.
        assert_eq!(
            elapsed(i64::MAX - 1, i64::MAX - 1, i64::MAX),
            Some((1, i64::MAX))
        );
    }

    #[test]
    fn the_period_may_differ_from_the_first_expiration() {
        let timer = timer();
        timer.program(0, 1_000_000, 40_000_000).unwrap();
        assert_eq!(expire(&timer), 1);
        assert!(timer.state.lock().unwrap().chained);
        // The second one is a whole period later, not 1 ms.
        assert!(!matches!(timer.queue.read_timer(true), Ok(Some(_))));
        assert_eq!(expire(&timer), 1);
        // An absolute deadline in the past expires at once.
        let now = timer.now().unwrap();
        timer.program(1, now - 5_000_000_000, now).unwrap();
        assert_eq!(expire(&timer), 1);
        assert!(!matches!(timer.queue.read_timer(true), Ok(Some(_))));
    }

    #[test]
    fn the_civil_clock_never_drives_a_chain() {
        let timer = Timer {
            clock: CLOCK_REALTIME,
            ..timer()
        };
        assert!(timer.program(0, 1_000_000, 2_000_000).is_err());
        timer.program(0, 1_000_000, 1_000_000).unwrap();
    }
}
