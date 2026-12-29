//! Contador do eventfd. O pipe Darwin sinaliza somente a transição entre
//! contador vazio e não vazio, sob o mesmo lock.

use super::{
    FILES, Pending, SPACE,
    errno::{EFAULT, EINVAL},
};
use crate::platforms::{fd_events as host, memory::copy};
use std::{
    io::ErrorKind,
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    sync::{
        Condvar, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    },
};

pub(super) const NONBLOCK: u32 = 0x800;
pub(super) const CLOEXEC: u32 = 0x80000;
const EAGAIN: i64 = 11;
const EINTR: i64 = 4;
const EIO: i64 = 5;
/// Far below what a pipe holds.
const MARKERS: usize = 64;

pub(super) struct Counter {
    read: OwnedFd,
    write: OwnedFd,
    value: Mutex<u64>,
    changed: Condvar,
    /// Markers in the pipe. One is enough, unless a watcher counts writes.
    markers: AtomicUsize,
    every_write: AtomicBool,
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
            changed: Condvar::new(),
            markers: AtomicUsize::new(0),
            every_write: AtomicBool::new(false),
        })
    }

    /// A watcher by edge is told of each write, also when nobody has read the
    /// previous one.
    pub(super) fn mark_every_write(&self) {
        self.every_write.store(true, Relaxed);
    }

    pub(super) fn read(&self, bytes: &mut [u8]) -> Result<usize, i64> {
        if bytes.len() < 8 {
            return Err(-EINVAL);
        }
        bytes[..8].copy_from_slice(&self.take(true)?.to_le_bytes());
        Ok(8)
    }

    fn take(&self, nonblocking: bool) -> Result<u64, i64> {
        let mut value = self.value.lock().unwrap_or_else(|e| e.into_inner());
        while *value == 0 {
            if nonblocking {
                return Err(-EAGAIN);
            }
            value = self.changed.wait(value).unwrap_or_else(|e| e.into_inner());
        }
        // The value lock excludes writers. A short read followed by EINTR
        // must leave the unread markers accounted for until the next take.
        let mut pending = self.markers.load(Relaxed);
        let mut bytes = [0; MARKERS];
        while pending != 0 {
            let n = host::read_pipe(self.read.as_fd(), &mut bytes[..pending]).map_err(errno)?;
            if n == 0 {
                return Err(-EIO);
            }
            pending -= n;
            self.markers.store(pending, Relaxed);
        }
        let taken = std::mem::take(&mut *value);
        self.changed.notify_all();
        Ok(taken)
    }

    fn add(&self, amount: u64, nonblocking: bool) -> Result<(), i64> {
        if amount == u64::MAX {
            return Err(-EINVAL);
        }
        let mut value = self.value.lock().unwrap_or_else(|e| e.into_inner());
        let next = loop {
            match value.checked_add(amount).filter(|&v| v != u64::MAX) {
                Some(next) => break next,
                None if nonblocking => return Err(-EAGAIN),
                None => value = self.changed.wait(value).unwrap_or_else(|e| e.into_inner()),
            }
        };
        let again = *value != 0 && amount != 0 && self.every_write.load(Relaxed);
        if again && self.markers.load(Relaxed) == MARKERS {
            host::read_marker(self.read.as_fd()).map_err(errno)?;
            self.markers.fetch_sub(1, Relaxed);
        }
        if *value == 0 && next != 0 || again {
            host::write_marker(self.write.as_fd()).map_err(errno)?;
            self.markers.fetch_add(1, Relaxed);
        }
        *value = next;
        self.changed.notify_all();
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
    if flags & !(CLOEXEC | NONBLOCK) != 0 {
        return Err(Pending("eventfd2 com semáforo ou flag desconhecida"));
    }
    let counter = match Counter::empty() {
        Ok(counter) => counter,
        Err(host::PipeError::PerProcessLimit) => return Ok(-24),
        Err(host::PipeError::SystemLimit) => return Ok(-23),
        Err(host::PipeError::Unavailable) => return Err(Pending("pipe do eventfd indisponível")),
    };
    if let Err(errno) = counter.add(u64::from(value as u32), true) {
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
    let nonblocking = files.nonblocking(fd);
    drop(files);
    Some(write(&counter, nonblocking, address, count))
}

/// `read` on a counter without `O_NONBLOCK`. No lock is held while it waits,
/// so another guest thread can write the value it waits for.
pub(super) fn wait_read(counter: &Counter, address: usize) -> Result<i64, Pending> {
    let value = match counter.take(false) {
        Ok(value) => value,
        Err(errno) => return Ok(errno),
    };
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, 8, true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: SPACE keeps the eight writable bytes mapped during the copy.
    Ok(if unsafe { copy::write(address, &value.to_le_bytes()) } {
        8
    } else {
        -EFAULT
    })
}

fn write(counter: &Counter, nonblocking: bool, address: usize, count: u64) -> Result<i64, Pending> {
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
        .add(u64::from_le_bytes(bytes), nonblocking)
        .map_or_else(|errno| errno, |()| 8))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_blocking_read_waits_for_another_thread() {
        let counter = Arc::new(Counter::empty().ok().unwrap());
        assert_eq!(counter.take(true), Err(-EAGAIN));
        let reader = std::thread::spawn({
            let counter = Arc::clone(&counter);
            move || counter.take(false)
        });
        counter.add(3, false).unwrap();
        assert_eq!(reader.join().unwrap(), Ok(3));
        assert_eq!(counter.take(true), Err(-EAGAIN));
    }

    #[test]
    fn a_full_counter_blocks_the_writer_until_it_is_read() {
        let counter = Arc::new(Counter::empty().ok().unwrap());
        counter.add(u64::MAX - 1, true).unwrap();
        assert_eq!(counter.add(1, true), Err(-EAGAIN));
        let writer = std::thread::spawn({
            let counter = Arc::clone(&counter);
            move || counter.add(5, false)
        });
        assert_eq!(counter.take(false), Ok(u64::MAX - 1));
        assert_eq!(writer.join().unwrap(), Ok(()));
        assert_eq!(counter.take(false), Ok(5));
    }

    #[test]
    fn a_watcher_by_edge_hears_every_write_and_one_read_empties() {
        let counter = Counter::empty().ok().unwrap();
        let queue = host::ReadQueue::new().unwrap();
        let watch = host::Watch {
            read: true,
            write: false,
            edge: true,
        };
        counter.mark_every_write();
        queue.watch(counter.as_fd(), 1, watch).unwrap();
        let ready = || {
            queue
                .wait(4, Some(std::time::Duration::ZERO))
                .unwrap()
                .len()
        };
        for _ in 0..3 * MARKERS {
            assert_eq!(ready(), 0);
            counter.add(1, true).unwrap();
            assert_eq!(ready(), 1);
        }
        assert_eq!(counter.take(true), Ok(3 * MARKERS as u64));
        assert_eq!(counter.take(true), Err(-EAGAIN));
        counter.add(1, true).unwrap();
        assert_eq!(counter.take(true), Ok(1));
    }
}
