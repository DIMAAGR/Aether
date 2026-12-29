//! Escrita nas streams explicitamente herdadas pelo processo convidado.

use crate::subsystems::linux::errno::{EBADF, EFAULT};
use std::{
    fs::File,
    io::{IoSlice, Read, Write},
};

use super::{FILES, Pending, SPACE};
use crate::platforms::memory::copy;

const MAX_IOVECS: u64 = 1024;
const MAX_WRITE_SIZE: usize = 1024 * 1024;
const IOVEC_SIZE: usize = 16;

pub(super) fn write(args: [u64; 6], vectored: bool) -> Result<i64, Pending> {
    let [fd, address, count, ..] = args;
    if vectored && count > MAX_IOVECS {
        return Ok(-22);
    }

    let files = FILES.lock().unwrap_or_else(|p| p.into_inner());
    let fd = fd as i32;
    let property = files
        .unix_stream(fd)
        .filter(|stream| stream.is_property_service());
    let log = files.log_socket(fd);
    if files.character_device(fd) == Some(super::descriptors::CharacterDevice::Null)
        && files.fcntl(fd, 3)? & 3 != 0
    {
        drop(files);
        if !vectored {
            return Ok(count as i64);
        }
        return Ok(match vectors(address as usize, count)? {
            Ok(parts) => parts.iter().map(|(_, length)| *length as i64).sum(),
            Err(errno) => errno,
        });
    }
    if !files.is_stream(fd) && property.is_none() && log.is_none() {
        return Ok(-EBADF);
    }
    let status = files.fcntl(fd, 3)?;
    if status < 0 || status & 3 == 0 {
        return Ok(-EBADF);
    }
    let stream = files.resolve_io(fd);
    if stream.is_none() && property.is_none() && log.is_none() {
        return Ok(-EBADF);
    }
    drop(files);

    let space = SPACE.lock().unwrap_or_else(|p| p.into_inner());
    let decoded = if vectored {
        let mut vectors = vec![0; count as usize * IOVEC_SIZE];
        if !vectors.is_empty()
            && (!space.accessible(address as usize, vectors.len(), false)?
                || !copy::read(address as usize, &mut vectors))
        {
            return Ok(-EFAULT);
        }
        let ranges = vectors
            .chunks_exact(IOVEC_SIZE)
            .map(|row| {
                let address = usize::from_le_bytes(row[..8].try_into().expect("iov_base"));
                let length = usize::from_le_bytes(row[8..].try_into().expect("iov_len"));
                (address, length)
            })
            .collect::<Vec<_>>();
        Some(ranges)
    } else {
        None
    };
    let scalar = [(address as usize, count as usize)];
    let ranges = decoded.as_deref().unwrap_or(&scalar);

    let Some(total) = ranges
        .iter()
        .try_fold(0usize, |sum, (_, length)| sum.checked_add(*length))
    else {
        return Ok(-22);
    };
    if total > MAX_WRITE_SIZE {
        return Err(Pending("escrita em stream acima do limite do perfil"));
    }
    if property.is_some() && total > 512 {
        return Ok(-22);
    }

    let mut bytes = vec![0; total];
    let mut start = 0;
    for &(address, length) in ranges {
        if length != 0
            && (!space.accessible(address, length, false)?
                || !copy::read(address, &mut bytes[start..start + length]))
        {
            return Ok(-EFAULT);
        }
        start += length;
    }
    drop(space);

    if let Some(log) = log {
        log.send(&bytes);
        return Ok(total as i64);
    }
    super::scan_io::sample(fd, &bytes);
    #[cfg(feature = "runner-diagnostics")]
    if fd == 1 {
        super::diagnostics::sample_marker(&bytes);
    }

    let written = if let Some(property) = property {
        property.send_property(&bytes)
    } else if let Some(ranges) = decoded {
        // Preserve every segment, including empty ones. Only lengths are
        // needed now, and consuming the vector lets collect reuse its storage.
        let mut start = 0;
        let slices: Vec<_> = ranges
            .into_iter()
            .map(|(_, length)| {
                let part = IoSlice::new(&bytes[start..start + length]);
                start += length;
                part
            })
            .collect();
        (&*stream.expect("stream herdada")).write_vectored(&slices)
    } else {
        (&*stream.expect("stream herdada")).write(&bytes)
    };
    match written {
        Ok(n) => Ok(n as i64),
        Err(e) => match e.kind() {
            std::io::ErrorKind::Interrupted => Ok(-4),
            std::io::ErrorKind::WouldBlock => Ok(-11),
            std::io::ErrorKind::BrokenPipe => Ok(-32),
            _ => Err(Pending("escrita em stream recusada pelo host")),
        },
    }
}

/// The parts of an `iovec` array, or the errno.
fn vectors(address: usize, count: u64) -> Result<Result<Vec<(usize, u64)>, i64>, Pending> {
    if count > MAX_IOVECS {
        return Ok(Err(-22));
    }
    let mut bytes = vec![0; count as usize * IOVEC_SIZE];
    let space = SPACE.lock().unwrap_or_else(|p| p.into_inner());
    if !bytes.is_empty()
        && (!space.accessible(address, bytes.len(), false)? || !copy::read(address, &mut bytes))
    {
        return Ok(Err(-EFAULT));
    }
    let word = |row: &[u8]| u64::from_le_bytes(row.try_into().expect("iovec"));
    Ok(Ok(bytes
        .chunks_exact(IOVEC_SIZE)
        .map(|row| (word(&row[..8]) as usize, word(&row[8..])))
        .filter(|(_, length)| *length != 0)
        .collect()))
}

/// `readv` and `preadv`. Only a file is sure to have the next part: a pipe or
/// a stream answers with the first one, as a short read.
pub(super) fn read_parts(args: [u64; 6], positional: bool) -> Result<i64, Pending> {
    let [fd, address, count, offset, ..] = args;
    let parts = match vectors(address as usize, count)? {
        Ok(parts) => parts,
        Err(errno) => return Ok(errno),
    };
    let file = {
        let files = FILES.lock().unwrap_or_else(|p| p.into_inner());
        let known = files.is_stream(fd as i32)
            || files.pipe_end(fd as i32).is_some()
            || files.inet(fd as i32).is_some();
        let file = files.is_file(fd as i32);
        if !files.readable(fd as i32) {
            return Ok(-super::errno::EBADF);
        }
        if !known && !file && parts.len() > 1 {
            return Err(Pending("readv de descritor sem fluxo de bytes"));
        }
        file
    };
    if parts.is_empty() {
        return super::file_syscalls::read([fd, 0, 0, offset, 0, 0], positional);
    }
    let mut total = 0;
    for (base, length) in parts {
        let at = offset + total as u64;
        let result = super::file_syscalls::read([fd, base as u64, length, at, 0, 0], positional)?;
        if result < 0 {
            return Ok(if total > 0 { total } else { result });
        }
        total += result;
        if result as u64 != length || !file {
            break;
        }
    }
    Ok(total)
}

/// `writev` to a file or a pipe, one part after the other as `writev` may
/// stop short. None for anything else.
pub(super) fn write_parts(args: [u64; 6]) -> Option<Result<i64, Pending>> {
    let [fd, address, count, ..] = args;
    let files = FILES.lock().unwrap_or_else(|p| p.into_inner());
    let known = files.pipe_end(fd as i32).is_some()
        || files.resolve_io(fd as i32).is_some()
        || files.inet(fd as i32).is_some();
    if files.is_stream(fd as i32) || !known {
        return None;
    }
    drop(files);
    let parts = match vectors(address as usize, count) {
        Ok(Ok(parts)) => parts,
        Ok(Err(errno)) => return Some(Ok(errno)),
        Err(pending) => return Some(Err(pending)),
    };
    let mut total = 0;
    for (base, length) in parts {
        let written = match super::dispatch::write_one(fd as i32, base, length) {
            Ok(written) => written,
            Err(pending) => return Some(Err(pending)),
        };
        if written < 0 {
            return Some(Ok(if total > 0 { total } else { written }));
        }
        total += written;
        if written as u64 != length {
            break;
        }
    }
    Some(Ok(total))
}

/// The supervisor's inherited stream follows the native open file description.
pub(super) fn read_stdin(mut stream: &File, address: usize, size: usize) -> Result<i64, Pending> {
    let mut bytes = vec![0; size];
    let count = match stream.read(&mut bytes) {
        Ok(count) => count,
        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => return Ok(-4),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(-11),
        Err(_) => return Err(Pending("leitura da entrada herdada recusada pelo host")),
    };
    if count == 0 {
        return Ok(0);
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, count, true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: SPACE keeps the confirmed writable range valid through the copy.
    Ok(if unsafe { copy::write(address, &bytes[..count]) } {
        count as i64
    } else {
        -EFAULT
    })
}
