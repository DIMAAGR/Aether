use super::{
    FILES, PAGE_SIZE, Pending, SPACE,
    descriptors::{Change, CharacterDevice, FileResource, VolumeStatus},
    procfs,
};
use crate::platforms::{
    memory::copy,
    private_files::{LockKind, RecordLock},
};
use crate::subsystems::linux::errno::{EACCES, EBADF, EFAULT};
use std::os::fd::AsFd;

pub(super) fn with_path(
    at: usize,
    dir: i32,
    use_path: impl FnOnce(&[u8]) -> Result<i64, Pending>,
) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut buffer = [0u8; 4096];
    let mut used = 0;
    // PATH_MAX do Linux. Cada bloco fica em uma única página e a leitura
    // termina no primeiro NUL, inclusive no último byte de uma página.
    while used < buffer.len() {
        let Some(next) = at.checked_add(used) else {
            return Ok(-EFAULT);
        };
        let len = (PAGE_SIZE - next % PAGE_SIZE).min(buffer.len() - used);
        let block = &mut buffer[used..used + len];
        if !space.accessible(next, len, false)? || !copy::read(next, block) {
            return Ok(-EFAULT);
        }
        if let Some(n) = block.iter().position(|&b| b == 0) {
            drop(space);
            // Compact only after the first duplicate, including a pair
            // split across pages. Never change the offset of the next read.
            let mut end = used + n;
            if let Some(first) = buffer[..end].windows(2).position(|pair| pair == b"//") {
                let input = first + 2..end;
                end = first + 1;
                for i in input {
                    if buffer[i] != b'/' || buffer[end - 1] != b'/' {
                        buffer[end] = buffer[i];
                        end += 1;
                    }
                }
            }
            let name = &buffer[..end];
            if !name.is_empty() && name.first() != Some(&b'/') && dir != -100 {
                let child = FILES
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .directory_child(dir, name)?;
                return match child {
                    Ok(path) => use_path(&path),
                    Err(errno) => Ok(errno),
                };
            }
            return use_path(name);
        }
        used += len;
    }
    Ok(-36)
}

/// The twelve extended attribute calls of an app. Its files have the label
/// and nothing else, and keep nothing that it adds.
pub(super) fn app_attributes(number: u64, args: [u64; 6]) -> Result<i64, Pending> {
    const LABEL: &[u8] = b"security.selinux";
    const ENODATA: i64 = 61;
    const EOPNOTSUPP: i64 = 95;
    let answer = |label: Result<Option<Vec<u8>>, i64>, name: Option<&[u8]>| {
        let label = match label {
            Ok(label) => label,
            Err(errno) => return Ok(errno),
        };
        match (number, name) {
            // FUSE has no list here. It answers the label all the same.
            (11..=13, _) if label.is_none() => Ok(-EOPNOTSUPP),
            (11..=13, _) => copy_attribute(args[1] as usize, args[2], b"security.selinux\0"),
            (8..=10, Some(LABEL)) => {
                let label = label.unwrap_or_else(|| b"u:object_r:fuse:s0\0".to_vec());
                copy_attribute(args[2] as usize, args[3], &label)
            }
            (8..=10, _) => Ok(-ENODATA),
            (_, Some(LABEL)) => Ok(-EACCES),
            _ => Ok(-EOPNOTSUPP),
        }
    };
    let named = |name: Option<&[u8]>| {
        if matches!(number, 7 | 10 | 13 | 16) {
            let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            let label = files
                .volume_open_label(args[0] as i32)
                .ok_or(Pending("xattr de descritor fora do volume"))?;
            drop(files);
            return answer(label, name);
        }
        with_path(args[0] as usize, -100, |path| {
            let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            let label = match files.volume_label(path)? {
                Some(label) => label,
                None => {
                    let errno = files.unowned_change(path, Change::Attributes);
                    return match errno {
                        // Absent, or a change of what the app does not own.
                        Some(errno) if matches!(number, 5..=7 | 14..=16) || errno == -2 => {
                            Ok(errno)
                        }
                        _ => Err(Pending("xattr fora do volume do app")),
                    };
                }
            };
            drop(files);
            answer(label, name)
        })
    };
    if matches!(number, 11..=13) {
        return named(None);
    }
    with_path(args[1] as usize, -100, |name| named(Some(name)))
}

/// Linux setxattr(XATTR_CREATE) and getxattr for UserDataPreparer.
pub(super) fn user_serial(args: [u64; 6], create: bool) -> Result<i64, Pending> {
    let [path, key, address, size, flags, _] = args;
    let address = address as usize;
    with_path(path as usize, -100, |path| {
        with_path(key as usize, -100, |key| {
            if key != b"user.serial" {
                return Err(Pending("xattr fora do perfil do usuário"));
            }
            let mut serial = [0; 10];
            let input = if create {
                if flags as u32 != 1 || !(1..=10).contains(&size) {
                    return Err(Pending("setxattr fora da criação de serial"));
                }
                let bytes = &mut serial[..size as usize];
                let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
                if !space.accessible(address, bytes.len(), false)? || !copy::read(address, bytes) {
                    return Ok(-EFAULT);
                }
                if !bytes.iter().all(u8::is_ascii_digit)
                    || std::str::from_utf8(bytes)
                        .ok()
                        .and_then(|s| s.parse::<i32>().ok())
                        .is_none()
                {
                    return Ok(-22);
                }
                Some(&bytes[..])
            } else {
                None
            };
            let result = FILES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .volume_user_serial(path, input)?;
            let value = match result {
                Ok(value) => value,
                Err(errno) => return Ok(errno),
            };
            copy_attribute(address, size, &value)
        })
    })
}

pub(super) fn lsetxattr(args: [u64; 6]) -> Result<i64, Pending> {
    let [path, key, address, size, flags, _] = args;
    with_path(path as usize, -100, |path| {
        with_path(key as usize, -100, |key| {
            if key != b"security.selinux" || flags as u32 != 0 || !(1..=256).contains(&size) {
                return Err(Pending("lsetxattr outside SELinux profile"));
            }
            let mut buffer = [0; 256];
            let label = &mut buffer[..size as usize];
            {
                let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
                if !space.accessible(address as usize, label.len(), false)?
                    || !copy::read(address as usize, label)
                {
                    return Ok(-EFAULT);
                }
            }
            FILES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .label_apk_stage(path, label)
        })
    })
}

/// lgetfilecon_raw reads the actual Android label without following symlinks.
pub(super) fn lgetxattr(args: [u64; 6]) -> Result<i64, Pending> {
    let [path, key, address, size, ..] = args;
    with_path(path as usize, -100, |path| {
        with_path(key as usize, -100, |key| {
            if key != b"security.selinux" {
                return Err(Pending("lgetxattr outside SELinux profile"));
            }
            let result = FILES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .apk_label(path)?;
            match result {
                Ok(value) => copy_attribute(address as usize, size, &value),
                Err(errno) => Ok(errno),
            }
        })
    })
}

fn copy_attribute(address: usize, size: u64, value: &[u8]) -> Result<i64, Pending> {
    if size == 0 || value.is_empty() {
        return Ok(value.len() as i64);
    }
    if size < value.len() as u64 {
        return Ok(-34); // ERANGE
    }
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, value.len(), true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: the exact guest destination remains writable under SPACE.
    Ok(if unsafe { copy::write(address, value) } {
        value.len() as i64
    } else {
        -EFAULT
    })
}

// UnixFileSystem.setLastModifiedTime0 passes two explicit timestamps via utimes.
pub(super) fn utimensat(args: [u64; 6]) -> Result<i64, Pending> {
    // Paths of the volume never end in a link, so AT_SYMLINK_NOFOLLOW changes
    // nothing. Without a path the call is futimens.
    const NO_FOLLOW: u32 = 0x100;
    let open_file = args[1] == 0;
    if (args[0] as i32 != -100) != open_file || args[3] as u32 & !NO_FOLLOW != 0 {
        return Err(Pending("utimensat fora do perfil de utimes"));
    }
    let mut bytes = [0; 32];
    if args[2] == 0 {
        for nanos in [8, 24] {
            bytes[nanos..nanos + 8].copy_from_slice(&UTIME_NOW.to_le_bytes());
        }
    } else {
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        let address = args[2] as usize;
        if !space.accessible(address, bytes.len(), false)? || !copy::read(address, &mut bytes) {
            return Ok(-EFAULT);
        }
    }
    let times = match explicit_times(bytes)? {
        Ok(times) => times,
        Err(errno) => return Ok(errno),
    };
    if open_file {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        return files
            .volume_set_open_times(args[0] as i32, times)
            .ok_or(Pending("futimens fora do volume de dados"));
    }
    with_path(args[1] as usize, -100, |path| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if files.volume_status(path)?.is_none()
            && let Some(errno) = files.unowned_change(path, Change::Attributes)
        {
            return Ok(errno);
        }
        files.volume_set_times(path, times)
    })
}

const UTIME_NOW: i64 = 0x3fff_ffff;
const UTIME_OMIT: i64 = 0x3fff_fffe;

fn explicit_times(bytes: [u8; 32]) -> Result<Result<std::fs::FileTimes, i64>, Pending> {
    use std::time::{Duration, UNIX_EPOCH};
    let mut times = [None; 2];
    for (out, pair) in times.iter_mut().zip(bytes.chunks_exact(16)) {
        let seconds = i64::from_le_bytes(pair[..8].try_into().unwrap());
        let nanos = i64::from_le_bytes(pair[8..].try_into().unwrap());
        match nanos {
            UTIME_NOW => {
                *out = Some(std::time::SystemTime::now());
                continue;
            }
            UTIME_OMIT => continue,
            _ => (),
        }
        if !(0..1_000_000_000).contains(&nanos) {
            return Ok(Err(-super::errno::EINVAL));
        }
        let base = if seconds < 0 {
            UNIX_EPOCH.checked_sub(Duration::from_secs(seconds.unsigned_abs()))
        } else {
            UNIX_EPOCH.checked_add(Duration::from_secs(seconds as u64))
        };
        *out = Some(
            base.and_then(|t| t.checked_add(Duration::from_nanos(nanos as u64)))
                .ok_or(Pending("instante fora do intervalo do host"))?,
        );
    }
    let mut set = std::fs::FileTimes::new();
    if let Some(accessed) = times[0] {
        set = set.set_accessed(accessed);
    }
    if let Some(modified) = times[1] {
        set = set.set_modified(modified);
    }
    Ok(Ok(set))
}

/// fchownat from the SystemServer under /data/system, as `FileUtils.setPermissions`
/// does after an AtomicFile commit (PackageManagerService.shutdown writes the
/// package usage with uid system and gid package_info). Aether keeps no group
/// for arbitrary private files: an existing file answers EPERM, which the
/// caller logs and survives, a missing one ENOENT. The package list keeps its
/// fchown by descriptor. Anything else stays out of the contract.
pub(super) fn system_file_owner(args: [u64; 6]) -> Result<i64, Pending> {
    const SYSTEM: u32 = 1000;
    const PACKAGE_INFO: u32 = 1032;
    const UNCHANGED: u32 = u32::MAX;
    let (uid, gid, flags) = (args[2] as u32, args[3] as u32, args[4]);
    if flags & !0x100 == 0 {
        let mut answered = None;
        let outcome = with_path(args[1] as usize, args[0] as i32, |name| {
            let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            answered = files.app_owner(name, uid, gid)?;
            Ok(answered.unwrap_or_default())
        })?;
        if outcome != 0 || answered.is_some() {
            return Ok(outcome);
        }
    }
    if args[0] as i32 != -100
        || flags != 0
        || ![SYSTEM, UNCHANGED].contains(&uid)
        || ![SYSTEM, PACKAGE_INFO, UNCHANGED].contains(&gid)
    {
        return Err(Pending("fchownat fora do contrato"));
    }
    with_path(args[1] as usize, args[0] as i32, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if !files
            .binder_domain()
            .is_some_and(|domain| domain.is_system_server())
            || !name.starts_with(b"/data/system/")
            || name[1..]
                .split(|byte| *byte == b'/')
                .any(|part| matches!(part, b"" | b"." | b".."))
        {
            return Err(Pending("fchownat fora do diretório de sistema admitido"));
        }
        Ok(if files.has_path(name) || files.by_path(name).is_some() {
            -1 // EPERM
        } else {
            -2 // ENOENT
        })
    })
}

pub(super) fn readonly_system_directory(args: [u64; 6], mkdir: bool) -> Result<i64, Pending> {
    with_path(args[1] as usize, args[0] as i32, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if super::trace_enabled() {
            eprintln!(
                "linux: {} {:?} mode={:#o}",
                if mkdir { "mkdirat" } else { "fchmodat" },
                String::from_utf8_lossy(name),
                args[2]
            );
        }
        let mode = args[2] as u32;
        let volume = if mkdir {
            files.volume_make_directory(name, mode)?
        } else {
            files.volume_set_mode(name, mode)?
        };
        if let Some(outcome) = volume {
            return Ok(outcome);
        }
        let change = if mkdir {
            Change::Directory
        } else {
            Change::Attributes
        };
        if let Some(errno) = files.unowned_change(name, change) {
            return Ok(errno);
        }
        // Linux walks a relative path from the working directory. A first
        // component that no guest view knows fails there with ENOENT, as for
        // GameManagerSettings' chmod of `AtomicFile[...]` (its toString()).
        if args[0] as i32 == -100 && !name.starts_with(b"/") {
            let first = name.split(|byte| *byte == b'/').next().unwrap_or_default();
            if let Some(path) = super::runtime::child_of_cwd(first)
                && !files.has_path(&path)
                && files.by_path(&path).is_none()
                && !matches!(files.filesystem_by_path(&path), Ok(Some(_)))
            {
                return Ok(-2);
            }
        }
        let root = b"/data/system";
        if !files
            .binder_domain()
            .is_some_and(|domain| domain.is_system_server())
            || !files.has_path(root)
            || !(name == root || name.starts_with(b"/data/system/"))
            || name[1..]
                .split(|byte| *byte == b'/')
                .any(|part| matches!(part, b"" | b"." | b".."))
        {
            eprintln!(
                "linux: alteração de {:?} fora do diretório admitido",
                String::from_utf8_lossy(name)
            );
            return Err(Pending("alteração fora do diretório de sistema admitido"));
        }
        if !mkdir
            && name == b"/data/system/users"
            && args[2] == 0o775
            && files
                .by_path(name)
                .is_some_and(|f| f.private_mode == Some(0o40775))
        {
            return Ok(0);
        }
        if files.has_path(name) {
            return Ok(if mkdir { -17 } else { -30 }); // EEXIST or EROFS
        }
        if !mkdir {
            return Ok(-2); // ENOENT
        }
        let parent = &name[..name.iter().rposition(|&b| b == b'/').unwrap()];
        let Some(parent) = files.by_path(parent) else {
            return Ok(-2);
        };
        if !parent
            .file
            .metadata()
            .map_err(|_| Pending("metadados do diretório indisponíveis"))?
            .is_dir()
        {
            return Ok(-20);
        }
        Ok(-30) // EROFS: only read-only resources have been projected.
    })
}

pub(super) fn openat(args: [u64; 6]) -> Result<i64, Pending> {
    with_path(args[1] as usize, args[0] as i32, |name| {
        let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pending) = files.unverified(name) {
            // A large font takes tens of milliseconds: other threads keep their files.
            // Two first opens at once only repeat the check.
            drop(files);
            let outcome = pending.check();
            files = FILES.lock().unwrap_or_else(|e| e.into_inner());
            match outcome {
                Ok(true) => files.verified(name),
                Ok(false) | Err(_) => eprintln!(
                    "linux: refused {:?}, content differs from its pin: {:?}",
                    String::from_utf8_lossy(name),
                    outcome.err()
                ),
            }
        }
        let result = match procfs::Node::at(name, &files) {
            Some(node) => files.open_proc(node, args[2] as u32),
            None if CharacterDevice::at(name) == Some(CharacterDevice::Null) => {
                files.open(name, args[2] as u32)
            }
            None => match files.volume_open(name, args[2] as u32, args[3] as u32) {
                Ok(Some(outcome)) => Ok(outcome),
                Ok(None) => match files.unowned_change(name, Change::Open(args[2] as u32)) {
                    Some(errno) => Ok(errno),
                    None => files
                        .private_open(name, args[2] as u32, args[3] as u32)
                        .unwrap_or_else(|| files.open(name, args[2] as u32)),
                },
                Err(pending) => Err(pending),
            },
        };
        drop(files);
        if super::trace_enabled() {
            eprintln!(
                "linux: openat {:?} flags={:#x} {result:?}",
                String::from_utf8_lossy(name),
                args[2]
            );
        }
        result
    })
}

pub(super) fn faccessat(args: [u64; 6]) -> Result<i64, Pending> {
    let mode = args[2] as u32;
    if mode & !7 != 0 {
        return Ok(-22);
    }
    with_path(args[1] as usize, args[0] as i32, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if files.admits_binder_path(name) {
            return Ok(if mode & 1 == 0 { 0 } else { -EACCES });
        }
        let resolved = files.data_lookup(name);
        let name = resolved.as_ref();
        if let Some(outcome) = files.volume_access(name, mode)? {
            return Ok(outcome);
        }
        let resource = files.by_path(name);
        if let Some(bits) = resource.and_then(|f| f.system_mode) {
            // UID 1000 accesses the immutable system partition as a non-owner.
            return Ok(if mode & !(bits & 7) == 0 { 0 } else { -EACCES });
        }
        if let Some(mode_bits) = resource.and_then(|f| f.private_mode) {
            // Private grants are owned by the authenticated system_server UID.
            return Ok(if mode & !(mode_bits >> 6) & 7 == 0 {
                0
            } else {
                -EACCES
            });
        }
        let device = CharacterDevice::at(name);
        if device == Some(CharacterDevice::Null) {
            return Ok(if mode & 1 == 0 { 0 } else { -EACCES });
        }
        // O dispositivo virtual corresponde ao gerador que atende getrandom.
        let exists =
            device.is_some() || procfs::Node::at(name, &files).is_some() || files.has_path(name);
        if !exists {
            return Ok(-2);
        }
        Ok(if mode & 3 == 0 { 0 } else { -EACCES })
    })
}

pub(super) fn fstat(fd: i32, address: usize) -> Result<i64, Pending> {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(device) = files.character_device(fd) {
        drop(files);
        return write_stat_bytes(&device.metadata(), address);
    }
    if let Some(node) = files.proc_node(fd) {
        drop(files);
        return write_stat_bytes(&node.metadata(), address);
    }
    if files.inet(fd).is_some() {
        drop(files);
        // S_IFSOCK with every permission, as sockfs has it.
        let mut status = [0; 128];
        status[8..16].copy_from_slice(&(fd as u64).to_le_bytes());
        status[16..20].copy_from_slice(&0o140777u32.to_le_bytes());
        status[20..24].copy_from_slice(&1u32.to_le_bytes());
        status[56..60].copy_from_slice(&4096u32.to_le_bytes());
        return write_stat_bytes(&status, address);
    }
    if let Some(Some(_)) = files.shared_memory(fd) {
        drop(files);
        return write_stat_bytes(&super::ashmem::metadata(), address);
    }
    let file = files.resource(fd).cloned();
    drop(files);
    let Some(file) = file else { return Ok(-EBADF) };
    if file.in_volume() {
        return write_status(file.volume_status(), address);
    }
    write_stat(&file, address, Some(fd))
}

/// Whether a descriptor is a file of the session's `/data` volume.
pub(super) fn in_volume(fd: i32) -> bool {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.resource(fd).is_some_and(|file| file.in_volume())
}

pub(super) fn fstatfs(fd: i32, address: usize) -> Result<i64, Pending> {
    let info = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .filesystem(fd)?;
    let Some(info) = info else { return Ok(-EBADF) };
    write_filesystem(address, &info)
}

pub(super) fn statfs(path: usize, address: usize) -> Result<i64, Pending> {
    with_path(path, -100, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(info) = files.volume_filesystem(name)? {
            drop(files);
            return match info {
                Ok(info) => write_filesystem(address, &info),
                Err(errno) => Ok(errno),
            };
        }
        let info = files.filesystem_by_path(name);
        drop(files);
        if info.is_err() {
            eprintln!(
                "linux: statfs {:?} sem metadados",
                String::from_utf8_lossy(name)
            );
        }
        let info = info?;
        let Some(info) = info else { return Ok(-2) };
        write_filesystem(address, &info)
    })
}

fn write_filesystem(address: usize, info: &[u8; 120]) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, info.len(), true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: buffer do convidado validado e mantido pelo lock.
    Ok(if unsafe { copy::write(address, info) } {
        0
    } else {
        -EFAULT
    })
}

pub(super) fn fstatat(args: [u64; 6]) -> Result<i64, Pending> {
    let flags = args[3] as u32;
    if flags & !(0x100 | 0x1000) != 0 {
        return Ok(-22);
    }
    // A relative child is checked against the open directory below.
    with_path(args[1] as usize, -100, |name| {
        if name.is_empty() && flags & 0x1000 != 0 {
            return fstat(args[0] as i32, args[2] as usize);
        }
        let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let mut child = None;
        if args[0] as i32 != -100 && !name.is_empty() && !name.starts_with(b"/") {
            if flags == 0x100 && files.in_apk_stage(args[0] as i32) {
                let status = files.apk_child_status(args[0] as i32, name)?;
                drop(files);
                return write_status(status, args[2] as usize);
            }
            match files.directory_child(args[0] as i32, name)? {
                Ok(path) => child = Some(path),
                Err(errno) => return Ok(errno),
            }
        }
        let name = child.as_deref().unwrap_or(name);
        let resolved = files.data_lookup(name);
        let name = resolved.as_ref();
        if let Some(device) = CharacterDevice::at(name) {
            drop(files);
            return write_stat_bytes(&device.metadata(), args[2] as usize);
        }
        if let Some(node) = procfs::Node::at(name, &files) {
            drop(files);
            return write_stat_bytes(&node.metadata(), args[2] as usize);
        }
        if flags & 0x100 != 0 && files.link(name).is_some() {
            return Err(Pending("metadados do próprio link fora do perfil"));
        }
        if let Some(status) = files.volume_status(name)? {
            drop(files);
            return write_status(status, args[2] as usize);
        }
        let file = files.by_path(name).cloned();
        let file = file.or_else(|| files.fetch_neighbor_code(name));
        drop(files);
        let Some(file) = file else { return Ok(-2) };
        write_stat(&file, args[2] as usize, None)
    })
}

pub(super) fn readlinkat(args: [u64; 6]) -> Result<i64, Pending> {
    let len = args[3] as i32;
    if len <= 0 {
        return Ok(-22);
    }
    with_path(args[1] as usize, args[0] as i32, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let Some(link) = files.link(name) else {
            if let Some(status) = files.volume_status(name)? {
                return Ok(status.map_or_else(|errno| errno, |_| -22));
            }
            return Ok(
                if files.has_path(name)
                    || procfs::Node::at(name, &files).is_some()
                    || CharacterDevice::at(name).is_some()
                {
                    -22
                } else {
                    -2
                },
            );
        };
        let link = link[..link.len().min(len as usize)].to_vec();
        drop(files);
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if !space.accessible(args[2] as usize, link.len(), true)? {
            return Ok(-EFAULT);
        }
        // SAFETY: buffer de dados RW publicado, mantido pelo lock durante a cópia.
        Ok(if unsafe { copy::write(args[2] as usize, &link) } {
            link.len() as i64
        } else {
            -EFAULT
        })
    })
}

fn write_stat(file: &FileResource, address: usize, fd: Option<i32>) -> Result<i64, Pending> {
    use std::os::unix::fs::MetadataExt;
    let stat = file
        .file
        .metadata()
        .map_err(|_| Pending("metadados do arquivo indisponíveis"))?;
    let (uid, gid) = file.owner.unwrap_or_else(|| (stat.uid(), stat.gid()));
    let mode = file
        .private_mode
        .or(file.system_mode)
        .unwrap_or(if stat.is_dir() { 0o40555 } else { 0o100444 });
    let links = if file.system_mode == Some(0o100644) {
        1
    } else {
        stat.nlink() as u32
    };
    let result = stat_bytes(&stat, (uid, gid), mode, links);
    let written = write_stat_bytes(&result, address)?;
    if let Some(fd) = fd.filter(|_| super::trace_enabled() && written == 0) {
        eprintln!("linux: fstat fd={fd} uid={uid} gid={gid}");
    }
    Ok(written)
}

fn write_status(status: Result<VolumeStatus, i64>, address: usize) -> Result<i64, Pending> {
    use std::os::unix::fs::MetadataExt;
    match status {
        Ok(status) => {
            let links = status.metadata.nlink() as u32;
            let bytes = stat_bytes(&status.metadata, status.owner, status.mode, links);
            write_stat_bytes(&bytes, address)
        }
        Err(errno) => Ok(errno),
    }
}

fn stat_bytes(
    stat: &std::fs::Metadata,
    (uid, gid): (u32, u32),
    mode: u32,
    links: u32,
) -> [u8; 128] {
    use std::os::unix::fs::MetadataExt;
    let mut result = [0u8; 128];
    // ABI asm-generic stat de 64 bits. Campos e padding são serializados
    // explicitamente. A identidade vem do mesmo arquivo aberto usado em mmap.
    for (offset, value) in [
        (0, stat.dev()),
        (8, stat.ino()),
        (32, stat.rdev()),
        (48, stat.size()),
        (64, stat.blocks()),
        (72, stat.atime() as u64),
        (80, stat.atime_nsec() as u64),
        (88, stat.mtime() as u64),
        (96, stat.mtime_nsec() as u64),
        (104, stat.ctime() as u64),
        (112, stat.ctime_nsec() as u64),
    ] {
        result[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }
    for (offset, value) in [
        (16, mode),
        (20, links),
        (24, uid),
        (28, gid),
        (56, stat.blksize() as u32),
    ] {
        result[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    result
}

fn write_stat_bytes(result: &[u8; 128], address: usize) -> Result<i64, Pending> {
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(address, result.len(), true)? {
        return Ok(-EFAULT);
    }
    // SAFETY: o destino é uma faixa RW do convidado e permanece mapeado
    // sob o lock até a conclusão da cópia Mach.
    Ok(if unsafe { copy::write(address, result) } {
        0
    } else {
        -EFAULT
    })
}

pub(super) fn available(fd: i32, address: usize) -> Result<i64, Pending> {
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
const READ_PART: u64 = 1024 * 1024;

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
        let result = read([fd, at + total, part, offset + total, 0, 0], positional)?;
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

pub(super) fn read(args: [u64; 6], positional: bool) -> Result<i64, Pending> {
    let [fd, at, len, offset, ..] = args;
    if positional && (offset as i64) < 0 {
        return Ok(-22);
    }
    if !positional && let Some(result) = super::sockets::inet::buffer([fd, at, len, 0, 0, 0], false)
    {
        return result;
    }
    if len > READ_PART {
        return read_whole(args, positional);
    }
    if !positional
        && let Some(result) =
            super::sockets::packets::try_read(fd as i32, at as usize, len as usize)
                .or_else(|| super::sockets::pair_io(fd as i32, at as usize, len, 0, false))
    {
        return result;
    }
    let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if !files.readable(fd as i32) {
        return Ok(-EBADF);
    }
    if let Some((pipe, access)) = files.pipe_end(fd as i32) {
        if access != 0 {
            return Ok(-EBADF);
        }
        if positional {
            return Ok(-29);
        }
        if len == 0 {
            return Ok(0);
        }
        if !space.accessible(at as usize, len as usize, true)? {
            return Ok(-EFAULT);
        }
        drop(files);
        drop(space);
        return super::fd_events::read_pipe(pipe.as_fd(), at as usize, len as usize);
    }
    if let Ok(observer) = files.observer(fd as i32) {
        if positional {
            return Ok(-29);
        }
        let nonblock = files.fcntl(fd as i32, 3)? as u32 & super::inotify::NONBLOCK != 0;
        drop(files);
        drop(space);
        return observer.read(at as usize, len as usize, nonblock);
    }
    if let Some(timer) = files.timer(fd as i32) {
        if positional {
            return Ok(-29);
        }
        if len < 8 {
            return Ok(-22);
        }
        if !space.accessible(at as usize, 8, true)? {
            return Ok(-EFAULT);
        }
        drop(files);
        drop(space);
        return timer.read(at as usize);
    }
    if let Some(counter) = files.event_counter(fd as i32) {
        if positional {
            return Ok(-29); // ESPIPE
        }
        if len < 8 {
            return Ok(-22);
        }
        if !files.nonblocking(fd as i32) {
            drop(files);
            drop(space);
            return super::eventfd::wait_read(&counter, at as usize);
        }
    }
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
        return super::streams::read_stdin(&stream, at as usize, len as usize);
    }
    files.materialize(fd as i32, |node| node.render(&mut space))?;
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

pub(super) fn private_unlink(args: [u64; 6]) -> Result<i64, Pending> {
    const REMOVE_DIRECTORY: u64 = 0x200;
    let flags = args[2] & 0xffff_ffff;
    if flags & !REMOVE_DIRECTORY != 0 {
        return Ok(-22);
    }
    with_path(args[1] as usize, args[0] as i32, |name| {
        if super::trace_enabled() {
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
            let Some(path) = super::runtime::child_of_cwd(name) else {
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
pub(super) fn new_link(name: usize, directory: i32, change: Change) -> Result<i64, Pending> {
    with_path(name, directory, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        files
            .volume_link(name)?
            .or_else(|| files.unowned_change(name, change))
            .ok_or(Pending("link fora do volume de dados"))
    })
}

pub(super) fn private_rename(args: [u64; 6], flags: u32) -> Result<i64, Pending> {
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

pub(super) fn private_write(
    fd: i32,
    address: usize,
    count: u64,
    offset: Option<u64>,
) -> Result<i64, Pending> {
    // The kernel may write less than it was asked to.
    const MAX_WRITE: u64 = 1024 * 1024;
    let mut space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let document = files.writable_document(fd);
    let Some(file) = files
        .resource(fd)
        .filter(|f| f.private_regular() || document.is_some())
    else {
        return Ok(-EBADF);
    };
    if let Some(document) = document {
        if offset.is_some_and(|offset| offset > i64::MAX as u64) {
            return Ok(-22);
        }
        let mut bytes = vec![0; count.min(MAX_WRITE) as usize];
        if !bytes.is_empty()
            && (!space.accessible(address, bytes.len(), false)? || !copy::read(address, &mut bytes))
        {
            return Ok(-EFAULT);
        }
        return write_document(&document, &bytes, offset);
    }
    if offset.is_some() && !file.in_volume() {
        return Err(Pending("pwrite64 fora do volume de dados"));
    }
    if offset.is_some_and(|offset| offset > i64::MAX as u64) {
        return Ok(-22);
    }
    if count > MAX_WRITE && !file.in_volume() {
        return Ok(-27);
    }
    let count = count.min(MAX_WRITE);
    let mut bytes = vec![0; count as usize];
    if !bytes.is_empty()
        && (!space.accessible(address, bytes.len(), false)? || !copy::read(address, &mut bytes))
    {
        return Ok(-EFAULT);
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

pub(super) fn truncate(fd: i32, length: i64) -> Result<i64, Pending> {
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

pub(super) const GET_LOCK: u32 = 5;
pub(super) const SET_LOCK: u32 = 6;
pub(super) const WAIT_LOCK: u32 = 7;

/// F_GETLK, F_SETLK and F_SETLKW. The lock belongs to the guest process,
/// which is one process of the host. F_SETLKW (androidx ProcessLock, through
/// FileChannel.lock) returns at once when nothing conflicts, as on Linux. A
/// real wait would hold the descriptor table, so a conflict stays pending.
pub(super) fn record_lock(fd: i32, command: u32, address: usize) -> Result<i64, Pending> {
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

pub(super) fn decode_lock(bytes: &[u8; 32]) -> Option<RecordLock> {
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

/// statx for regular files inside the integrity grant. The Linux mask reports
/// only the fields projected for this namespace. Birth time stays unspecified.
pub(super) fn statx_record(args: [u64; 6]) -> Result<i64, Pending> {
    use std::os::unix::fs::MetadataExt;
    let flags = args[2] as u32;
    if flags & !(0x100 | 0x1000 | 0x800) != 0 || args[3] & 0x80000000 != 0 {
        return Ok(-22);
    }
    with_path(args[1] as usize, args[0] as i32, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let file = if name.is_empty() && flags & 0x1000 != 0 {
            files.resource(args[0] as i32)
        } else {
            files.by_path(name)
        };
        let Some(file) = file else {
            return Ok(if name.is_empty() && flags & 0x1000 != 0 {
                -9
            } else {
                -2
            });
        };
        if !file.private_regular() && file.system_mode.is_none() {
            return Err(Pending("statx fora do recurso projetado"));
        }
        let supported = files.verity_capable(file);
        let (uid, gid) = file.owner.ok_or(Pending("statx sem dono privado"))?;
        let stat = file.file.metadata().map_err(|_| Pending("statx privado"))?;
        let mode = file
            .private_mode
            .or(file.system_mode)
            .expect("projected mode") as u16;
        let mut out = [0u8; 256];
        for (i, n) in [
            (0, 0x7ffu32),
            (4, stat.blksize() as u32),
            (
                16,
                if file.system_mode == Some(0o100644) {
                    1
                } else {
                    stat.nlink() as u32
                },
            ),
            (20, uid),
            (24, gid),
        ] {
            out[i..i + 4].copy_from_slice(&n.to_le_bytes());
        }
        out[28..30].copy_from_slice(&mode.to_le_bytes());
        for (i, n) in [
            (8, u64::from(file.is_sealed()) << 20),
            (32, stat.ino()),
            (40, stat.len()),
            (48, stat.blocks()),
            (56, u64::from(supported) << 20),
        ] {
            out[i..i + 8].copy_from_slice(&n.to_le_bytes());
        }
        for (i, sec, nsec) in [
            (64, stat.atime(), stat.atime_nsec()),
            (96, stat.ctime(), stat.ctime_nsec()),
            (112, stat.mtime(), stat.mtime_nsec()),
        ] {
            out[i..i + 8].copy_from_slice(&sec.to_le_bytes());
            out[i + 8..i + 12].copy_from_slice(&(nsec as u32).to_le_bytes());
        }
        // Darwin dev_t uses an 8-bit major and a 24-bit minor.
        for (i, dev) in [(128, stat.rdev()), (136, stat.dev())] {
            out[i..i + 4].copy_from_slice(&((dev >> 24) as u32).to_le_bytes());
            out[i + 4..i + 8].copy_from_slice(&((dev & 0xffffff) as u32).to_le_bytes());
        }
        drop(files);
        let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        let dst = args[4] as usize;
        if !space.accessible(dst, out.len(), true)? {
            return Ok(-EFAULT);
        }
        // SAFETY: SPACE protects the entire writable result until the copy finishes.
        Ok(if unsafe { copy::write(dst, &out) } {
            0
        } else {
            -EFAULT
        })
    })
}

pub(super) fn enable_verity(args: [u64; 6]) -> Result<i64, Pending> {
    let mut param = [0u8; 128];
    let space = SPACE.lock().unwrap_or_else(|e| e.into_inner());
    if !space.accessible(args[2] as usize, param.len(), false)?
        || !copy::read(args[2] as usize, &mut param)
    {
        return Ok(-EFAULT);
    }
    drop(space);
    if param[..12] != [1, 0, 0, 0, 1, 0, 0, 0, 0, 16, 0, 0] || param[12..].iter().any(|b| *b != 0) {
        return Ok(-22);
    }
    Ok(FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .enable_verity(args[0] as i32))
}

#[cfg(test)]
mod timestamp_tests {
    use super::*;

    #[test]
    fn utimensat_rejects_bad_memory_invalid_nanoseconds_and_unsupported_modes() {
        let args = [(-100_i32) as u32 as u64, 1, 1, 0, 0, 0];
        assert_eq!(utimensat(args), Ok(-EFAULT));
        let mut bytes = [0; 32];
        for offset in [8, 24] {
            for nanos in [-1_i64, 1_000_000_000] {
                bytes[offset..offset + 8].copy_from_slice(&nanos.to_le_bytes());
                assert_eq!(
                    explicit_times(bytes).unwrap().unwrap_err(),
                    -super::super::errno::EINVAL
                );
            }
            for special in [UTIME_NOW, UTIME_OMIT] {
                bytes[offset..offset + 8].copy_from_slice(&special.to_le_bytes());
                assert!(explicit_times(bytes).unwrap().is_ok());
            }
            bytes.fill(0);
        }
    }
}
