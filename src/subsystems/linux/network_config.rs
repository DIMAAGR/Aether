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
    Cookies,
    DataSaver,
    Ingress,
    Interfaces,
    InterfaceStats,
    AppStats,
    StatsA,
    StatsB,
    CounterSet,
}

// BPF_OBJ_GET packs bpf_fd (must be zero) then file_flags after pathname.
const READ_ONLY_OPEN: u64 = 8 << 32; // BPF_F_RDONLY on little-endian arm64

impl Object {
    // BpfMapRO opens the selector and the UID/interface views directly. The Java map wrapper opens
    // without flags and must still acquire its shared OFD lock.
    pub(super) fn read_only(self, flags: u64) -> Option<bool> {
        match (self, flags) {
            (_, 0) => Some(false),
            (Self::AppStats | Self::InterfaceStats | Self::Configuration, READ_ONLY_OPEN) => {
                Some(true)
            }
            _ => None,
        }
    }
    fn shared(self) -> bool {
        matches!(
            self,
            Self::Cookies
                | Self::CounterSet
                | Self::Interfaces
                | Self::InterfaceStats
                | Self::AppStats
                | Self::StatsA
                | Self::StatsB
        )
    }
    fn measurement(self) -> bool {
        matches!(
            self,
            Self::InterfaceStats | Self::AppStats | Self::StatsA | Self::StatsB
        )
    }
}

pub(super) struct Handle {
    object: Object,
    pub(super) generation: u64,
    read_only: bool,
    locked: AtomicBool,
}

impl Handle {
    fn info(&self) -> [u8; 24] {
        // bpf_map_info prefix: object type, id, widths and maximum entries
        // and map_flags (no map-wide restrictions, distinct from FD flags).
        let mut info = [0; 24];
        let (kind, width, limit) = match self.object {
            Object::Configuration => (2, 4, 2u32),
            Object::DataSaver => (2, 1, 1),
            Object::Ingress => (1, 8, 100),
            Object::Interfaces => (1, 16, 1000),
            Object::InterfaceStats => (1, 32, 1000),
            Object::AppStats => (1, 32, 10000),
            Object::StatsA | Object::StatsB => (1, 32, 5000),
            Object::CounterSet => (1, 1, 4000),
            Object::Cookies => (1, 8, crate::android::netd::control::COOKIE_LIMIT),
            Object::Permissions => (1, 1, crate::android::netd::control::OWNER_LIMIT as u32),
            Object::Owners => (1, 8, crate::android::netd::control::OWNER_LIMIT as u32),
        };
        info[0] = kind;
        info[4..8].copy_from_slice(&self.id().to_le_bytes());
        info[8] = match self.object {
            Object::Cookies => 8,
            Object::Ingress | Object::StatsA | Object::StatsB => 16,
            _ => 4,
        };
        info[12] = width;
        info[16..20].copy_from_slice(&limit.to_le_bytes());
        info
    }

    pub(super) fn id(&self) -> u32 {
        (self.generation as u32 - 1) * crate::android::netd::control::OBJECT_COUNT
            + 1
            + self.object as u32
    }
    pub(super) fn new(generation: u64, object: Object, read_only: bool) -> Self {
        Self {
            generation,
            object,
            read_only,
            locked: AtomicBool::new(read_only),
        }
    }
    pub(super) fn writable(&self) -> bool {
        !self.read_only
            && (!self.object.shared() || self.object == Object::CounterSet)
            && self.locked.load(Ordering::Acquire)
    }
    pub(super) fn read_only(&self) -> bool {
        self.read_only
    }

    pub(super) fn stats_writer(&self) -> bool {
        self.object == Object::Configuration && self.writable()
    }

    pub(super) fn claim(&self) {
        self.locked.store(true, Ordering::Release);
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
    if handle.read_only {
        return Ok(-9);
    }
    let Some(lock) = file_syscalls::decode_lock(&bytes) else {
        return Ok(-22);
    };
    use crate::platforms::private_files::LockKind;
    let expected = if handle.object.shared() {
        LockKind::Shared
    } else {
        LockKind::Exclusive
    };
    if lock.kind != expected
        || lock.whence != 0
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
    // Shared views admit only F_RDLCK. An exclusive
    // acquisition on this object is rejected above for every participant.
    if handle.object.shared() {
        handle.claim();
        return Ok(0);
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

// r1 BpfUtils.h uses pfkey_release for its synchronization side effect.
// In this session there are no IP programs or packet producers. A read on
// the same netd lease serializes with all earlier selector updates. Never
// create or access a host key socket.
pub(super) fn synchronize_stats(domain: &crate::android::binder::Domain, generation: u64) -> i64 {
    if super::ip_available() || !domain.is_system_server() {
        return -95;
    }
    domain
        .network_control(Request::Stats(generation))
        .map(|_| 0)
        .unwrap_or_else(errno)
}

fn project_absent_ip(object: Object, cmd: u64, ip_available: bool) -> i64 {
    match cmd {
        4 if !ip_available => -2,
        1 if !ip_available && matches!(object, Object::Ingress | Object::Interfaces) => -2,
        _ => -95,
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
                b"/sys/fs/bpf/netd_shared/map_netd_iface_index_name_map" => Object::Interfaces,
                b"/sys/fs/bpf/netd_shared/map_netd_iface_stats_map" => Object::InterfaceStats,
                b"/sys/fs/bpf/netd_shared/map_netd_app_uid_stats_map" => Object::AppStats,
                b"/sys/fs/bpf/netd_shared/map_netd_stats_map_A" => Object::StatsA,
                b"/sys/fs/bpf/netd_shared/map_netd_stats_map_B" => Object::StatsB,
                b"/sys/fs/bpf/netd_shared/map_netd_uid_counterset_map" => Object::CounterSet,
                b"/sys/fs/bpf/netd_shared/map_netd_ingress_discard_map" => Object::Ingress,
                b"/sys/fs/bpf/netd_shared/map_netd_data_saver_enabled_map" => Object::DataSaver,
                b"/sys/fs/bpf/netd_shared/map_netd_cookie_tag_map" => Object::Cookies,
                b"/sys/fs/bpf/netd_shared/map_netd_uid_permission_map" => Object::Permissions,
                b"/sys/fs/bpf/netd_shared/map_netd_uid_owner_map" => Object::Owners,
                _ => return Ok(-38),
            };
            // With IP the interface/address policy and socket tag writers must
            // be backed by real grants before exposing either view.
            if (object.shared() || object == Object::Ingress) && super::sockets::ip_available() {
                return Ok(-95);
            }
            match domain.network_control(Request::Open) {
                Ok(generation) => {
                    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
                    Ok(files.publish_network_config(generation, object, second))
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
        let info = handle.info();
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
    if !handle.locked.load(Ordering::Acquire) {
        return Ok(-13);
    }
    if handle.object.measurement() || matches!(handle.object, Object::Interfaces | Object::Ingress)
    {
        if let Err(e) = domain.network_control(Request::Rules(g)) {
            return Ok(errno(e));
        }
        // With neither IP family admitted there are no granted interface
        // names, ingress destinations or live measurement records. Never
        // return a numeric zero for an unavailable counter or accept writes.
        let width = match handle.object {
            Object::Ingress | Object::StatsA | Object::StatsB => 16,
            _ => 4,
        };
        if (cmd != 4 || second != 0) && !load(second as usize, &mut [0; 16][..width])? {
            return Ok(-14);
        }
        return Ok(project_absent_ip(
            handle.object,
            cmd,
            super::sockets::ip_available(),
        ));
    }
    if handle.object == Object::Cookies {
        if matches!(cmd, 2 | 3) {
            return Ok(-95);
        }
        let request = if cmd == 4 && second == 0 {
            Request::FirstCookie(g)
        } else {
            let mut key = [0; 8];
            if !load(second as usize, &mut key)? {
                return Ok(-14);
            }
            let cookie = u64::from_le_bytes(key);
            if cmd == 4 {
                Request::NextCookie(g, cookie)
            } else {
                Request::CookieTag(g, cookie)
            }
        };
        return match domain.network_control(request) {
            Ok(data) => store(value, &data.to_le_bytes()),
            Err(e) => Ok(errno(e)),
        };
    }
    if handle.object == Object::CounterSet {
        let req = if cmd == 4 && second == 0 {
            Request::FirstForeground(g)
        } else {
            let Some(uid) = word(second as usize)? else {
                return Ok(-14);
            };
            match cmd {
                1 => Request::Foreground(g, uid),
                4 => Request::NextForeground(g, uid),
                3 => Request::ClearForeground(g, uid),
                2 => {
                    if attr[24..32] != [0; 8] {
                        return Ok(-95);
                    }
                    let mut set = [0];
                    if !load(value, &mut set)? {
                        return Ok(-14);
                    }
                    if set[0] != 1 {
                        return Ok(-22);
                    }
                    Request::MarkForeground(g, uid)
                }
                _ => return Ok(-22),
            }
        };
        return match domain.network_control(req) {
            Ok(set) if cmd == 1 => store(value, &[set as u8]),
            Ok(uid) if cmd == 4 => store(value, &(uid as u32).to_le_bytes()),
            Ok(_) => Ok(0),
            Err(e) => Ok(errno(e)),
        };
    }
    if matches!(handle.object, Object::Owners | Object::Permissions) {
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
            0 if handle.object == Object::DataSaver => Ok(-2),
            0 => store(value, &1u32.to_le_bytes()),
            1 if handle.object == Object::Configuration => Ok(-2),
            _ => store(value, &0u32.to_le_bytes()),
        };
    }
    if key > u32::from(handle.object == Object::Configuration) {
        return Ok(if cmd == 2 { -7 } else { -2 });
    }
    if cmd == 1 {
        if handle.object == Object::DataSaver {
            return match domain.network_control(Request::DataSaver(g)) {
                Ok(flag) => store(value, &[flag as u8]),
                Err(e) => Ok(errno(e)),
            };
        }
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
    if handle.object == Object::DataSaver {
        let mut flag = [0];
        if !load(value, &mut flag)? {
            return Ok(-14);
        }
        return Ok(domain
            .network_control(Request::SetDataSaver(g, flag[0]))
            .map(|_| 0)
            .unwrap_or_else(errno));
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
    fn native_statistics_readers_cannot_upgrade_or_block_the_managed_writer() {
        use super::{Object::*, READ_ONLY_OPEN};
        let mut files = Descriptors::new();
        for (object, width) in [(Configuration, 4u32), (InterfaceStats, 32)] {
            let fd = files.publish_network_config(1, object, READ_ONLY_OPEN) as i32;
            assert!(fd > 0);
            let alias = files.dup_record(fd, 3, true).unwrap() as i32;
            assert_eq!(files.close(fd), 0);
            let reader = files.network_config(alias).unwrap();
            assert_eq!(files.fcntl(alias, 3), Ok(0));
            assert_eq!(&reader.info()[12..16], &width.to_le_bytes());
            assert_eq!(files.claim_network_writer(&reader), -9);
            assert!(!reader.writable() && !reader.stats_writer());
            if object == Configuration {
                let open = files.publish_network_config(1, Configuration, 0) as i32;
                let writer = files.network_config(open).unwrap();
                assert_eq!(reader.id(), writer.id());
                assert_eq!(files.claim_network_writer(&writer), 0);
                assert!(writer.stats_writer());
                assert!(!reader.writable());
                let second = files.publish_network_config(1, Configuration, 0) as i32;
                assert_eq!(
                    files.claim_network_writer(&files.network_config(second).unwrap()),
                    -11
                );
            }
            assert_eq!(files.close(alias), 0);
        }
    }

    #[test]
    fn uid_stats_read_only_view_cannot_claim_a_writer() {
        use super::Object::*;
        assert_eq!(AppStats.read_only(8 << 32), Some(true));
        assert_eq!(AppStats.read_only(0), Some(false));
        for other in [
            StatsA,
            StatsB,
            Owners,
            Permissions,
            Interfaces,
            Ingress,
            DataSaver,
            Cookies,
            CounterSet,
        ] {
            assert_eq!(other.read_only(8 << 32), None);
        }
        for flags in [1, 8, 16 << 32, 24 << 32, 1 | (8 << 32)] {
            assert_eq!(AppStats.read_only(flags), None);
        }
        let mut files = Descriptors::new();
        let fd = files.publish_network_config(1, AppStats, 8 << 32) as i32;
        let dup = files.dup_record(fd, 3, true).unwrap() as i32;
        assert_eq!(files.close(fd), 0);
        let handle = files.network_config(dup).unwrap();
        assert!(handle.locked.load(super::Ordering::Acquire));
        assert!(!handle.writable());
        let info = handle.info();
        assert_eq!(&info[8..12], &4u32.to_le_bytes());
        assert_eq!(&info[12..16], &32u32.to_le_bytes());
        assert_eq!(&info[16..20], &10000u32.to_le_bytes());
        assert_eq!(&info[20..], &[0; 4]);
        assert_eq!(files.close(dup), 0);
        assert!(files.network_config(dup).is_none());
    }

    #[test]
    fn netd_empty_inventory_never_returns_a_measurement() {
        use super::{Object::*, project_absent_ip};
        for object in [
            StatsA,
            StatsB,
            InterfaceStats,
            AppStats,
            Ingress,
            Interfaces,
        ] {
            assert_eq!(project_absent_ip(object, 4, false), -2);
            assert_eq!(project_absent_ip(object, 4, true), -95);
            assert_eq!(
                project_absent_ip(object, 1, false),
                if object.measurement() { -95 } else { -2 }
            );
            for command in [2, 3] {
                assert_eq!(project_absent_ip(object, command, false), -95);
            }
        }
        let cookie = super::Handle::new(1, Cookies, false);
        cookie.claim();
        assert!(!cookie.writable());
        assert!(Cookies.shared());
        assert!(!Ingress.shared());
    }

    #[test]
    fn netd_writer_is_held_until_last_close_and_scoped_to_generation() {
        let mut files = Descriptors::new();
        let first = files.publish_network_config(1, super::Object::Configuration, 0) as i32;
        let other = files.publish_network_config(1, super::Object::Configuration, 0) as i32;
        let writer = files.network_config(first).unwrap();
        let reader = files.network_config(other).unwrap();
        assert!(files.resource(first).is_none());
        assert_eq!(files.claim_network_writer(&writer), 0);
        let duplicate = files.dup_record(first, 3, true).unwrap() as i32;
        assert!(files.network_config(duplicate).unwrap().writable());
        assert_eq!(files.close(first), 0);
        assert_eq!(files.claim_network_writer(&reader), -11);
        assert!(!reader.writable());
        let fresh = files.publish_network_config(2, super::Object::Configuration, 0) as i32;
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
