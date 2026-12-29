//! Adaptação da UAPI Linux. Ponteiros convidados nunca atravessam o subsistema.
mod delivery;

use super::errno::{EACCES, EBADF, EFAULT, EINVAL};
use super::{FILES, Pending, SPACE, threads};
use crate::platforms::memory::copy;
use crate::subsystems::android::binder::{
    ContextError, ContextNode, Delivery, Domain, LooperCommand, MAX_OFFSETS, MAX_PARCEL, OpenFile,
    Parcel, STRONG, SharedRegion, Submission, VERSION, WEAK, valid_transaction_flags,
};
use std::{cell::Cell, sync::Mutex, time::Duration};

thread_local! {
    static HAS_TRANSPORT: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn detach(tid: i64) {
    if !HAS_TRANSPORT.replace(false) {
        return;
    }
    let domain = {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        files.binder_thread_exit(tid);
        files.binder_domain()
    };
    if let Some(domain) = domain {
        let _ = domain.thread_exit(tid);
    }
}

const BINDER_GET_NODE_INFO_FOR_REF: u32 = 0xc018_620c;
const BINDER_WRITE_READ: u32 = 0xc030_6201;
const BINDER_THREAD_EXIT: u32 = 0x4004_6208;
const BINDER_ENABLE_ONEWAY_SPAM_DETECTION: u32 = 0x4004_6210;
const BC_INCREFS_DONE: u32 = 0x4010_6308;
const BC_ACQUIRE_DONE: u32 = 0x4010_6309;
const BR_INCREFS: u32 = 0x8010_7207;
const BR_ACQUIRE: u32 = 0x8010_7208;
const BR_RELEASE: u32 = 0x8010_7209;
const BR_DECREFS: u32 = 0x8010_720a;
const BC_REGISTER_LOOPER: u32 = 0x630b;
const BR_SPAWN_LOOPER: u32 = 0x720d;
const BC_ENTER_LOOPER: u32 = 0x630c;
const BC_TRANSACTION: u32 = 0x4040_6300;
const BC_REPLY: u32 = 0x4040_6301;
const BC_FREE_BUFFER: u32 = 0x4008_6303;
const BC_INCREFS: u32 = 0x4004_6304;
const BC_ACQUIRE: u32 = 0x4004_6305;
const BC_RELEASE: u32 = 0x4004_6306;
const BC_DECREFS: u32 = 0x4004_6307;
const BC_REQUEST_DEATH_NOTIFICATION: u32 = 0x400c_630e;
const BC_CLEAR_DEATH_NOTIFICATION: u32 = 0x400c_630f;
const BC_DEAD_BINDER_DONE: u32 = 0x4008_6310;
const BR_NOOP: u32 = 0x720c;
const BR_DEAD_REPLY: u32 = 0x7205;
const BR_FAILED_REPLY: u32 = 0x7211;
const BR_DEAD_BINDER: u32 = 0x8008_720f;
const BR_CLEAR_DEATH_NOTIFICATION_DONE: u32 = 0x8008_7210;
const BR_TRANSACTION_COMPLETE: u32 = 0x7206;
const BR_TRANSACTION: u32 = 0x8040_7202;
const BR_TRANSACTION_SEC_CTX: u32 = 0x8048_7202;
const BR_REPLY: u32 = 0x8040_7203;
const BC_EXIT_LOOPER: u32 = 0x630d;
const BC_ACQUIRE_RESULT: u32 = 0x4004_6302;

// linux/android/binder.h e asm-generic/ioctl.h, ARM64.
const BINDER_VERSION: u32 = 0xc004_6209;
const BINDER_SET_MAX_THREADS: u32 = 0x4004_6205;
const BINDER_SET_CONTEXT_MGR_EXT: u32 = 0x4018_620d;
const TCGETS: u32 = 0x5401;
const TIOCGWINSZ: u32 = 0x5413;
const ENOTTY: i64 = 25;
const EBUSY: i64 = 16;
const EPERM: i64 = 1;
const EIO: i64 = 5;

pub(super) fn ioctl(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, request, address, ..] = args;
    let request = request as u32;
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(binder) = files.binder(fd as i32) else {
        // Preserve o diagnóstico de outros ioctls fora do perfil.
        if !files.binder_admitted()
            || !matches!(
                request,
                BINDER_VERSION
                    | BINDER_SET_MAX_THREADS
                    | BINDER_WRITE_READ
                    | BINDER_THREAD_EXIT
                    | BINDER_ENABLE_ONEWAY_SPAM_DETECTION
                    | BINDER_GET_NODE_INFO_FOR_REF
                    | BINDER_SET_CONTEXT_MGR_EXT
            )
        {
            // What `isatty` asks of any descriptor. No guest has a terminal,
            // and the policy keeps the window size from what is not one.
            if matches!(request, TCGETS | TIOCGWINSZ) {
                let open = files.fcntl(fd as i32, 1).is_ok_and(|flags| flags >= 0);
                return Ok(match request {
                    _ if !open => -super::errno::EBADF,
                    TCGETS => -ENOTTY,
                    _ => -EACCES,
                });
            }
            return Err(Pending("ioctl fora do contrato"));
        }
        return Ok(if files.fcntl(fd as i32, 1) == Ok(-EBADF) {
            -EBADF
        } else {
            -ENOTTY
        });
    };
    // Never route the HIDL descriptor into the session's /dev/binder domain.
    // The local HIDL process may configure its own open file and map its arena.
    if !matches!(
        request,
        BINDER_VERSION | BINDER_SET_MAX_THREADS | BINDER_ENABLE_ONEWAY_SPAM_DETECTION
    ) && binder.lock().unwrap_or_else(|e| e.into_inner()).device()
        == crate::subsystems::android::binder::HW_DEVICE
    {
        return Ok(-EPERM);
    }
    let domain = if matches!(
        request,
        BINDER_GET_NODE_INFO_FOR_REF
            | BINDER_SET_CONTEXT_MGR_EXT
            | BINDER_WRITE_READ
            | BINDER_THREAD_EXIT
    ) {
        files.binder_domain()
    } else {
        None
    };
    drop(files);

    let address = address as usize;
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    match request {
        BINDER_VERSION => {
            let version = VERSION.to_le_bytes();
            if !space.accessible(address, version.len(), true)? {
                return Ok(-EINVAL);
            }
            // SAFETY: SPACE conserva os quatro bytes graváveis até o fim da cópia.
            Ok(if unsafe { copy::write(address, &version) } {
                0
            } else {
                -EINVAL
            })
        }
        BINDER_SET_MAX_THREADS | BINDER_ENABLE_ONEWAY_SPAM_DETECTION => {
            let mut value = [0; 4];
            if !space.accessible(address, value.len(), false)? || !copy::read(address, &mut value) {
                return Ok(if request == BINDER_SET_MAX_THREADS {
                    -EINVAL
                } else {
                    -EFAULT
                });
            }
            drop(space);
            let value = u32::from_le_bytes(value);
            let mut binder = binder.lock().unwrap_or_else(|e| e.into_inner());
            if request == BINDER_SET_MAX_THREADS {
                binder.set_max_threads(value);
            } else {
                binder.set_oneway_spam_detection(value != 0);
            }
            Ok(0)
        }
        BINDER_GET_NODE_INFO_FOR_REF => {
            let mut info = [0; 24];
            if !space.accessible(address, info.len(), false)? || !copy::read(address, &mut info) {
                return Ok(-EFAULT);
            }
            drop(space);
            if info[4..].iter().any(|&b| b != 0) {
                return Ok(-EINVAL);
            }
            let Some(domain) = domain else {
                return Ok(-EPERM);
            };
            let handle = u32::from_le_bytes(info[..4].try_into().unwrap());
            let (strong, weak) = match domain.node_counts(handle) {
                Ok(counts) => counts,
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return Ok(-EPERM),
                Err(e) if e.kind() == std::io::ErrorKind::InvalidInput => return Ok(-EINVAL),
                Err(_) => return Ok(-EIO),
            };
            info[4..8].copy_from_slice(&strong.to_le_bytes());
            info[8..12].copy_from_slice(&weak.to_le_bytes());
            let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
            if !space.accessible(address, info.len(), true)? {
                return Ok(-EFAULT);
            }
            // SAFETY: SPACE pins the revalidated writable UAPI structure.
            Ok(if unsafe { copy::write(address, &info) } {
                0
            } else {
                -EFAULT
            })
        }
        BINDER_SET_CONTEXT_MGR_EXT => {
            let mut object = [0; 24];
            if !space.accessible(address, object.len(), false)? || !copy::read(address, &mut object)
            {
                return Ok(-EINVAL);
            }
            drop(space);
            let Some(domain) = domain else {
                return Ok(-EACCES);
            };
            let node = ContextNode {
                flags: u32::from_le_bytes(object[4..8].try_into().expect("flags Binder")),
                binder: u64::from_le_bytes(object[8..16].try_into().expect("ponteiro Binder")),
                cookie: u64::from_le_bytes(object[16..].try_into().expect("cookie Binder")),
            };
            match domain.install_context(node) {
                Ok(manager) => {
                    binder
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .hold_context(manager);
                    Ok(0)
                }
                Err(ContextError::Busy) => Ok(-EBUSY),
                Err(ContextError::Denied) => Ok(-EACCES),
                Err(ContextError::DifferentUid) => Ok(-EPERM),
                Err(ContextError::PolicyUnavailable) => Ok(-EIO),
            }
        }
        BINDER_WRITE_READ => {
            drop(space);
            write_read(address, &binder, domain.as_deref())
        }
        BINDER_THREAD_EXIT => {
            drop(space);
            let tid = threads::tid()?;
            HAS_TRANSPORT.set(false);
            if domain.is_some_and(|domain| domain.thread_exit(tid).is_err()) {
                return Ok(-EIO);
            }
            binder
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .thread_exit(tid);
            Ok(0)
        }
        _ => Err(Pending("ioctl Binder fora do recorte experimental")),
    }
}

fn u64_field(data: &[u8], field: usize) -> u64 {
    let offset = 8 * field;
    u64::from_le_bytes(
        data[offset..offset + 8]
            .try_into()
            .expect("campo Binder de 64 bits"),
    )
}

fn read_bytes(address: usize, bytes: &mut [u8]) -> Result<bool, Pending> {
    // An empty payload or offset table has no guest range to protect.
    if bytes.is_empty() {
        return Ok(true);
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    Ok(space.accessible(address, bytes.len(), false)? && copy::read(address, bytes))
}

fn write_bytes(address: usize, bytes: &[u8]) -> Result<bool, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, bytes.len(), true)? {
        return Ok(false);
    }
    // SAFETY: SPACE preserves the validated writable guest range.
    Ok(unsafe { copy::write(address, bytes) })
}

fn write_read(
    address: usize,
    binder: &Mutex<OpenFile>,
    domain: Option<&Domain>,
) -> Result<i64, Pending> {
    let mut header = [0; 48];
    if !read_bytes(address, &mut header)?
        || !SPACE.lock().unwrap_or_else(|e| e.into_inner()).accessible(
            address,
            header.len(),
            true,
        )?
    {
        return Ok(-EFAULT);
    }
    let size = u64_field(&header, 0);
    let mut consumed = u64_field(&header, 1);
    let buffer = u64_field(&header, 2);
    if size.saturating_sub(consumed) > super::PAGE_SIZE as u64 {
        return Err(Pending(
            "buffer de comandos Binder acima do limite do perfil",
        ));
    }
    let tid = threads::tid()?;
    HAS_TRANSPORT.set(domain.is_some());
    let mut status = 0;
    let mut published = None;
    let mut last_command = None;
    while consumed < size {
        let Some(command_address) = buffer.checked_add(consumed) else {
            status = -EFAULT;
            break;
        };
        let mut command = [0; 4];
        if size - consumed < 4 || !read_bytes(command_address as usize, &mut command)? {
            status = -EFAULT;
            break;
        }
        let command = u32::from_le_bytes(command);
        last_command = Some(command);
        let Some(next) = (command_address as usize).checked_add(4) else {
            status = -EFAULT;
            break;
        };
        let payload = match command {
            BC_ENTER_LOOPER | BC_REGISTER_LOOPER | BC_EXIT_LOOPER => {
                if command == BC_ENTER_LOOPER
                    && let Some(domain) = domain
                    && domain.transport_looper_entered().is_err()
                {
                    status = -EIO;
                    break;
                }
                let operation = if command == BC_ENTER_LOOPER {
                    LooperCommand::Enter
                } else if command == BC_REGISTER_LOOPER {
                    LooperCommand::Register
                } else {
                    LooperCommand::Exit
                };
                binder
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .looper_command(tid, operation);
                0
            }
            BC_INCREFS_DONE | BC_ACQUIRE_DONE if size - consumed >= 20 => {
                let Some(domain) = domain else {
                    return Err(Pending("confirmação de nó exige domínio Binder"));
                };
                let mut pair = [0; 16];
                if !read_bytes(next, &mut pair)? {
                    status = -EFAULT;
                    break;
                }
                let kind = if command == BC_ACQUIRE_DONE {
                    STRONG
                } else {
                    WEAK
                };
                if let Err(error) =
                    domain.acknowledge(u64_field(&pair, 0), u64_field(&pair, 1), kind)
                {
                    status = if error.kind() == std::io::ErrorKind::InvalidInput {
                        -EINVAL
                    } else {
                        -EIO
                    };
                    break;
                }
                16
            }
            BC_ACQUIRE_RESULT => {
                status = -EINVAL;
                break;
            }
            BC_TRANSACTION | BC_REPLY if size - consumed >= 68 => {
                let Some(domain) = domain else {
                    return Err(Pending("transação Binder exige domínio admitido"));
                };
                let submission = match submit_parcel(domain, next, command == BC_REPLY)? {
                    Ok(submission) => submission,
                    // A refused call fails alone. An error of the ioctl would
                    // take the Binder of the whole thread with it.
                    Err(error) if error == -EACCES && command == BC_TRANSACTION => {
                        Submission::Refused
                    }
                    // `binder_send_failed_reply`: only who waits learns of it.
                    Err(error) if error == -EACCES && refused_reply(domain)? => {
                        Submission::Complete
                    }
                    Err(error) => {
                        status = error;
                        break;
                    }
                };
                binder
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .submissions
                    .entry(tid)
                    .or_default()
                    .push_back(submission);
                64
            }
            BC_FREE_BUFFER if size - consumed >= 12 => {
                let mut ptr = [0; 8];
                if !read_bytes(next, &mut ptr)? {
                    status = -EFAULT;
                    break;
                }
                let mut binder = binder.lock().unwrap_or_else(|e| e.into_inner());
                let receiver = binder.receiver().ok_or(Pending("arena Binder ausente"))?;
                let slot = match receiver.free_pointer(u64::from_le_bytes(ptr) as usize) {
                    Ok(slot) => slot,
                    Err(_) => {
                        status = -EINVAL;
                        break;
                    }
                };
                if let Some(domain) = domain
                    && domain.free_buffer(slot).is_err()
                {
                    status = -EIO;
                    break;
                }
                8
            }
            BC_INCREFS | BC_ACQUIRE | BC_RELEASE | BC_DECREFS if size - consumed >= 8 => {
                let Some(domain) = domain else {
                    return Err(Pending("referência Binder exige domínio admitido"));
                };
                let mut handle = [0; 4];
                if !read_bytes(next, &mut handle)? {
                    status = -EFAULT;
                    break;
                }
                let operation = (command - BC_INCREFS + 1) as u8;
                let handle = u32::from_le_bytes(handle);
                if let Err(error) = domain.change_reference(handle, operation) {
                    status = if error.kind() == std::io::ErrorKind::InvalidInput {
                        -EINVAL
                    } else {
                        -EIO
                    };
                    break;
                }
                4
            }
            BC_REQUEST_DEATH_NOTIFICATION | BC_CLEAR_DEATH_NOTIFICATION | BC_DEAD_BINDER_DONE => {
                let Some(domain) = domain else {
                    return Err(Pending(
                        "notificação de morte exige domínio Binder admitido",
                    ));
                };
                let mut data = [0; 12];
                let has_handle = command != BC_DEAD_BINDER_DONE;
                let payload = if has_handle { 12 } else { 8 };
                if size - consumed < 4 + payload as u64 || !read_bytes(next, &mut data[..payload])?
                {
                    status = -EFAULT;
                    break;
                }
                let handle = has_handle.then(|| u32::from_le_bytes(data[..4].try_into().unwrap()));
                let cookie = u64::from_le_bytes(data[payload - 8..payload].try_into().unwrap());
                if let Err(error) = domain.death_notification(
                    command == BC_REQUEST_DEATH_NOTIFICATION,
                    handle,
                    cookie,
                ) {
                    status = match error.kind() {
                        std::io::ErrorKind::InvalidInput => -EINVAL,
                        std::io::ErrorKind::WouldBlock => -11,
                        _ => -EIO,
                    };
                    break;
                }
                payload as u64
            }
            _ => return Err(Pending("comando de transação Binder fora do recorte")),
        };
        consumed += 4 + payload;
    }
    header[8..16].copy_from_slice(&consumed.to_le_bytes());
    if status < 0 {
        if super::trace_enabled()
            && let Some(command) = last_command
        {
            eprintln!(
                "binder: write stopped tid={tid} command={command:#x} consumed={consumed}/{size} errno={}",
                -status
            );
        }
        header[32..40].fill(0);
    } else if u64_field(&header, 3) != 0 {
        let Some(domain) = domain else {
            return Err(Pending("fila de recepção Binder fora do recorte"));
        };
        let size = u64_field(&header, 3);
        let consumed = u64_field(&header, 4);
        let buffer = u64_field(&header, 5);
        match receive_parcel(binder, domain, tid, buffer, size, consumed)? {
            Ok((count, buffer)) => {
                published = buffer;
                header[32..40].copy_from_slice(&count.to_le_bytes());
            }
            Err(errno) => status = errno,
        }
    }
    let written = write_bytes(address, &header);
    if !matches!(written, Ok(true))
        && let Some(buffer) = published.take()
    {
        publication_failed(binder, domain, buffer)?;
    }
    Ok(if written? { status } else { -EFAULT })
}

/// Whether the caller of this thread got a failure in place of the reply.
fn refused_reply(domain: &Domain) -> Result<bool, Pending> {
    use crate::subsystems::android::binder::{FAILED_TRANSACTION, STATUS_CODE};
    let status = Parcel::new(FAILED_TRANSACTION.to_le_bytes().to_vec(), Vec::new());
    Ok((domain.submit_parcel(threads::tid()?, true, 0, 0, STATUS_CODE, &status)).is_ok())
}

fn submit_parcel(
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
    if !reply && !domain.is_system_server() {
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

#[derive(Clone, Copy)]
struct PublishedBuffer {
    slot: u32,
    fds: [Option<i32>; 2],
}

enum Published {
    Parcel(PublishedBuffer),
    References,
}

type ReadResult = Result<(u64, Option<Published>), i64>;

fn publication_failed(
    binder: &Mutex<OpenFile>,
    domain: Option<&Domain>,
    published: Published,
) -> Result<(), Pending> {
    match published {
        Published::Parcel(buffer) => close_failed_delivery(binder, domain, buffer),
        // The authority has issued a native ownership transition. Continuing
        // after ambiguous delivery could expose an object without its retain.
        Published::References => return Err(Pending("entrega de posse Binder interrompida")),
    }
    Ok(())
}

// A waiting thread owns its slot until it has published the parcel or returned.
struct ReservedSlot<'a>(&'a Mutex<OpenFile>, u32);

impl Drop for ReservedSlot<'_> {
    fn drop(&mut self) {
        if let Some(receiver) = self.0.lock().unwrap_or_else(|e| e.into_inner()).receiver() {
            receiver.unreserve(self.1);
        }
    }
}

struct WaitingLooper<'a>(&'a Mutex<OpenFile>, i64);
impl Drop for WaitingLooper<'_> {
    fn drop(&mut self) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .waiting(self.1, false);
    }
}

fn receive_parcel(
    binder: &Mutex<OpenFile>,
    domain: &Domain,
    tid: i64,
    buffer: u64,
    size: u64,
    offset: u64,
) -> Result<ReadResult, Pending> {
    const RECORD_SIZE: u64 = 76;
    let prefix = if offset == 0 { 4 } else { 0 };
    if size.saturating_sub(offset) < prefix + RECORD_SIZE {
        return Err(Pending(
            "buffer de recepção Binder abaixo do mínimo do recorte",
        ));
    }
    let Some(address) = buffer.checked_add(offset) else {
        return Ok(Err(-EFAULT));
    };
    {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(address as usize, (prefix + RECORD_SIZE) as usize, true)? {
            return Ok(Err(-EFAULT));
        }
    }
    let mut output = Vec::with_capacity((prefix + RECORD_SIZE) as usize);
    if prefix != 0 {
        output.extend_from_slice(&BR_NOOP.to_le_bytes());
    }
    let completion = binder
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .submissions
        .get(&tid)
        .is_some_and(|pending| !pending.is_empty());
    let mut published = None;
    if completion {
        // IPCThreadState may drop the outgoing Parcel as soon as it sees COMPLETE.
        // Deliver this thread's pending acquisitions before that point.
        match domain.receive_parcel(tid, 0, true) {
            Ok(Some(Delivery::Node {
                binder,
                cookie,
                acquire,
                release,
            })) => {
                append_node(&mut output, binder, cookie, acquire, release);
                published = Some(Published::References);
            }
            Ok(None) => {
                let submission = binder
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .submissions
                    .get_mut(&tid)
                    .and_then(|pending| pending.pop_front());
                let command = match submission {
                    Some(Submission::TargetDied) => BR_DEAD_REPLY,
                    Some(Submission::Refused) => BR_FAILED_REPLY,
                    Some(Submission::Complete) | None => BR_TRANSACTION_COMPLETE,
                };
                output.extend_from_slice(&command.to_le_bytes());
            }
            _ => return Ok(Err(-EIO)),
        }
    } else {
        binder
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .waiting(tid, true);
        let waiting = WaitingLooper(binder, tid);
        let (reservation, delivery) = loop {
            let slot = {
                let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
                let mut file = binder.lock().unwrap_or_else(|e| e.into_inner());
                let receiver = file.receiver().ok_or(Pending("arena Binder não mapeada"))?;
                if receiver.full() {
                    return Ok(Err(-EBUSY));
                }
                let slot = receiver.reserve();
                if let Some(slot) = slot {
                    if !receiver.reserved_address(slot).is_some_and(|base| {
                        space.binder_receiver_at(base, &receiver.file, base - receiver.base)
                    }) {
                        receiver.unreserve(slot);
                        return Ok(Err(-EFAULT));
                    }
                }
                slot
            };
            let Some(slot) = slot else {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            };
            let reservation = ReservedSlot(binder, slot);
            match domain.receive_or_wait(tid, slot) {
                Ok(Some(Delivery::Wait(mut signal))) => {
                    use std::io::{ErrorKind, Read};
                    // Keep neither an arena reservation nor the RPC mutex
                    // while an idle Binder thread sleeps.
                    drop(reservation);
                    loop {
                        match signal.read(&mut [0]) {
                            Ok(0) => break,
                            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                            _ => return Ok(Err(-EIO)),
                        }
                    }
                }
                Ok(Some(delivery)) => break (reservation, delivery),
                Ok(None) => {}
                Err(_) => return Ok(Err(-EIO)),
            }
        };
        drop(waiting);
        let slot = reservation.1;
        match delivery {
            Delivery::Wait(_) => unreachable!("handled before publication"),
            Delivery::Node {
                binder,
                cookie,
                acquire,
                release,
            } => {
                append_node(&mut output, binder, cookie, acquire, release);
                published = Some(Published::References);
            }
            Delivery::DeadReply => output.extend_from_slice(&BR_DEAD_REPLY.to_le_bytes()),
            Delivery::Death(cookie) | Delivery::DeathCleared(cookie) => {
                let command = if matches!(delivery, Delivery::Death(_)) {
                    BR_DEAD_BINDER
                } else {
                    BR_CLEAR_DEATH_NOTIFICATION_DONE
                };
                output.extend_from_slice(&command.to_le_bytes());
                output.extend_from_slice(&cookie.to_le_bytes());
            }
            Delivery::Parcel(mut parcel) => {
                let mut buffer = PublishedBuffer {
                    slot,
                    fds: [None; 2],
                };
                if let Some([receive, send]) = parcel.parcel.tube.take() {
                    parcel
                        .parcel
                        .check_tube()
                        .map_err(|_| Pending("invalid BitTube reply"))?;
                    let packet = |file: std::fs::File| {
                        let fd = std::os::fd::OwnedFd::from(file);
                        crate::platforms::packet_stream::PacketStream::new(fd.into())
                            .map_err(|_| Pending("invalid BitTube socket"))
                    };
                    let pair = [packet(receive)?, packet(send)?];
                    let fds = FILES
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .publish_packet_pair(pair, 0o2004000)
                        .ok_or(Pending("limite de descritores BitTube"))?;
                    for (index, fd) in [16, 40].into_iter().zip(fds) {
                        parcel.parcel.bytes[index..index + 4].copy_from_slice(&fd.to_le_bytes());
                    }
                    buffer.fds = fds.map(Some);
                } else if let Some(file) = parcel.parcel.file.take() {
                    let index = parcel
                        .parcel
                        .file_offset()
                        .map_err(|_| Pending("tabela de objetos Binder inválida"))?
                        .map(|offset| offset + 8)
                        .ok_or(Pending("descritor Binder sem offset válido"))?;
                    let issued = if matches!(parcel.parcel.region, Some(SharedRegion::Graphics(_)))
                    {
                        let bytes = &parcel.parcel.bytes;
                        if index != 48 || bytes.len() != 96 || bytes[64..68] != 7i32.to_le_bytes() {
                            return Err(Pending("invalid graphics NativeHandle"));
                        }
                        Some(bytes[68..].try_into().unwrap())
                    } else {
                        None
                    };
                    let field = parcel
                        .parcel
                        .bytes
                        .get_mut(index..index.saturating_add(4))
                        .ok_or(Pending("descritor Binder fora do parcel"))?;
                    let native = std::sync::Arc::try_unwrap(file)
                        .map_err(|_| Pending("descritor Binder sem posse exclusiva"))?;
                    let fd = if parcel.parcel.input_channel {
                        let fd: std::os::fd::OwnedFd = native.into();
                        let channel = crate::platforms::packet_stream::PacketStream::new(fd.into())
                            .map_err(|_| Pending("invalid input channel socket"))?;
                        FILES
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .publish_input_channel(channel)
                    } else if parcel.parcel.document {
                        FILES
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .publish_document(native, parcel.parcel.write_only)
                            .map_err(|_| Pending("invalid document descriptor"))?
                    } else if parcel.parcel.bridge {
                        let end = super::sockets::Endpoint::received(native.into())
                            .map_err(|_| Pending("invalid file bridge"))?;
                        FILES
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .publish_stream(end, 0o2000000)
                    } else if parcel.parcel.shared {
                        FILES
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .publish_shared(native)
                            .map_err(|_| Pending("invalid shared descriptor"))?
                    } else if let Some(kind) = parcel.parcel.region {
                        let region = match kind {
                            SharedRegion::Graphics(size) => {
                                super::ashmem::Region::received_graphics(
                                    size,
                                    native,
                                    parcel
                                        .parcel
                                        .graphics_reader
                                        .take()
                                        .ok_or(Pending("missing graphics reader"))?,
                                    issued.ok_or(Pending("missing issued graphics layout"))?,
                                    parcel.parcel.graphics_credit.take(),
                                )
                            }
                            SharedRegion::Drawing(..) => {
                                return Err(Pending("drawing delivered to guest"));
                            }
                            SharedRegion::Fonts(size) => {
                                super::ashmem::Region::received_fonts(size, native)
                            }
                            SharedRegion::Profile(pid) => {
                                super::ashmem::Region::received_profile(pid, native)
                            }
                            SharedRegion::Settings(name) => {
                                super::ashmem::Region::received_settings(name, native)
                            }
                        }
                        .ok_or(Pending("invalid Binder region"))?;
                        FILES
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .publish_region(
                                region,
                                if matches!(
                                    kind,
                                    SharedRegion::Graphics(_) | SharedRegion::Profile(_)
                                ) {
                                    2
                                } else {
                                    0
                                },
                            )
                    } else {
                        FILES
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .publish_transferred(vec![native], true)
                            .and_then(|fds| fds.first().copied())
                    }
                    .ok_or(Pending("limite de descritores Binder"))?;
                    field.copy_from_slice(&fd.to_le_bytes());
                    buffer.fds[0] = Some(fd);
                }
                let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
                let mut file = binder.lock().unwrap_or_else(|e| e.into_inner());
                let receiver = file.receiver().ok_or(Pending("arena Binder não mapeada"))?;
                let file_ref = receiver.file.clone();
                let start = receiver.base;
                let Some(mapped) = delivery::publication_pages(receiver.reserved_address(slot), |at| {
                    space.binder_receiver_at(at, &file_ref, at - start)
                }) else {
                    drop(file);
                    drop(space);
                    close_failed_delivery(binder, Some(domain), buffer);
                    return Ok(Err(-EFAULT));
                };
                let payload_len = parcel.parcel.bytes.len();
                // Retain the Vec in Parcel so Drop erases sensitive bytes
                // even if publication fails. A sensitive response carries
                // neither offsets nor security context requiring a resize.
                let payload = &mut parcel.parcel.bytes;
                let offsets_at = payload_len.next_multiple_of(8);
                let offset_size = (parcel.parcel.offsets.len() * 8) as u64;
                if offset_size != 0 {
                    payload.resize(offsets_at, 0);
                    for offset in &parcel.parcel.offsets {
                        payload.extend_from_slice(&offset.to_le_bytes());
                    }
                }
                let context_at = payload.len();
                payload.extend_from_slice(&parcel.security_context);
                let base = match receiver.publish(slot, payload, mapped) {
                    Ok(base) => base,
                    Err(error) => {
                        eprintln!(
                            "binder: publicação recusada slot={slot} bytes={payload_len} total={} offsets={} motivo={error}",
                            payload.len(),
                            offset_size / 8
                        );
                        drop(file);
                        drop(space);
                        close_failed_delivery(binder, Some(domain), buffer);
                        return Err(Pending("publicação do parcel indisponível"));
                    }
                };
                published = Some(Published::Parcel(buffer));
                let command = if parcel.reply {
                    BR_REPLY
                } else if parcel.security_context.is_empty() {
                    BR_TRANSACTION
                } else {
                    BR_TRANSACTION_SEC_CTX
                };
                output.extend_from_slice(&command.to_le_bytes());
                output.extend_from_slice(&parcel.binder.to_le_bytes());
                output.extend_from_slice(&parcel.cookie.to_le_bytes());
                output.extend_from_slice(&parcel.code.to_le_bytes());
                output.extend_from_slice(&parcel.flags.to_le_bytes());
                output.extend_from_slice(&parcel.pid.to_le_bytes());
                output.extend_from_slice(&parcel.uid.to_le_bytes());
                output.extend_from_slice(&(payload_len as u64).to_le_bytes());
                output.extend_from_slice(&offset_size.to_le_bytes());
                output.extend_from_slice(&(base as u64).to_le_bytes());
                let offsets_ptr = if offset_size == 0 {
                    0
                } else {
                    (base + offsets_at) as u64
                };
                output.extend_from_slice(&offsets_ptr.to_le_bytes());
                if command == BR_TRANSACTION_SEC_CTX {
                    output.extend_from_slice(&((base + context_at) as u64).to_le_bytes());
                }
            }
        }
    }
    // On work for a pool thread, Linux replaces the leading BR_NOOP.
    // Let libbinder create its own next thread before dispatching the call.
    let spawn = prefix != 0
        && (output[4..].starts_with(&BR_TRANSACTION.to_le_bytes())
            || output[4..].starts_with(&BR_TRANSACTION_SEC_CTX.to_le_bytes()))
        && binder
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .request_looper(tid);
    if spawn {
        output[..4].copy_from_slice(&BR_SPAWN_LOOPER.to_le_bytes());
    }
    let written = write_bytes(address as usize, &output);
    if spawn && !matches!(written, Ok(true)) {
        binder
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .cancel_spawn();
    }
    if !matches!(written, Ok(true))
        && let Some(buffer) = published.take()
    {
        publication_failed(binder, Some(domain), buffer)?;
    }
    Ok(if written? {
        Ok((offset + output.len() as u64, published))
    } else {
        Err(-EFAULT)
    })
}

fn append_node(bytes: &mut Vec<u8>, binder: u64, cookie: u64, acquire: u8, release: u8) {
    for (mask, kind, command) in [
        (acquire, WEAK, BR_INCREFS),
        (acquire, STRONG, BR_ACQUIRE),
        (release, STRONG, BR_RELEASE),
        (release, WEAK, BR_DECREFS),
    ] {
        if mask & kind != 0 {
            bytes.extend_from_slice(&command.to_le_bytes());
            bytes.extend_from_slice(&binder.to_le_bytes());
            bytes.extend_from_slice(&cookie.to_le_bytes());
        }
    }
}

fn close_failed_delivery(
    binder: &Mutex<OpenFile>,
    domain: Option<&Domain>,
    buffer: PublishedBuffer,
) {
    for fd in buffer.fds.into_iter().flatten() {
        FILES.lock().unwrap_or_else(|e| e.into_inner()).close(fd);
    }
    let mut file = binder.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(receiver) = file.receiver() {
        let _ = receiver.clear(buffer.slot);
    }
    if let Some(domain) = domain {
        let _ = domain.free_buffer(buffer.slot);
    }
}
