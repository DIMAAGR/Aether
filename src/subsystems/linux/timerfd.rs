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
    if first > 0 && interval != 0 && interval != first {
        return Err(Pending(
            "intervalo e primeira expiração do timerfd divergem",
        ));
    }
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
        if interval != 0 && delay != 0 && interval != delay {
            return Err(Pending("asymmetric timer period"));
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
            .arm_timer(delay, interval != 0, self.clock != CLOCK_MONOTONIC)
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
        Ok(0)
    }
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
