//! Contador Linux não bloqueante. O pipe Darwin sinaliza somente a transição
//! entre contador vazio e não vazio, sob o mesmo lock.

use super::{
    FILES, Pending, SPACE,
    errno::{EFAULT, EINVAL},
};
use crate::platforms::{fd_events as host, memory::copy};
use std::{
    io::ErrorKind,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    sync::Mutex,
};

pub(super) const NONBLOCK: u32 = 0x800;
pub(super) const CLOEXEC: u32 = 0x80000;
const EAGAIN: i64 = 11;
const EINTR: i64 = 4;
const EIO: i64 = 5;

pub(super) struct Counter {
    read: OwnedFd,
    write: OwnedFd,
    value: Mutex<u64>,
}

impl AsFd for Counter {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.read.as_fd()
    }
}

impl Counter {
    pub(super) fn empty() -> Result<Self, host::PipeError> {
        let [read, write] = host::pipe(true)?;
        Ok(Self {
            read,
            write,
            value: Mutex::new(0),
        })
    }

    pub(super) fn read(&self, bytes: &mut [u8]) -> Result<usize, i64> {
        if bytes.len() < 8 {
            return Err(-EINVAL);
        }
        let mut value = self.value.lock().unwrap_or_else(|e| e.into_inner());
        if *value == 0 {
            return Err(-EAGAIN);
        }
        host::read_marker(self.read.as_fd()).map_err(errno)?;
        bytes[..8].copy_from_slice(&value.to_le_bytes());
        *value = 0;
        Ok(8)
    }

    fn add(&self, amount: u64) -> Result<(), i64> {
        if amount == u64::MAX {
            return Err(-EINVAL);
        }
        let mut value = self.value.lock().unwrap_or_else(|e| e.into_inner());
        let next = value
            .checked_add(amount)
            .filter(|&v| v != u64::MAX)
            .ok_or(-EAGAIN)?;
        if *value == 0 && next != 0 {
            host::write_marker(self.write.as_fd()).map_err(errno)?;
        }
        *value = next;
        Ok(())
    }
}

fn errno(error: std::io::Error) -> i64 {
    match error.kind() {
        ErrorKind::WouldBlock => -EAGAIN,
        ErrorKind::Interrupted => -EINTR,
        _ => -EIO,
    }
}

pub(super) fn create(args: [u64; 6]) -> Result<i64, Pending> {
    let [value, flags, ..] = args;
    let flags = flags as u32;
    if flags & NONBLOCK == 0 || flags & !(CLOEXEC | NONBLOCK) != 0 {
        return Err(Pending("eventfd2 fora do perfil não bloqueante"));
    }
    let counter = match Counter::empty() {
        Ok(counter) => counter,
        Err(host::PipeError::PerProcessLimit) => return Ok(-24),
        Err(host::PipeError::SystemLimit) => return Ok(-23),
        Err(host::PipeError::Unavailable) => return Err(Pending("pipe do eventfd indisponível")),
    };
    if let Err(errno) = counter.add(u64::from(value as u32)) {
        return Ok(errno);
    }
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    Ok(files
        .publish_event_counter(counter, flags)
        .map(i64::from)
        .unwrap_or(-24))
}

pub(super) fn try_write(fd: i32, address: usize, count: u64) -> Option<Result<i64, Pending>> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let counter = files.event_counter(fd)?;
    drop(files);
    Some(write(&counter, address, count))
}

fn write(counter: &Counter, address: usize, count: u64) -> Result<i64, Pending> {
    if count < 8 {
        return Ok(-EINVAL);
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut bytes = [0; 8];
    if !space.accessible(address, 8, false)? || !copy::read(address, &mut bytes) {
        return Ok(-EFAULT);
    }
    drop(space);
    Ok(counter
        .add(u64::from_le_bytes(bytes))
        .map_or_else(|errno| errno, |()| 8))
}
