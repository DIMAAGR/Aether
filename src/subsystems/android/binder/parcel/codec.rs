//! Validate layout before reserving or writing either private transport frame.
use super::*;
use crate::core::constants::android::memory::SHM_ALIGNMENT;
use crate::core::constants::units::KIB;

pub(crate) fn valid_transaction_flags(flags: u32, reply: bool) -> bool {
    // The Android Java receiver interprets FLAG_COLLECT_NOTED_APP_OPS.
    // It travels with a request and never changes the authority checks.
    const COLLECT_NOTED_APP_OPS: u32 = 0x02;
    let allowed = if reply {
        ACCEPT_FDS | STATUS_CODE
    } else {
        ONE_WAY | COLLECT_NOTED_APP_OPS | ACCEPT_FDS | CLEAR_BUF
    };
    flags & !allowed == 0
}

pub(in super::super) fn read_payload(mut stream: impl Read) -> io::Result<Vec<u8>> {
    let mut size = [0; 4];
    stream.read_exact(&mut size)?;
    let size = usize::try_from(u32::from_le_bytes(size)).map_err(|_| io::ErrorKind::InvalidData)?;
    if size > MAX_PARCEL {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; size];
    if let Err(error) = stream.read_exact(&mut bytes) {
        wipe(&mut bytes);
        return Err(error);
    }
    Ok(bytes)
}

pub(in super::super) fn payload_len(bytes: &[u8]) -> io::Result<u32> {
    if bytes.len() > MAX_PARCEL {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    u32::try_from(bytes.len()).map_err(|_| io::ErrorKind::InvalidInput.into())
}

pub(super) fn write_body(mut stream: impl Write, bytes: &[u8], len: u32) -> io::Result<()> {
    stream.write_all(&len.to_le_bytes())?;
    stream.write_all(bytes)
}

/// A received descriptor that must be a socket.
fn received_socket(stream: &UnixStream) -> io::Result<File> {
    use std::os::unix::fs::FileTypeExt;
    let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
    if !file.metadata()?.file_type().is_socket() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(file)
}

/// Parcel and bridge frames place this table on opposite sides of the payload.
pub(in super::super) fn read_offsets(mut stream: impl Read, count: usize) -> io::Result<Vec<u64>> {
    if count > MAX_OFFSETS {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if count == 0 {
        return Ok(Vec::new());
    }
    let mut table = [[0; 8]; MAX_OFFSETS];
    let table = &mut table[..count];
    stream.read_exact(table.as_flattened_mut())?;
    Ok(table.iter().copied().map(u64::from_le_bytes).collect())
}

pub(in super::super) fn encode_offsets(offsets: &[u64], table: &mut [u8]) {
    debug_assert_eq!(table.len(), size_of_val(offsets));
    for (slot, offset) in table.chunks_exact_mut(8).zip(offsets) {
        slot.copy_from_slice(&offset.to_le_bytes());
    }
}

pub(in super::super) fn read_parcel(mut stream: &UnixStream, flags: u32) -> io::Result<Parcel> {
    let mut header = [0; 2];
    stream.read_exact(&mut header)?;
    let count = usize::from(header[0]);
    let offsets = read_offsets(stream, count)?;
    let mut parcel = Parcel::new(read_payload(stream)?, offsets);
    parcel.clear = flags & CLEAR_BUF != 0;
    parcel.file = match header[1] {
        9 => {
            let mut pid = [0; 4];
            stream.read_exact(&mut pid)?;
            let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            if pid == [0; 4]
                || parcel.file_offset()? != Some(12)
                || parcel.bytes.len() != 36
                || parcel.bytes[..12] != [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]
                || !crate::platforms::memory::file::writable_shm(&file, 16 * KIB)?
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.region = Some(SharedRegion::Profile(u32::from_le_bytes(pid)));
            Some(Arc::new(file))
        }
        6 | 7 | 10 | 11 => {
            let mut size = [0; 8];
            stream.read_exact(&mut size)?;
            let size = u64::from_le_bytes(size);
            // SCM_RIGHTS follows the entire private envelope, including
            // the authenticated producer field in a drawing.
            let mut producer = [0; 4];
            if matches!(header[1], 7 | 11) {
                stream.read_exact(&mut producer)?;
            }
            let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            if !crate::android::graphics_allocator::valid_buffer_size(size)
                || parcel.file_offset()?.is_none()
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            use crate::platforms::memory::file::{readonly_shm, writable_shm};
            let length = size.next_multiple_of(SHM_ALIGNMENT);
            if matches!(header[1], 6 | 10) {
                let reader = unix_rights::receive_marked_descriptor(stream.as_fd())?;
                if !writable_shm(&file, length)? || !readonly_shm(&reader, length)? {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                parcel.graphics_reader = Some(reader);
                parcel.region = Some(SharedRegion::Graphics(size));
            } else {
                if !readonly_shm(&file, length)? {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                parcel.region = Some(SharedRegion::Drawing(size, u32::from_le_bytes(producer)));
            }
            if matches!(header[1], 10 | 11) {
                parcel.graphics_credit = Some(Arc::new(received_socket(stream)?));
            }
            Some(Arc::new(file))
        }
        5 => {
            let file = received_socket(stream)?;
            if parcel.file_offset()?.is_none() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.input_channel = true;
            Some(Arc::new(file))
        }
        12 | 14 => {
            let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            if !file.metadata()?.is_file() || parcel.file_offset()?.is_none() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.document = true;
            parcel.write_only = header[1] == 14;
            Some(Arc::new(file))
        }
        15 => {
            let file = unix_rights::receive_marked_file(stream.as_fd())?;
            if parcel.file_offset()?.is_none() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.provided = true;
            Some(Arc::new(file))
        }
        16 => {
            use std::os::unix::fs::FileTypeExt;
            let file = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            let kind = file.metadata()?.file_type();
            if !(kind.is_file() || kind.is_fifo()) || parcel.file_offset()?.is_none() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.shared = true;
            Some(Arc::new(file))
        }
        17 => {
            let socket = received_socket(stream)?;
            if parcel.file_offset()?.is_none() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.bridge = true;
            Some(Arc::new(socket))
        }
        13 if parcel.file_offset()?.is_none() => {
            parcel.withheld = true;
            None
        }
        3 => {
            parcel.check_tube()?;
            parcel.tube = Some([received_socket(stream)?, received_socket(stream)?]);
            None
        }
        // Private transport only. A reply has no Linux TF_CLEAR_BUF flag.
        // This tag confers no authority and cannot carry objects or files.
        8 if count == 0 => {
            parcel.clear = true;
            None
        }
        0 => None,
        4 => {
            let mut name = [0; 36];
            stream.read_exact(&mut name)?;
            let memory = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            if !crate::platforms::memory::file::readonly_shm(&memory, 16 * KIB)? {
                return Err(io::ErrorKind::InvalidData.into());
            }
            parcel.region = Some(SharedRegion::Settings(name));
            Some(Arc::new(memory))
        }
        2 => {
            let mut length = [0; 8];
            stream.read_exact(&mut length)?;
            let length = u64::from_le_bytes(length);
            let memory = unix_rights::receive_marked_descriptor(stream.as_fd())?;
            parcel.region = Some(SharedRegion::fonts(&memory, length)?);
            Some(Arc::new(memory))
        }
        1 => Some(Arc::new(
            unix_rights::receive_marked_file(stream.as_fd())
                .map_err(|_| io::ErrorKind::InvalidData)?,
        )),
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    Ok(parcel)
}

fn parcel_kind(parcel: &Parcel) -> io::Result<u8> {
    if matches!(parcel.region, Some(SharedRegion::Graphics(_))) != parcel.graphics_reader.is_some()
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if parcel.graphics_credit.is_some()
        && !matches!(
            parcel.region,
            Some(SharedRegion::Graphics(_) | SharedRegion::Drawing(..))
        )
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let file_kind = if parcel.input_channel {
        Some(5)
    } else if parcel.document {
        Some(if parcel.write_only { 14 } else { 12 })
    } else if parcel.provided {
        Some(15)
    } else if parcel.bridge {
        Some(17)
    } else if parcel.shared {
        Some(16)
    } else {
        None
    };
    let kind = if let Some(kind) = file_kind {
        if parcel.file.is_none() || parcel.region.is_some() || parcel.tube.is_some() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        kind
    } else if parcel.withheld {
        if parcel.file.is_some() || parcel.region.is_some() || parcel.tube.is_some() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        13
    } else if parcel.tube.is_some() {
        parcel.check_tube()?;
        3
    } else {
        match (parcel.file.is_some(), parcel.region) {
            (false, None) if parcel.clear && parcel.offsets.is_empty() => 8,
            (false, None) => 0,
            (true, None) => 1,
            (true, Some(SharedRegion::Graphics(_))) => {
                if parcel.graphics_credit.is_some() {
                    10
                } else {
                    6
                }
            }
            (true, Some(SharedRegion::Drawing(..))) => {
                if parcel.graphics_credit.is_some() {
                    11
                } else {
                    7
                }
            }
            (true, Some(SharedRegion::Fonts(_))) => 2,
            (true, Some(SharedRegion::Profile(_))) => 9,
            (true, Some(SharedRegion::Settings(_))) => 4,
            (false, Some(_)) => return Err(io::ErrorKind::InvalidInput.into()),
        }
    };
    Ok(kind)
}

/// Finish local validation before the consumer can emit even the outer
/// transaction header. Metadata stays on the stack for this one call.
pub(in super::super) fn with_layout(
    parcel: &Parcel,
    emit: impl FnOnce(&[u8], u32, [&[u8]; 2]) -> io::Result<()>,
) -> io::Result<()> {
    let len = payload_len(&parcel.bytes)?;
    if parcel.offsets.len() > MAX_OFFSETS {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let header = [parcel.offsets.len() as u8, parcel_kind(parcel)?];
    // Count the same little-endian slices that will follow the payload.
    let wide;
    let word;
    let suffix: [&[u8]; 2] = match &parcel.region {
        Some(SharedRegion::Graphics(size) | SharedRegion::Fonts(size)) => {
            wide = size.to_le_bytes();
            [&wide, &[]]
        }
        Some(SharedRegion::Drawing(size, producer)) => {
            wide = size.to_le_bytes();
            word = producer.to_le_bytes();
            [&wide, &word]
        }
        Some(SharedRegion::Profile(pid)) => {
            word = pid.to_le_bytes();
            [&word, &[]]
        }
        Some(SharedRegion::Settings(name)) => [name, &[]],
        None => [&[], &[]],
    };
    if parcel.offsets.is_empty() {
        return emit(&header, len, suffix);
    }
    let mut table = [0; 2 + MAX_OFFSETS * size_of::<u64>()];
    let table = &mut table[..2 + parcel.offsets.len() * size_of::<u64>()];
    table[..2].copy_from_slice(&header);
    encode_offsets(&parcel.offsets, &mut table[2..]);
    emit(table, len, suffix)
}

/// Complete a frame fragment while its caller holds the stream direction.
/// Advancing by bytes, even across slice boundaries, prevents a short write
/// from duplicating data or letting a rights marker overtake the frame.
pub(in super::super) fn write_parts(
    mut stream: impl Write,
    parts: &mut [io::IoSlice<'_>],
) -> io::Result<()> {
    let mut remaining = parts;
    while !remaining.is_empty() {
        match stream.write_vectored(remaining) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => io::IoSlice::advance_slices(&mut remaining, n),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// The client reserves its exact frame before copying any bytes. The broker
/// uses the same layout but submits borrowed slices instead of building a Vec.
pub(in super::super) fn encode_parcel<W: Write>(
    parcel: &Parcel,
    output: impl FnOnce(usize) -> W,
) -> io::Result<()> {
    with_layout(parcel, |header, len, suffix| {
        let size = header.len()
            + size_of::<u32>()
            + parcel.bytes.len()
            + suffix[0].len()
            + suffix[1].len();
        let mut stream = output(size);
        stream.write_all(header)?;
        write_body(&mut stream, &parcel.bytes, len)?;
        for part in suffix {
            if !part.is_empty() {
                stream.write_all(part)?;
            }
        }
        Ok(())
    })
}
