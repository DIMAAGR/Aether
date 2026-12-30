//! Byte transfers, mutations and locks. Do not hold the tables across a blocking wait.

use super::*;
use std::{os::fd::OwnedFd, sync::Arc};

pub(in super::super) fn available(fd: i32, address: usize) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let value = match files.available(fd)? {
        Ok(value) => value.to_le_bytes(),
        Err(errno) => return Ok(errno),
    };
    if !space.accessible(address, value.len(), true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: escrita na faixa RW de quatro bytes enquanto SPACE mantém a posse.
    Ok(if unsafe { copy::write(address, &value) } {
        0
    } else {
        -EFAULT
    })
}

/// What one read moves through the host at a time.
const READ_PART: u64 = crate::core::contracts::bytes::mebibytes(1);

/// A longer read goes in parts. Only a file is sure to have the next one: a
/// pipe or a socket answers with what it has, as Linux allows.
fn read_whole(args: [u64; 6], positional: bool) -> Result<i64, Pending> {
    let [fd, at, len, offset, ..] = args;
    let file = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_file(fd as i32);
    let mut total = 0;
    while total < len {
        let part = (len - total).min(READ_PART);
        // read(2) has only three arguments. Its fourth register is opaque,
        // including values that would overflow when advancing the next block.
        let position = if positional { offset + total } else { 0 };
        let result = read([fd, at + total, part, position, 0, 0], positional)?;
        if result < 0 {
            return Ok(if total > 0 { total as i64 } else { result });
        }
        total += result as u64;
        if result as u64 != part || !file {
            break;
        }
    }
    Ok(total as i64)
}

/// What read(2) acts on, with what the kind carries. A regular file and every
/// node that the table serves from memory are `Table`.
pub(in super::super) enum ReadSource {
    Socket(super::super::sockets::Route),
    /// The end, and the access mode it was opened with.
    Pipe(Arc<OwnedFd>, u32),
    /// The second field says that the call must not wait.
    Observer(Arc<super::super::inotify::Observer>, bool),
    Timer(Arc<super::super::timerfd::Timer>),
    Counter(Arc<super::super::eventfd::Counter>, bool),
    Table,
}

pub(in super::super) fn read(args: [u64; 6], positional: bool) -> Result<i64, Pending> {
    let [fd, at, len, offset, ..] = args;
    if positional && (offset as i64) < 0 {
        return Ok(-22);
    }
    let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    // One critical section decides what the number is and serves a file from
    // the table, so a close and a reuse cannot fall between the two.
    let file = files.is_file(fd as i32);
    let source = if file {
        files.readable(fd as i32).then_some(ReadSource::Table)
    } else {
        files.read_source(fd as i32)
    };
    let Some(source) = source else {
        return Ok(-EBADF);
    };
    if file && len > READ_PART {
        drop(files);
        drop(space);
        return read_whole(args, positional);
    }
    let part = len.min(READ_PART);
    match source {
        ReadSource::Socket(route) if !positional && route.has_read() => {
            drop(files);
            drop(space);
            // The socket cuts a long request by its own rule.
            return route.read(at, len);
        }
        ReadSource::Pipe(pipe, access) => {
            if access != 0 {
                return Ok(-EBADF);
            }
            if positional {
                return Ok(-29);
            }
            if part == 0 {
                return Ok(0);
            }
            if !space.accessible(at as usize, part as usize, true)? {
                return Ok(-EFAULT);
            }
            drop(files);
            drop(space);
            return super::super::fd_events::read_pipe(pipe.as_fd(), at as usize, part as usize);
        }
        // ESPIPE
        ReadSource::Observer(..) | ReadSource::Timer(_) | ReadSource::Counter(..) if positional => {
            return Ok(-29);
        }
        ReadSource::Observer(observer, nonblock) => {
            drop(files);
            drop(space);
            return observer.read(at as usize, part as usize, nonblock);
        }
        ReadSource::Timer(_) | ReadSource::Counter(..) if part < 8 => return Ok(-22),
        ReadSource::Timer(timer) => {
            if !space.accessible(at as usize, 8, true)? {
                return Ok(-EFAULT);
            }
            drop(files);
            drop(space);
            return timer.read(at as usize);
        }
        ReadSource::Counter(counter, false) => {
            drop(files);
            drop(space);
            return super::super::eventfd::wait_read(&counter, at as usize);
        }
        ReadSource::Socket(_) | ReadSource::Counter(..) | ReadSource::Table => {}
    }
    let len = part;
    if len == 0 {
        return Ok(0);
    }
    if !space.accessible(at as usize, len as usize, true)? {
        return Ok(-EFAULT);
    }
    if fd as i32 == 0
        && !positional
        && let Some(stream) = files.resolve_io(0)
    {
        drop(files);
        drop(space);
        return super::super::streams::read_stdin(&stream, at as usize, len as usize);
    }
    if !file {
        files.materialize(fd as i32, |node| node.render(&mut space))?;
    }
    let mut bytes = vec![0; len as usize];
    files.read(
        fd as i32,
        &mut bytes,
        positional.then_some(offset),
        |bytes| {
            // SAFETY: somente páginas RW publicadas para dados do convidado.
            // O lock impede desmapeamento durante a cópia.
            unsafe { copy::write(at as usize, bytes) }
        },
    )
}

pub(in super::super) fn private_unlink(args: [u64; 6]) -> Result<i64, Pending> {
    const REMOVE_DIRECTORY: u64 = 0x200;
    let flags = args[2] & 0xffff_ffff;
    if flags & !REMOVE_DIRECTORY != 0 {
        return Ok(-22);
    }
    with_path(args[1] as usize, args[0] as i32, |name| {
        if super::super::trace_enabled() {
            eprintln!("linux: unlinkat {:?}", String::from_utf8_lossy(name));
        }
        let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(outcome) = files.volume_remove(name, flags != 0)? {
            return Ok(outcome);
        }
        if let Some(errno) = files.unowned_change(name, Change::Remove) {
            return Ok(errno);
        }
        if flags != 0 {
            return Err(Pending("unlinkat: flags fora do perfil"));
        }
        if args[0] as i32 == -100 && !name.starts_with(b"/") {
            let Some(path) = super::super::runtime::child_of_cwd(name) else {
                return Ok(-13);
            };
            if !files.has_path(&path) {
                return Ok(-2);
            }
            return files.private_remove(&path);
        }
        files.private_remove(name)
    })
}

/// symlinkat and linkat: the volumes hold no links.
pub(in super::super) fn new_link(
    name: usize,
    directory: i32,
    change: Change,
) -> Result<i64, Pending> {
    with_path(name, directory, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        files
            .volume_link(name)?
            .or_else(|| files.unowned_change(name, change))
            .ok_or(Pending("link fora do volume de dados"))
    })
}

pub(in super::super) fn private_rename(args: [u64; 6], flags: u32) -> Result<i64, Pending> {
    if flags > 1 {
        return Err(Pending("renameat2: flags fora do perfil"));
    }
    with_path(args[1] as usize, args[0] as i32, |old| {
        with_path(args[3] as usize, args[2] as i32, |new| {
            let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(errno) = files.unowned_rename(old, new)? {
                return Ok(errno);
            }
            if let Some(outcome) = files.volume_rename(old, new, flags == 0)? {
                return Ok(outcome);
            }
            files.private_rename(old, new, flags == 0)
        })
    })
}

pub(in super::super) fn private_write(
    fd: i32,
    address: usize,
    count: u64,
    offset: Option<u64>,
) -> Result<i64, Pending> {
    // The kernel may write less than it was asked to.
    const MAX_WRITE: u64 = crate::core::contracts::bytes::mebibytes(1);
    let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let document = files.writable_document(fd);
    // writable_document already established a writable File under this lock.
    // Only other descriptions need classification by private/volume backing.
    if document.is_none() {
        let Some(file) = files.resource(fd).filter(|file| file.private_regular()) else {
            return Ok(-EBADF);
        };
        if (offset.is_some() || count > MAX_WRITE) && !file.in_volume() {
            if offset.is_some() {
                return Err(Pending("pwrite64 fora do volume de dados"));
            }
            return Ok(-27);
        }
    }
    if offset.is_some_and(|offset| offset > i64::MAX as u64) {
        return Ok(-22);
    }
    let count = count.min(MAX_WRITE);
    let mut bytes = vec![0; count as usize];
    if !bytes.is_empty()
        && (!space.accessible(address, bytes.len(), false)? || !copy::read(address, &mut bytes))
    {
        return Ok(-EFAULT);
    }
    if let Some(document) = document {
        return write_document(&document, &bytes, offset);
    }
    let written = match offset {
        Some(_) => files.volume_write(fd, &bytes, offset).unwrap_or(-EBADF),
        None => files.private_write(fd, &bytes),
    };
    if written > 0
        && let Some(inode) = files.written_search_header(fd)
    {
        space.materialize_header(inode)?;
    }
    Ok(written)
}

/// A document belongs to the user. The size is bounded by what a session
/// may leave on the disk, not by the private storage of the app.
const MAX_DOCUMENT: u64 = 1 << 30;

fn write_document(file: &std::fs::File, bytes: &[u8], offset: Option<u64>) -> Result<i64, Pending> {
    use std::{
        io::{Seek, Write},
        os::unix::fs::FileExt,
    };
    let failed = |error: std::io::Error| Ok(-crate::subsystems::linux::errno::of(&error));
    let at = match offset {
        Some(at) => at,
        None => match (&*file).stream_position() {
            Ok(at) => at,
            Err(error) => return failed(error),
        },
    };
    if at.saturating_add(bytes.len() as u64) > MAX_DOCUMENT {
        return Ok(-27);
    }
    let written = match offset {
        Some(at) => file.write_at(bytes, at),
        None => (&*file).write(bytes),
    };
    written.map_or_else(failed, |n| Ok(n as i64))
}

pub(in super::super) fn truncate(fd: i32, length: i64) -> Result<i64, Pending> {
    let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(document) = files.writable_document(fd) {
        return match u64::try_from(length) {
            Ok(size) if size <= MAX_DOCUMENT => (document.set_len(size))
                .map(|()| 0)
                .map_err(|_| Pending("ftruncate de documento recusado pelo host")),
            Ok(_) => Ok(-27),
            Err(_) => Ok(-22),
        };
    }
    let result = files
        .volume_truncate(fd, length)
        .ok_or(Pending("ftruncate fora do volume de dados"))?;
    if result == 0
        && let Some(key) = files.resized_search_array(fd)
    {
        space.materialize_array(key, length as u64)?;
    }
    Ok(result)
}

pub(in super::super) const GET_LOCK: u32 = 5;
pub(in super::super) const SET_LOCK: u32 = 6;
pub(in super::super) const WAIT_LOCK: u32 = 7;

/// F_GETLK, F_SETLK and F_SETLKW. The lock belongs to the guest process,
/// which is one process of the host. F_SETLKW (androidx ProcessLock, through
/// FileChannel.lock) returns at once when nothing conflicts, as on Linux. A
/// real wait would hold the descriptor table, so a conflict stays pending.
pub(in super::super) fn record_lock(fd: i32, command: u32, address: usize) -> Result<i64, Pending> {
    // struct flock: l_type and l_whence, then l_start, l_len and l_pid.
    let mut bytes = [0; 32];
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let ask = command == GET_LOCK;
    if !space.accessible(address, bytes.len(), ask)? || !copy::read(address, &mut bytes) {
        return Ok(-EFAULT);
    }
    let Some(lock) = decode_lock(&bytes) else {
        return Ok(-22);
    };
    let answer = files
        .volume_lock(fd, lock, ask)
        .ok_or(Pending("trava de arquivo fora do volume de dados"))?;
    let lock = match answer {
        Ok(lock) => lock,
        // EAGAIN or EACCES: F_SETLK's conflict, which F_SETLKW would wait out.
        Err(-11 | -13) if command == WAIT_LOCK => {
            return Err(Pending("F_SETLKW em conflito: espera não modelada"));
        }
        Err(errno) => return Ok(errno),
    };
    if !ask {
        return Ok(0);
    }
    encode_lock(&lock, &mut bytes);
    // SAFETY: SPACE keeps the validated guest range writable during the copy.
    Ok(if unsafe { copy::write(address, &bytes) } {
        0
    } else {
        -EFAULT
    })
}

pub(in super::super) fn decode_lock(bytes: &[u8; 32]) -> Option<RecordLock> {
    let half = |at: usize| i16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let long = |at: usize| i64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight bytes"));
    Some(RecordLock {
        kind: match half(0) {
            0 => LockKind::Shared,
            1 => LockKind::Exclusive,
            2 => LockKind::None,
            _ => return None,
        },
        whence: Some(half(2)).filter(|whence| (0..=2).contains(whence))?,
        start: long(8),
        length: long(16),
        pid: 0,
    })
}

fn encode_lock(lock: &RecordLock, bytes: &mut [u8; 32]) {
    let kind: i16 = match lock.kind {
        LockKind::Shared => 0,
        LockKind::Exclusive => 1,
        LockKind::None => 2,
    };
    bytes[..2].copy_from_slice(&kind.to_le_bytes());
    // Linux leaves everything else as it was when nothing is in the way.
    if lock.kind != LockKind::None {
        bytes[2..4].copy_from_slice(&lock.whence.to_le_bytes());
        bytes[8..16].copy_from_slice(&lock.start.to_le_bytes());
        bytes[16..24].copy_from_slice(&lock.length.to_le_bytes());
        bytes[24..28].copy_from_slice(&lock.pid.to_le_bytes());
    }
}
