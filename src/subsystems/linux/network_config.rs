//! Android netd configuration and UID membership. No program loading,
//! arbitrary map creation, host filesystem lookup or network data path.
use super::{FILES, Pending, SPACE, file_syscalls};
use crate::{android::netd::control::Request, platforms::memory::copy};
use std::io::ErrorKind;

use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Object {
    Configuration,
    Owners,
    Permissions,
}

pub(super) struct Handle {
    object: Object,
    pub(super) generation: u64,
    writer: AtomicBool,
}

impl Handle {
    pub(super) fn id(&self) -> u32 {
        (self.generation as u32 - 1) * 3 + 1 + self.object as u32
    }
    pub(super) fn new(generation: u64, object: Object) -> Self {
        Self {
            generation,
            object,
            writer: AtomicBool::new(false),
        }
    }
    pub(super) fn writable(&self) -> bool {
        self.writer.load(Ordering::Acquire)
    }
    pub(super) fn claim(&self) {
        self.writer.store(true, Ordering::Release);
    }
}

// The JNI requests F_OFD_SETLK on one byte at the object's real ID.
// Duplicate descriptors share their open description until the last close.
pub(super) fn lock(fd: i32, address: usize) -> Result<i64, Pending> {
    let mut bytes = [0; 32];
    if !load(address, &mut bytes)? {
        return Ok(-14);
    }
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let Some(handle) = files.network_config(fd) else {
        return Err(Pending("F_OFD_SETLK fora da configuração de netd"));
    };
    let Some(lock) = file_syscalls::decode_lock(&bytes) else {
        return Ok(-22);
    };
    if !matches!(
        lock.kind,
        crate::platforms::private_files::LockKind::Exclusive
    ) || lock.whence != 0
        || lock.start != i64::from(handle.id())
        || lock.length != 1
        || bytes[24..28] != [0; 4]
    {
        return Ok(-22);
    }
    let Some(domain) = files.binder_domain() else {
        return Ok(-19);
    };
    drop(files);
    if let Err(error) = domain.network_control(Request::Rules(handle.generation)) {
        return Ok(errno(error));
    }
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if !files
        .network_config(fd)
        .is_some_and(|current| std::sync::Arc::ptr_eq(&handle, &current))
    {
        return Ok(-9);
    }
    Ok(files.claim_network_writer(&handle))
}

const PATH: &[u8] = b"/sys/fs/bpf/netd_shared/map_netd_configuration_map";

fn load(at: usize, bytes: &mut [u8]) -> Result<bool, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    Ok(space.accessible(at, bytes.len(), false)? && copy::read(at, bytes))
}

fn store(at: usize, bytes: &[u8]) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(at, bytes.len(), true)? {
        return Ok(-14);
    }
    // SAFETY: the locked address space keeps the verified guest RW range
    // mapped for the duration of this bounded Mach copy.
    Ok(if unsafe { copy::write(at, bytes) } {
        0
    } else {
        -14
    })
}

fn word(ptr: usize) -> Result<Option<u32>, Pending> {
    let mut data = [0; 4];
    Ok(load(ptr, &mut data)?.then(|| u32::from_le_bytes(data)))
}

fn errno(e: std::io::Error) -> i64 {
    match e.kind() {
        ErrorKind::PermissionDenied => -13,
        ErrorKind::NotConnected => -19,
        ErrorKind::Unsupported => -95,
        ErrorKind::NotFound => -2,
        ErrorKind::StorageFull => -7,
        ErrorKind::InvalidInput => -22,
        _ => -5,
    }
}

pub(super) fn control([cmd, address, size, ..]: [u64; 6]) -> Result<i64, Pending> {
    let domain = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .binder_domain();
    let Some(domain) = domain.filter(|d| d.is_system_server()) else {
        return Ok(-38);
    };
    let mut attr = [0; 256];
    let used = match cmd {
        3 | 7 | 15 => 16,
        2 => 32,
        _ => 24,
    };
    if !(used..=256).contains(&size) {
        return Ok(-22);
    }
    if !load(address as usize, &mut attr[..size as usize])? {
        return Ok(-14);
    }
    if attr[used as usize..].iter().any(|&b| b != 0) {
        return Ok(-7);
    }
    let first = u64::from_le_bytes(attr[..8].try_into().unwrap());
    let second = u64::from_le_bytes(attr[8..16].try_into().unwrap());
    if cmd == 7 {
        return file_syscalls::with_path(first as usize, -100, |name| {
            let object = match name {
                PATH => Object::Configuration,
                b"/sys/fs/bpf/netd_shared/map_netd_uid_permission_map" => Object::Permissions,
                b"/sys/fs/bpf/netd_shared/map_netd_uid_owner_map" => Object::Owners,
                _ => return Ok(-38),
            };
            if second != 0 {
                return Ok(-22);
            }
            match domain.network_control(Request::Open) {
                Ok(generation) => {
                    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
                    Ok(files.publish_network_config(generation, object))
                }
                Err(error) => Ok(errno(error)),
            }
        });
    }
    let Some(handle) = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .network_config(first as i32)
    else {
        return Err(Pending("operação fora da configuração de netd"));
    };
    let g = handle.generation;
    if cmd == 15 {
        let len = (first >> 32) as usize;
        if !(16..=256).contains(&len) {
            return Ok(-22);
        }
        if let Err(e) = domain.network_control(Request::Rules(g)) {
            return Ok(errno(e));
        }
        // bpf_map_info prefix: object type, id, widths and maximum entries.
        let mut info = [0; 20];
        let (kind, width, limit) = match handle.object {
            Object::Configuration => (2, 4, 2u32),
            Object::Permissions => (1, 1, crate::android::netd::control::OWNER_LIMIT as u32),
            Object::Owners => (1, 8, crate::android::netd::control::OWNER_LIMIT as u32),
        };
        info[0] = kind;
        info[4..8].copy_from_slice(&handle.id().to_le_bytes());
        info[8] = 4;
        info[12] = width;
        info[16..].copy_from_slice(&limit.to_le_bytes());
        let count = len.min(info.len());
        let status = store(second as usize, &info[..count])?;
        if status != 0 {
            return Ok(status);
        }
        return store(address as usize + 4, &(count as u32).to_le_bytes());
    }
    if first >> 32 != 0 {
        return Ok(-22);
    }
    let value = u64::from_le_bytes(attr[16..24].try_into().unwrap()) as usize;
    if handle.object != Object::Configuration {
        let permissions = handle.object == Object::Permissions;
        let request = if cmd == 4 && second == 0 {
            if permissions {
                Request::FirstApp(g)
            } else {
                Request::FirstOwner(g)
            }
        } else {
            let Some(uid) = word(second as usize)? else {
                return Ok(-14);
            };
            match cmd {
                1 if permissions => Request::Permission(g, uid),
                4 if permissions => Request::NextApp(g, uid),
                1 => Request::Owner(g, uid),
                4 => Request::NextOwner(g, uid),
                2 | 3 if !handle.writable() => return Ok(-13),
                3 if permissions => Request::RemovePermission(g, uid),
                3 => Request::RemoveOwner(g, uid),
                2 => {
                    if attr[24..32] != [0; 8] {
                        return Ok(-95);
                    }
                    if permissions {
                        let mut mask = [0];
                        if !load(value, &mut mask)? {
                            return Ok(-14);
                        }
                        Request::SetPermission(g, uid, mask[0])
                    } else {
                        let mut owner = [0; 8];
                        if !load(value, &mut owner)? {
                            return Ok(-14);
                        }
                        if owner[..4] != [0; 4] {
                            return Ok(-95);
                        }
                        Request::SetOwner(
                            g,
                            uid,
                            u32::from_le_bytes(owner[4..].try_into().unwrap()),
                        )
                    }
                }
                _ => return Ok(-22),
            }
        };
        return match domain.network_control(request) {
            Ok(mask) if cmd == 1 && permissions => store(value, &[mask as u8]),
            Ok(rule) if cmd == 1 => store(value, &(rule << 32).to_le_bytes()),
            Ok(uid) if cmd == 4 => store(value, &(uid as u32).to_le_bytes()),
            Ok(_) => Ok(0),
            Err(e) => Ok(errno(e)),
        };
    }
    if cmd == 3 {
        return Ok(-22);
    }
    if cmd == 4 && second == 0 {
        if let Err(e) = domain.network_control(Request::Rules(g)) {
            return Ok(errno(e));
        }
        return store(value, &0u32.to_le_bytes());
    }
    let Some(key) = word(second as usize)? else {
        return Ok(-14);
    };
    if cmd == 4 {
        if let Err(e) = domain.network_control(Request::Rules(g)) {
            return Ok(errno(e));
        }
        return match key {
            0 => store(value, &1u32.to_le_bytes()),
            1 => Ok(-2),
            _ => store(value, &0u32.to_le_bytes()),
        };
    }
    if key > 1 {
        return Ok(if cmd == 2 { -7 } else { -2 });
    }
    if cmd == 1 {
        let request = if key == 0 {
            Request::Rules(g)
        } else {
            Request::Stats(g)
        };
        return match domain.network_control(request) {
            Ok(data) => store(value, &(data as u32).to_le_bytes()),
            Err(e) => Ok(errno(e)),
        };
    }
    if !handle.writable() {
        return Ok(-13);
    }
    match u64::from_le_bytes(attr[24..32].try_into().unwrap()) {
        0 | 2 => {}
        1 => return Ok(-17),
        _ => return Ok(-22),
    }
    let Some(data) = word(value)? else {
        return Ok(-14);
    };
    let request = if key == 0 {
        Request::SetRules(g, data)
    } else {
        Request::SelectStats(g, data)
    };
    Ok(domain
        .network_control(request)
        .map(|_| 0)
        .unwrap_or_else(errno))
}

#[cfg(test)]
mod tests {
    use super::super::descriptors::Descriptors;

    #[test]
    fn netd_writer_is_held_until_last_close_and_scoped_to_generation() {
        let mut files = Descriptors::new();
        let first = files.publish_network_config(1, super::Object::Configuration) as i32;
        let other = files.publish_network_config(1, super::Object::Configuration) as i32;
        let writer = files.network_config(first).unwrap();
        let reader = files.network_config(other).unwrap();
        assert!(files.resource(first).is_none());
        assert_eq!(files.claim_network_writer(&writer), 0);
        let duplicate = files.dup_record(first, 3, true).unwrap() as i32;
        assert!(files.network_config(duplicate).unwrap().writable());
        assert_eq!(files.close(first), 0);
        assert_eq!(files.claim_network_writer(&reader), -11);
        assert!(!reader.writable());
        let fresh = files.publish_network_config(2, super::Object::Configuration) as i32;
        assert_eq!(
            files.claim_network_writer(&files.network_config(fresh).unwrap()),
            0
        );
        assert_eq!(files.close(duplicate), 0);
        assert_eq!(files.claim_network_writer(&reader), 0);
        assert_eq!(files.close(other), 0);
        assert!(files.network_config(other).is_none());
    }
}
