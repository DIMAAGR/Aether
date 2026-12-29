//! Convert one BC_TRANSACTION or BC_REPLY from guest memory into a broker request.
//! Keep descriptor selection here so the file-table guard ends before submission.
//! The ioctl loop owns consumed bytes and queues the result for the calling thread.

use super::{
    Domain, EACCES, EFAULT, EINVAL, EIO, FILES, Pending, SharedRegion, Submission, read_bytes,
    threads, u64_field,
};
use crate::subsystems::android::binder::{
    MAX_OFFSETS, MAX_PARCEL, Parcel, valid_transaction_flags,
};

/// Whether the caller of this thread got a failure in place of the reply.
pub(super) fn refused_reply(domain: &Domain) -> Result<bool, Pending> {
    use crate::subsystems::android::binder::{FAILED_TRANSACTION, STATUS_CODE};
    let status = Parcel::new(FAILED_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
    Ok((domain.submit_parcel(threads::tid()?, true, 0, 0, STATUS_CODE, &status)).is_ok())
}

pub(super) fn submit_parcel(
    domain: &Domain,
    address: usize,
    reply: bool,
) -> Result<Result<Submission, i64>, Pending> {
    let mut transaction = [0; 64];
    if !read_bytes(address, &mut transaction)? {
        return Ok(Err(-EFAULT));
    }
    let code = u32::from_le_bytes(transaction[16..20].try_into().expect("código Binder"));
    let flags = u32::from_le_bytes(transaction[20..24].try_into().expect("flags Binder"));
    let data_size = u64_field(&transaction, 4);
    let handle = u32::from_le_bytes(transaction[..4].try_into().expect("handle Binder"));
    let offsets_size = u64_field(&transaction, 5);
    if !valid_transaction_flags(flags, reply)
        || offsets_size % 8 != 0
        || offsets_size > (MAX_OFFSETS * 8) as u64
        || data_size > MAX_PARCEL as u64
    {
        // Preserve rejection metadata without logging any guest parcel contents.
        eprintln!(
            "binder: parcel refused handle={handle} code={code} flags={flags:#x} bytes={data_size} offsets_bytes={offsets_size} reply={reply}"
        );
        return Err(Pending("parcel, flags ou alvo Binder fora do recorte"));
    }
    let mut parcel = Parcel::new(vec![0; data_size as usize], Vec::new());
    parcel.clear = flags & crate::subsystems::android::binder::CLEAR_BUF != 0;
    if !read_bytes(u64_field(&transaction, 6) as usize, &mut parcel.bytes)? {
        return Ok(Err(-EFAULT));
    }
    let mut table = vec![0; offsets_size as usize];
    if !read_bytes(u64_field(&transaction, 7) as usize, &mut table)? {
        return Ok(Err(-EFAULT));
    }
    parcel.offsets = table
        .chunks_exact(8)
        .map(|offset| u64::from_le_bytes(offset.try_into().unwrap()))
        .collect();
    use std::io::ErrorKind;
    // Most parcels carry no object, and then there is nothing to withhold.
    if !reply && !parcel.offsets.is_empty() && !domain.is_system_server() {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        parcel.withhold(
            |fd| matches!(files.shared_memory(fd), Some(Some(region)) if region.is_bitmap()),
        );
    }
    match parcel.file_offset() {
        Ok(Some(index)) => {
            let fd = i32::from_le_bytes(parcel.bytes[index + 8..index + 12].try_into().unwrap());
            let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(Some(region)) = files.shared_memory(fd) {
                let export = if !domain.is_system_server() {
                    if reply {
                        return Ok(Err(-EACCES));
                    }
                    region
                        .drawing(&parcel.bytes[..index])
                        .map(|(size, view)| (SharedRegion::Drawing(size, 0), view))
                } else if reply {
                    region
                        .settings_reader()
                        .map(|(name, view)| (SharedRegion::Settings(name), view))
                        .or_else(|| {
                            region
                                .profile()
                                .map(|(pid, view)| (SharedRegion::Profile(pid), view))
                        })
                } else {
                    region
                        .font_map()
                        .map(|(size, view)| (SharedRegion::Fonts(size), view))
                };
                let Some((kind, view)) = export else {
                    eprintln!(
                        "binder: denied region transfer code={code} index={index} reply={reply} bytes={data_size}"
                    );
                    return Ok(Err(-EACCES));
                };
                parcel.graphics_credit = region.graphics_credit();
                parcel.region = Some(kind);
                parcel.file = Some(view);
            } else if let Some((packet, blocking)) = files.unix_packets(fd) {
                if !reply
                    || !domain.is_system_server()
                    || blocking
                    || !parcel.window_channel().unwrap_or(false)
                {
                    eprintln!(
                        "binder: refused packet reply={reply} local={} blocking={blocking} fd_at={index} bytes={data_size} objects={:?}",
                        packet.local(),
                        parcel.offsets
                    );
                    return Ok(Err(-EACCES));
                }
                let Ok(channel) = packet.export_channel() else {
                    return Ok(Err(-EACCES));
                };
                parcel.input_channel = true;
                parcel.file = Some(std::sync::Arc::new(channel));
            } else {
                parcel.file = files.binder_file(fd);
                if parcel.file.is_none() && reply && !domain.is_system_server() {
                    // The broker lets it through only as the answer to
                    // `openFile` that the authority of this app asked.
                    parcel.file = files.private_reader(fd);
                    parcel.provided = parcel.file.is_some();
                }
                if parcel.file.is_none() && !domain.is_system_server() {
                    // The broker lets it through only to another app.
                    parcel.file = files.shareable(fd);
                    parcel.shared = parcel.file.is_some();
                }
                if parcel.file.is_none() {
                    let kind = files.shareable_refusal(fd);
                    eprintln!(
                        "binder: refused descriptor code={code} index={index} reply={reply} bytes={data_size} fd={fd} kind={kind}"
                    );
                    return Ok(Err(-EACCES));
                }
            }
        }
        Ok(None) => {}
        Err(error) if error.kind() == ErrorKind::Unsupported => {
            if reply {
                return Err(Pending("tipo de objeto Binder fora do recorte"));
            }
            // Objects sent together, as two files, that no contract needed yet.
            let kinds = parcel.offsets.iter().filter_map(|&at| {
                let kind = parcel.bytes.get(at as usize..at as usize + 4)?;
                Some(u32::from_le_bytes(kind.try_into().ok()?))
            });
            eprintln!(
                "binder: objects refused handle={handle} code={code} bytes={data_size} kinds={:x?}",
                kinds.collect::<Vec<_>>()
            );
            return Ok(Err(-EACCES));
        }
        Err(_) => return Ok(Err(-EINVAL)),
    }
    Ok(domain
        .submit_parcel(threads::tid()?, reply, handle, code, flags, &parcel)
        .map_or_else(
            |error| match error.kind() {
                // The kernel reports a dead target to the thread, not to the
                // ioctl. Whoever replies to a caller that left never learns it.
                ErrorKind::NotConnected if reply => Ok(Submission::Complete),
                ErrorKind::NotConnected => Ok(Submission::TargetDied),
                ErrorKind::PermissionDenied => {
                    eprintln!("binder: broker denied handle={handle} code={code} flags={flags:#x} reply={reply} bytes={data_size} offsets={:?}",parcel.offsets);
                    Err(-EACCES)
                }
                ErrorKind::InvalidInput => Err(-EINVAL),
                ErrorKind::WouldBlock => Err(-11),
                _ => Err(-EIO),
            },
            |()| Ok(Submission::Complete),
        ))
}
