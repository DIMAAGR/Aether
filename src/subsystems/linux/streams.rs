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
    if !matches!(fd, 1 | 2) && property.is_none() {
        return Ok(-EBADF);
    }
    let status = files.fcntl(fd, 3)?;
    if status < 0 || status & 3 == 0 {
        return Ok(-EBADF);
    }
    let stream = files.resolve_io(fd);
    if stream.is_none() && property.is_none() {
        return Ok(-EBADF);
    }
    drop(files);

    let space = SPACE.lock().unwrap_or_else(|p| p.into_inner());
    let ranges = if vectored {
        let mut vectors = vec![0; count as usize * IOVEC_SIZE];
        if !vectors.is_empty()
            && (!space.accessible(address as usize, vectors.len(), false)?
                || !copy::read(address as usize, &mut vectors))
        {
            return Ok(-EFAULT);
        }
        vectors
            .chunks_exact(IOVEC_SIZE)
            .map(|row| {
                let address = usize::from_le_bytes(row[..8].try_into().expect("iov_base"));
                let length = usize::from_le_bytes(row[8..].try_into().expect("iov_len"));
                (address, length)
            })
            .collect::<Vec<_>>()
    } else {
        vec![(address as usize, count as usize)]
    };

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
    let mut slices = Vec::with_capacity(ranges.len());
    for (address, length) in ranges {
        if length != 0
            && (!space.accessible(address, length, false)?
                || !copy::read(address, &mut bytes[start..start + length]))
        {
            return Ok(-EFAULT);
        }
        slices.push(start..start + length);
        start += length;
    }
    drop(space);

    super::scan_io::sample(fd, &bytes);
    #[cfg(feature = "runner-diagnostics")]
    if fd == 1 {
        super::diagnostics::sample_marker(&bytes);
    }

    let written = if let Some(property) = property {
        property.send_property(&bytes)
    } else if vectored {
        let slices: Vec<_> = slices
            .into_iter()
            .map(|r| IoSlice::new(&bytes[r]))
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
