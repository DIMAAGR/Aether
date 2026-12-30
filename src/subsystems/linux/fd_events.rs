//! Linux pipes and ppoll for the socket, cancellation and local wake profiles.
use super::{FILES, Pending, SPACE, descriptors::PollDescriptor};
use crate::{
    platforms::{fd_events as host, memory::copy},
    subsystems::linux::errno::{EBADF, EFAULT, EINVAL},
};
use std::{
    io,
    os::fd::{AsFd, BorrowedFd},
    sync::atomic::Ordering::Relaxed,
    time::{Duration, Instant},
};

pub(super) const O_NONBLOCK: u32 = 0o4000;
const O_CLOEXEC: u32 = 0o2000000;
const POLLIN: u16 = 1;
const POLLRDNORM: u16 = 0x40;
const POLLWRNORM: u16 = 0x100;
const POLLOUT: u16 = 4;
const POLLERR: u16 = 8;
const POLLHUP: u16 = 16;
const POLLNVAL: u16 = 32;
const POLLRDHUP: u16 = 0x2000;
const POLLFD_SIZE: usize = 8;
const MAX_POLLFDS: usize = 1024;
/// `FD_SETSIZE` of bionic.
const MAX_SELECT: usize = 1024;

pub(super) fn pipe(args: [u64; 6]) -> Result<i64, Pending> {
    let [output, flags, ..] = args;
    let flags = flags as u32;
    if flags & !(O_NONBLOCK | O_CLOEXEC) != 0 {
        return Err(Pending("pipe2: flags fora do perfil de cancelamento"));
    }
    let output = output as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(output, 8, true)? {
        return Ok(-EFAULT);
    }
    let pair = match host::pipe(flags & O_NONBLOCK != 0) {
        Ok(pair) => pair,
        Err(host::PipeError::PerProcessLimit) => return Ok(-24),
        Err(host::PipeError::SystemLimit) => return Ok(-23),
        Err(host::PipeError::Unavailable) => {
            return Err(Pending("criação atômica de pipe indisponível no host"));
        }
    };
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let Some([read, write]) = files.publish_pipe(pair, flags) else {
        return Ok(-24);
    };
    let mut bytes = [0; 8];
    bytes[..4].copy_from_slice(&read.to_le_bytes());
    bytes[4..].copy_from_slice(&write.to_le_bytes());
    // SAFETY: SPACE keeps the validated eight-byte output mapped during the copy.
    if unsafe { copy::write(output, &bytes) } {
        Ok(0)
    } else {
        files.close(read);
        files.close(write);
        Ok(-EFAULT)
    }
}

pub(super) fn read_pipe(fd: BorrowedFd<'_>, address: usize, size: usize) -> Result<i64, Pending> {
    let mut bytes = vec![0; size];
    let count = match host::read_pipe(fd, &mut bytes) {
        Ok(count) => count,
        Err(error) => return pipe_error(error),
    };
    if count == 0 {
        return Ok(0);
    }
    Ok(if super::memory::write_control(address, &bytes[..count])? {
        count as i64
    } else {
        -EFAULT
    })
}

pub(super) fn try_write_pipe(fd: i32, address: usize, count: u64) -> Option<Result<i64, Pending>> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let (pipe, access) = files.pipe_end(fd)?;
    let wake = files.pipe_wake(fd);
    drop(files);
    Some(write_pipe(
        pipe.as_fd(),
        access,
        address,
        count,
        wake.as_deref(),
    ))
}

fn write_pipe(
    fd: BorrowedFd<'_>,
    access: u32,
    address: usize,
    count: u64,
    wake: Option<&super::eventhub_wake::Queue>,
) -> Result<i64, Pending> {
    if access != 1 {
        return Ok(-EBADF);
    }
    if count > crate::core::contracts::bytes::mebibytes(1) {
        return Err(Pending("escrita em pipe acima do limite do perfil"));
    }
    let mut bytes = vec![0; count as usize];
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !bytes.is_empty()
        && (!space.accessible(address, bytes.len(), false)? || !copy::read(address, &mut bytes))
    {
        return Ok(-EFAULT);
    }
    drop(space);
    let write = || host::write_pipe(fd, &bytes);
    let result = if let Some(wake) = wake.filter(|_| !bytes.is_empty()) {
        wake.publish(write)
    } else {
        write()
    };
    match result {
        Ok(count) => Ok(count as i64),
        Err(error) => pipe_error(error),
    }
}

fn pipe_error(error: io::Error) -> Result<i64, Pending> {
    match error.kind() {
        io::ErrorKind::Interrupted => Ok(-4),
        io::ErrorKind::WouldBlock => Ok(-11),
        io::ErrorKind::BrokenPipe => Ok(-32),
        _ => Err(Pending("operação de pipe recusada pelo host")),
    }
}

struct Request {
    descriptor: Option<PollDescriptor>,
    events: u16,
    revents: u16,
}

/// DEFAULT_POLLMASK: a file never makes its reader wait.
fn always_ready(events: u16) -> Request {
    Request {
        descriptor: None,
        events,
        revents: events & (POLLIN | POLLOUT | POLLRDNORM | POLLWRNORM),
    }
}

/// The relative timeout of `ppoll` and `pselect6`: none, or the errno.
fn read_timeout(
    space: &super::memory::AddressSpace,
    timeout: usize,
) -> Result<Result<Option<Duration>, i64>, Pending> {
    if timeout == 0 {
        return Ok(Ok(None));
    }
    let mut bytes = [0; 16];
    if !space.accessible(timeout, 16, false)? || !copy::read(timeout, &mut bytes) {
        return Ok(Err(-EFAULT));
    }
    let secs = i64::from_le_bytes(bytes[..8].try_into().expect("tv_sec"));
    let nanos = i64::from_le_bytes(bytes[8..].try_into().expect("tv_nsec"));
    if secs < 0 || !(0..1_000_000_000).contains(&nanos) {
        return Ok(Err(-EINVAL));
    }
    Ok(Ok(Some(Duration::new(secs as u64, nanos as u32))))
}

pub(super) fn poll(args: [u64; 6]) -> Result<i64, Pending> {
    let [array, count, timeout, mask, ..] = args;
    if mask != 0 {
        return Err(Pending("ppoll com troca de máscara fora do perfil"));
    }
    if count > MAX_POLLFDS as u64 {
        return Ok(-EINVAL);
    }
    let array = array as usize;
    let mut packed = vec![0; count as usize * POLLFD_SIZE];
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !packed.is_empty()
        && (!space.accessible(array, packed.len(), false)? || !copy::read(array, &mut packed))
    {
        return Ok(-EFAULT);
    }
    let duration = match read_timeout(&space, timeout as usize)? {
        Ok(duration) => duration,
        Err(errno) => return Ok(errno),
    };
    drop(space);
    let rows = packed.chunks_exact(POLLFD_SIZE).map(|row| {
        let fd = i32::from_le_bytes(row[..4].try_into().expect("pollfd.fd"));
        let events = u16::from_le_bytes(row[4..6].try_into().expect("pollfd.events"));
        (fd, events)
    });
    let ready = match wait(rows, timeout as usize, duration)? {
        Ok(ready) => ready,
        Err(errno) => return Ok(errno),
    };
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut total = 0;
    for (index, revents) in ready.iter().enumerate() {
        let output = array + index * POLLFD_SIZE + 6;
        if !space.accessible(output, 2, true)? {
            return Ok(-EFAULT);
        }
        // SAFETY: only revents of the original array is written, under the memory lock.
        if !unsafe { copy::write(output, &revents.to_le_bytes()) } {
            return Ok(-EFAULT);
        }
        total += i64::from(*revents != 0);
    }
    Ok(total)
}

/// `pselect6` without a signal mask, on the same wait as `ppoll`.
pub(super) fn select(args: [u64; 6]) -> Result<i64, Pending> {
    let [count, read, write, except, timeout, mask] = args;
    if count as i32 as i64 != count as i64 || (count as i32) < 0 {
        return Ok(-EINVAL);
    }
    // Linux ignores what no descriptor of the process reaches.
    let count = (count as usize).min(MAX_SELECT);
    let size = count.div_ceil(64) * 8;
    let sets = [read, write, except].map(|set| set as usize);
    let mut bits = [vec![0; size], vec![0; size], vec![0; size]];
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if mask != 0 {
        let mut pair = [0; 16];
        if !space.accessible(mask as usize, 16, false)? || !copy::read(mask as usize, &mut pair) {
            return Ok(-EFAULT);
        }
        if pair[..8] != [0; 8] {
            return Err(Pending("pselect6 com troca de máscara fora do perfil"));
        }
    }
    for (set, bits) in sets.iter().zip(&mut bits) {
        if *set != 0
            && size != 0
            && (!space.accessible(*set, size, false)? || !copy::read(*set, bits))
        {
            return Ok(-EFAULT);
        }
    }
    let duration = match read_timeout(&space, timeout as usize)? {
        Ok(duration) => duration,
        Err(errno) => return Ok(errno),
    };
    drop(space);
    let has = |bits: &[u8], fd: usize| bits[fd / 8] & 1 << (fd % 8) != 0;
    let rows: Vec<_> = (0..count)
        .filter(|fd| bits.iter().any(|bits| has(bits, *fd)))
        .map(|fd| {
            let read = u16::from(has(&bits[0], fd)) * POLLIN;
            let write = u16::from(has(&bits[1], fd)) * POLLOUT;
            (fd as i32, read | write)
        })
        .collect();
    let ready = match wait(rows.iter().copied(), timeout as usize, duration)? {
        Ok(ready) if ready.iter().any(|revents| revents & POLLNVAL != 0) => return Ok(-EBADF),
        Ok(ready) => ready,
        Err(errno) => return Ok(errno),
    };
    let mut result = [vec![0; size], vec![0; size], vec![0; size]];
    let mut total = 0;
    for ((fd, events), revents) in rows.into_iter().zip(ready) {
        let fd = fd as usize;
        for (set, wants, ends) in [
            (0, POLLIN, POLLIN | POLLHUP | POLLERR),
            (1, POLLOUT, POLLOUT | POLLERR),
        ] {
            if events & wants != 0 && revents & ends != 0 {
                result[set][fd / 8] |= 1 << (fd % 8);
                total += 1;
            }
        }
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    for (set, bits) in sets.into_iter().zip(result) {
        if set == 0 || size == 0 {
            continue;
        }
        if !space.accessible(set, size, true)? {
            return Ok(-EFAULT);
        }
        // SAFETY: a set that the guest gave, whole and writable, under the lock.
        if !unsafe { copy::write(set, &bits) } {
            return Ok(-EFAULT);
        }
    }
    Ok(total)
}

/// What each descriptor answers, or the errno. Writes back the time left.
fn wait(
    rows: impl Iterator<Item = (i32, u16)>,
    timeout: usize,
    duration: Option<Duration>,
) -> Result<Result<Vec<u16>, i64>, Pending> {
    // Both callers supply an exact, bounded row count. Retain every row
    // for writeback, but only native descriptors need an interest slot.
    let mut native = 0;
    let mut requests = Vec::with_capacity(rows.size_hint().0);
    {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let classified = rows.map(|(fd, events)| {
            if fd < 0 {
                return Ok(Request {
                    descriptor: None,
                    events: 0,
                    revents: 0,
                });
            }
            // Files never wait and native descriptors only answer to the
            // host. The rest is refused by `pollable` and answered here.
            if files.is_file(fd) {
                return Ok(always_ready(events));
            }
            let refused = match files.pollable(fd) {
                Ok(descriptor) => {
                    if descriptor.is_some()
                        && events & !(POLLIN | POLLOUT | POLLERR | POLLHUP | POLLNVAL) != 0
                        && !matches!(descriptor, Some(PollDescriptor::Inet(_)))
                    {
                        return Err(Pending("ppoll: máscara de eventos fora do perfil"));
                    }
                    let revents = if descriptor.is_some() {
                        native += 1;
                        0
                    } else {
                        POLLNVAL
                    };
                    return Ok(Request {
                        descriptor,
                        events,
                        revents,
                    });
                }
                Err(pending) => pending,
            };
            if let Some(bound) = files.uevent(fd) {
                if !bound.load(Relaxed) || events != POLLIN {
                    return Err(Pending("ppoll de uevent fora da assinatura"));
                }
                // No device producer in this isolated session. No ready
                // bits or host fd. Native poll still waits for the timeout,
                // a signal, or another descriptor in this same request.
                return Ok(Request {
                    descriptor: None,
                    events,
                    revents: 0,
                });
            }
            if let Some(socket) = files.unconnected_unix(fd) {
                // A Unix stream with no peer is already hung up and writes
                // complete immediately with an error. Read shutdown also
                // reports input and the requested read-half notification.
                let mut ready = POLLHUP | POLLOUT;
                if socket.shutdown.load(Relaxed) & 1 != 0 {
                    ready |= POLLIN | POLLRDHUP;
                }
                return Ok(Request {
                    descriptor: None,
                    events,
                    revents: ready & (events | POLLHUP),
                });
            }
            if let Some((socket, _)) = files.inet(fd) {
                // `pollable` found no destination. Not connected: a stream
                // is hung up, a datagram can be sent.
                let ready = POLLOUT | if socket.is_stream() { POLLHUP } else { 0 };
                return Ok(Request {
                    descriptor: None,
                    events,
                    revents: ready & (events | POLLHUP),
                });
            }
            if files.character_device(fd).is_some() {
                return Ok(always_ready(events));
            }
            Err(refused)
        });
        for request in classified {
            requests.push(request?);
        }
    }
    let mut interests = Vec::with_capacity(native);
    let mut delay = duration;
    for request in &requests {
        if request.revents != 0 {
            delay = Some(Duration::ZERO);
        }
        if let Some(descriptor) = &request.descriptor {
            interests.push(host::Interest {
                fd: descriptor.as_fd(),
                read: request.events & (POLLIN | POLLRDNORM | POLLRDHUP) != 0,
                write: request.events & (POLLOUT | POLLWRNORM) != 0,
            });
        }
    }
    // Local readiness can force a zero delay even for a positive timeout.
    // Charge elapsed time against the original request in that case too.
    let start = duration.filter(|d| !d.is_zero()).map(|_| Instant::now());
    // No guest or descriptor lock is held during the wait. The owned references
    // keep exactly the selected native descriptors alive, even if their numbers are reused.
    let result = host::poll(&interests, delay);
    // Restore even zero before classifying EINTR or writing aliased results.
    if let Some(mut remaining) = duration {
        if let Some(start) = start {
            remaining = remaining.saturating_sub(start.elapsed());
        }
        let mut bytes = [0; 16];
        bytes[..8].copy_from_slice(&remaining.as_secs().to_le_bytes());
        bytes[8..].copy_from_slice(&u64::from(remaining.subsec_nanos()).to_le_bytes());
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if space.accessible(timeout, 16, true)? {
            // SAFETY: the optional writeback of the raw Linux timeout is wholly guest-owned.
            let _ = unsafe { copy::write(timeout, &bytes) };
        }
    }
    let readiness = match result {
        Ok(ready) => ready,
        Err(error) if error.kind() == io::ErrorKind::Interrupted => return Ok(Err(-4)),
        Err(_) => return Err(Pending("espera nativa de descritores Unix indisponível")),
    };
    for (request, ready) in requests
        .iter_mut()
        .filter(|request| request.descriptor.is_some())
        .zip(readiness)
    {
        request.revents = (u16::from(ready.read) * POLLIN)
            | (u16::from(ready.write) * POLLOUT)
            | (u16::from(ready.error) * POLLERR)
            | (u16::from(ready.hangup) * POLLHUP)
            | (u16::from(ready.invalid) * POLLNVAL);
        // The host calls a peer that stopped sending hung up. On Linux there is
        // something to read, the end, and the socket can still write.
        if matches!(request.descriptor, Some(PollDescriptor::Inet(_))) {
            if ready.hangup && !ready.error {
                request.revents &= !POLLHUP;
                request.revents |= request.events & (POLLIN | POLLOUT | POLLRDHUP);
            }
            request.revents &= request.events | POLLERR | POLLHUP | POLLNVAL;
            // RDNORM and WRNORM follow the plain ones.
            if ready.read {
                request.revents |= request.events & POLLRDNORM;
            }
            if ready.write {
                request.revents |= request.events & POLLWRNORM;
            }
        }
    }
    Ok(Ok(requests.iter().map(|request| request.revents).collect()))
}
