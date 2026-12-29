//! Resolve guest paths and dispatch only after the corresponding grant checks.
mod io;
mod metadata;

pub(super) use io::*;
pub(super) use metadata::*;
#[cfg(test)]
use metadata::{UTIME_NOW, UTIME_OMIT, explicit_times};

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
