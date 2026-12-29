//! Select a transport before interpreting guest arguments. FILES is released
//! before invoking the domain or copying across the guest memory boundary.
use super::{
    EACCES, EBADF, EBUSY, EFAULT, EINVAL, EIO, FILES, HAS_TRANSPORT, Pending, read_bytes, threads,
    write_bytes, write_read,
};
use crate::subsystems::android::binder::{ContextError, ContextNode, VERSION};

// linux/android/binder.h e asm-generic/ioctl.h, ARM64.
const BINDER_VERSION: u32 = 0xc004_6209;
const BINDER_SET_MAX_THREADS: u32 = 0x4004_6205;
const BINDER_SET_CONTEXT_MGR_EXT: u32 = 0x4018_620d;
const BINDER_GET_NODE_INFO_FOR_REF: u32 = 0xc018_620c;
const BINDER_WRITE_READ: u32 = 0xc030_6201;
const BINDER_THREAD_EXIT: u32 = 0x4004_6208;
const BINDER_ENABLE_ONEWAY_SPAM_DETECTION: u32 = 0x4004_6210;
const TCGETS: u32 = 0x5401;
const TIOCGWINSZ: u32 = 0x5413;
const ENOTTY: i64 = 25;
const EPERM: i64 = 1;

pub(in super::super) fn ioctl(args: [u64; 6]) -> Result<i64, Pending> {
    let [fd, request, address, ..] = args;
    let request = request as u32;
    // HIDL can configure its own open file. It must never enter the
    // session domain, even when the request is not one we implement.
    enum Scope {
        Local,
        Domain,
        Unknown,
    }
    let scope = match request {
        BINDER_VERSION | BINDER_SET_MAX_THREADS | BINDER_ENABLE_ONEWAY_SPAM_DETECTION => {
            Scope::Local
        }
        BINDER_GET_NODE_INFO_FOR_REF
        | BINDER_SET_CONTEXT_MGR_EXT
        | BINDER_WRITE_READ
        | BINDER_THREAD_EXIT => Scope::Domain,
        _ => Scope::Unknown,
    };
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(binder) = files.binder(fd as i32) else {
        // Preserve o diagnóstico de outros ioctls fora do perfil.
        if !files.binder_admitted() || matches!(scope, Scope::Unknown) {
            // What `isatty` asks of any descriptor. No guest has a terminal,
            // and the policy keeps the window size from what is not one.
            if matches!(request, TCGETS | TIOCGWINSZ) {
                let open = files.fcntl(fd as i32, 1).is_ok_and(|flags| flags >= 0);
                return Ok(match request {
                    _ if !open => -EBADF,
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
    if !matches!(scope, Scope::Local)
        && binder.lock().unwrap_or_else(|e| e.into_inner()).device()
            == crate::subsystems::android::binder::HW_DEVICE
    {
        return Ok(-EPERM);
    }
    let domain = if matches!(scope, Scope::Domain) {
        files.binder_domain()
    } else {
        None
    };
    drop(files);

    let address = address as usize;
    // read_bytes and write_bytes hold SPACE only across a checked copy.
    // write_read owns its own ranges. Thread exit needs no guest address.
    match request {
        BINDER_VERSION => Ok(if write_bytes(address, &VERSION.to_le_bytes())? {
            0
        } else {
            -EINVAL
        }),
        BINDER_SET_MAX_THREADS | BINDER_ENABLE_ONEWAY_SPAM_DETECTION => {
            let mut value = [0; 4];
            if !read_bytes(address, &mut value)? {
                return Ok(if request == BINDER_SET_MAX_THREADS {
                    -EINVAL
                } else {
                    -EFAULT
                });
            }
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
            if !read_bytes(address, &mut info)? {
                return Ok(-EFAULT);
            }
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
            // The domain call could have outlived the original mapping.
            Ok(if write_bytes(address, &info)? {
                0
            } else {
                -EFAULT
            })
        }
        BINDER_SET_CONTEXT_MGR_EXT => {
            let mut object = [0; 24];
            if !read_bytes(address, &mut object)? {
                return Ok(-EINVAL);
            }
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
        BINDER_WRITE_READ => write_read(address, &binder, domain.as_deref()),
        BINDER_THREAD_EXIT => {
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
