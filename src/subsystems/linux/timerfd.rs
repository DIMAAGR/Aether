//! Temporizador de Looper Linux sobre um relógio monotônico do kqueue.

use super::{
    FILES, Pending, SPACE,
    errno::{EBADF, EFAULT, EINVAL},
};
use crate::platforms::{fd_events::ReadQueue, memory::copy};
use std::{
    io::ErrorKind,
    os::fd::{AsFd, BorrowedFd},
};

const CLOCK_MONOTONIC: u64 = 1;
const CLOCK_REALTIME_ALARM: u64 = 8;
const CLOCK_BOOTTIME_ALARM: u64 = 9;
const EPERM: i64 = 1;
const NONBLOCK: u32 = 0x800;
pub(super) const CLOEXEC: u32 = 0x80000;

pub(super) struct Timer {
    queue: ReadQueue,
    nonblocking: bool,
}

impl AsFd for Timer {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.queue.as_fd()
    }
}

impl Timer {
    pub(super) fn read(&self, address: usize) -> Result<i64, Pending> {
        let count = match self.queue.read_timer(self.nonblocking) {
            Ok(count) => count,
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
    if clock != CLOCK_MONOTONIC {
        return Err(Pending("relógio de timerfd fora do perfil"));
    }
    let queue = ReadQueue::new().map_err(|_| Pending("kqueue do temporizador indisponível"))?;
    let timer = Timer {
        queue,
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
    if flags != 0 || old != 0 {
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
    timer
        .queue
        .arm_timer(first, interval != 0)
        .map_err(|_| Pending("kqueue recusou programação do temporizador"))?;
    Ok(0)
}
