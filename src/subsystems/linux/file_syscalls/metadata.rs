//! Metadata and filesystem projections for the namespace visible to this session.

use super::*;

/// The twelve extended attribute calls of an app. Its files have the label
/// and nothing else, and keep nothing that it adds.
pub(in super::super) fn app_attributes(number: u64, args: [u64; 6]) -> Result<i64, Pending> {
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
pub(in super::super) fn user_serial(args: [u64; 6], create: bool) -> Result<i64, Pending> {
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

pub(in super::super) fn lsetxattr(args: [u64; 6]) -> Result<i64, Pending> {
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
pub(in super::super) fn lgetxattr(args: [u64; 6]) -> Result<i64, Pending> {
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
pub(in super::super) fn utimensat(args: [u64; 6]) -> Result<i64, Pending> {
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

pub(super) const UTIME_NOW: i64 = 0x3fff_ffff;
pub(super) const UTIME_OMIT: i64 = 0x3fff_fffe;

pub(super) fn explicit_times(bytes: [u8; 32]) -> Result<Result<std::fs::FileTimes, i64>, Pending> {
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
            return Ok(Err(-super::super::errno::EINVAL));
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
pub(in super::super) fn system_file_owner(args: [u64; 6]) -> Result<i64, Pending> {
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

pub(in super::super) fn readonly_system_directory(
    args: [u64; 6],
    mkdir: bool,
) -> Result<i64, Pending> {
    with_path(args[1] as usize, args[0] as i32, |name| {
        let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if super::super::trace_enabled() {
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
            if let Some(path) = super::super::runtime::child_of_cwd(first)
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

pub(in super::super) fn fstat(fd: i32, address: usize) -> Result<i64, Pending> {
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
        return write_stat_bytes(&super::super::ashmem::metadata(), address);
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
pub(in super::super) fn in_volume(fd: i32) -> bool {
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.resource(fd).is_some_and(|file| file.in_volume())
}

pub(in super::super) fn fstatfs(fd: i32, address: usize) -> Result<i64, Pending> {
    let info = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .filesystem(fd)?;
    let Some(info) = info else { return Ok(-EBADF) };
    write_filesystem(address, &info)
}

pub(in super::super) fn statfs(path: usize, address: usize) -> Result<i64, Pending> {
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

pub(in super::super) fn fstatat(args: [u64; 6]) -> Result<i64, Pending> {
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

pub(in super::super) fn readlinkat(args: [u64; 6]) -> Result<i64, Pending> {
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
    if let Some(fd) = fd.filter(|_| super::super::trace_enabled() && written == 0) {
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

/// statx for regular files inside the integrity grant. The Linux mask reports
/// only the fields projected for this namespace. Birth time stays unspecified.
pub(in super::super) fn statx_record(args: [u64; 6]) -> Result<i64, Pending> {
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

pub(in super::super) fn enable_verity(args: [u64; 6]) -> Result<i64, Pending> {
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
