//! Adaptação da UAPI Linux. Ponteiros convidados nunca atravessam o subsistema.
use super::errno::{EACCES, EBADF, EFAULT, EINVAL};
use super::{AddressSpace, FILES, Pending, SPACE, threads};
use crate::platforms::memory::copy;
use crate::subsystems::android::binder::{
    ContextError, ContextNode, LooperCommand, OpenFile, VERSION,
};

const BINDER_WRITE_READ: u32 = 0xc030_6201;
const BINDER_THREAD_EXIT: u32 = 0x4004_6208;
const BINDER_ENABLE_ONEWAY_SPAM_DETECTION: u32 = 0x4004_6210;
const BC_ENTER_LOOPER: u32 = 0x630c;
const BC_EXIT_LOOPER: u32 = 0x630d;
const BC_ACQUIRE_RESULT: u32 = 0x4004_6302;

// linux/android/binder.h e asm-generic/ioctl.h, ARM64.
const BINDER_VERSION: u32 = 0xc004_6209;
const BINDER_SET_MAX_THREADS: u32 = 0x4004_6205;
const BINDER_SET_CONTEXT_MGR_EXT: u32 = 0x4018_620d;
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
                    | BINDER_SET_CONTEXT_MGR_EXT
            )
        {
            return Err(Pending("ioctl fora do contrato"));
        }
        return Ok(if files.fcntl(fd as i32, 1) == Ok(-EBADF) {
            -EBADF
        } else {
            -ENOTTY
        });
    };
    let domain = if request == BINDER_SET_CONTEXT_MGR_EXT {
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
        BINDER_WRITE_READ => write_read(
            &space,
            address,
            &mut binder.lock().unwrap_or_else(|e| e.into_inner()),
        ),
        BINDER_THREAD_EXIT => {
            drop(space);
            binder
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .thread_exit(threads::tid()?);
            Ok(0)
        }
        _ => Err(Pending("ioctl Binder fora do recorte experimental")),
    }
}

fn u64_field(data: &[u8; 48], field: usize) -> u64 {
    let offset = 8 * field;
    u64::from_le_bytes(
        data[offset..offset + 8]
            .try_into()
            .expect("campo Binder de 64 bits"),
    )
}

fn write_read(space: &AddressSpace, address: usize, binder: &mut OpenFile) -> Result<i64, Pending> {
    // binder_write_read consiste em seis campos ARM64, sempre em little-endian.
    let mut header = [0; 48];
    if !space.accessible(address, header.len(), false)?
        || !space.accessible(address, header.len(), true)?
        || !copy::read(address, &mut header)
    {
        return Ok(-EFAULT);
    }
    let size = u64_field(&header, 0);
    let mut consumed = u64_field(&header, 1);
    let buffer = u64_field(&header, 2);
    if u64_field(&header, 3) != 0 {
        return Err(Pending("fila de recepção Binder fora do recorte"));
    }
    if size.saturating_sub(consumed) > super::PAGE_SIZE as u64 {
        return Err(Pending(
            "buffer de comandos Binder acima do limite do perfil",
        ));
    }
    let tid = threads::tid()?;
    let mut status = 0;
    while consumed < size {
        let Some(command_address) = buffer.checked_add(consumed) else {
            status = -EFAULT;
            break;
        };
        let mut command = [0; 4];
        if size - consumed < command.len() as u64
            || !space.accessible(command_address as usize, command.len(), false)?
            || !copy::read(command_address as usize, &mut command)
        {
            status = -EFAULT;
            break;
        }
        match u32::from_le_bytes(command) {
            BC_ENTER_LOOPER => binder.looper_command(tid, LooperCommand::Enter),
            BC_EXIT_LOOPER => binder.looper_command(tid, LooperCommand::Exit),
            // Este opcode histórico está definido na ABI; o driver Android o recusa.
            BC_ACQUIRE_RESULT => {
                status = -EINVAL;
                break;
            }
            _ => return Err(Pending("comando de transação Binder fora do recorte")),
        }
        consumed += command.len() as u64;
    }
    header[8..16].copy_from_slice(&consumed.to_le_bytes());
    if status < 0 {
        header[32..40].fill(0); // read_consumed após falha na escrita.
    }
    // SAFETY: SPACE conserva os 48 bytes graváveis validados acima.
    Ok(if unsafe { copy::write(address, &header) } {
        status
    } else {
        -EFAULT
    })
}
