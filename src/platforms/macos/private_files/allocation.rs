//! Allocation, record locking and snapshots of already authorized files.

#[cfg(feature = "keystore")]
use super::directory::{component, directory_at};
use super::*;

/// The volume of the Mac that holds an open file, in blocks of `block` bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Space {
    pub(crate) block: u64,
    pub(crate) blocks: u64,
    pub(crate) free: u64,
    pub(crate) available: u64,
    pub(crate) files: u64,
    pub(crate) free_files: u64,
}

pub(crate) fn space(file: &File) -> io::Result<Space> {
    // SAFETY: a zeroed statfs is valid, and fstatfs writes only into it.
    let mut info: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: the borrowed descriptor and the local live through the call.
    if unsafe { libc::fstatfs(file.as_raw_fd(), &mut info) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Space {
        block: info.f_bsize.into(),
        blocks: info.f_blocks,
        free: info.f_bfree,
        available: info.f_bavail,
        files: info.f_files,
        free_files: info.f_ffree,
    })
}

/// An extended attribute of an open file, or None if it is absent.
pub(crate) fn attribute(file: &File, name: &CStr) -> io::Result<Option<Vec<u8>>> {
    let mut value = vec![0; 1024];
    // SAFETY: name and the writable buffer live through the call.
    let size = unsafe {
        libc::fgetxattr(
            file.as_raw_fd(),
            name.as_ptr(),
            value.as_mut_ptr().cast(),
            value.len(),
            0,
            0,
        )
    };
    read_attribute(size, value)
}

/// Write what the file has back to its device, like fsync of other systems: the
/// device may still hold it in its own cache.
pub(crate) fn flush(file: &File) -> io::Result<()> {
    // SAFETY: fsync only takes a live descriptor.
    if unsafe { libc::fsync(file.as_raw_fd()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LockKind {
    Shared,
    Exclusive,
    None,
}

/// An advisory lock of a byte range, owned by the process.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RecordLock {
    pub(crate) kind: LockKind,
    /// SEEK_SET, SEEK_CUR or SEEK_END.
    pub(crate) whence: i16,
    pub(crate) start: i64,
    pub(crate) length: i64,
    /// The owner, in an answer.
    pub(crate) pid: i32,
}

impl RecordLock {
    fn native(self) -> libc::flock {
        libc::flock {
            l_start: self.start,
            l_len: self.length,
            l_pid: 0,
            l_type: match self.kind {
                LockKind::Shared => libc::F_RDLCK,
                LockKind::Exclusive => libc::F_WRLCK,
                LockKind::None => libc::F_UNLCK,
            },
            l_whence: self.whence,
        }
    }

    /// Take, change or release the lock without waiting.
    pub(crate) fn set(self, file: &File) -> io::Result<()> {
        let lock = self.native();
        // SAFETY: F_SETLK reads a live flock structure.
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETLK, &raw const lock) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// The lock of another process that would refuse this one.
    pub(crate) fn conflict(self, file: &File) -> io::Result<Self> {
        let mut lock = self.native();
        // SAFETY: F_GETLK reads and writes a live flock structure.
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETLK, &raw mut lock) } < 0 {
            return Err(io::Error::last_os_error());
        }
        if lock.l_type == libc::F_UNLCK {
            return Ok(Self {
                kind: LockKind::None,
                ..self
            });
        }
        Ok(Self {
            kind: if lock.l_type == libc::F_WRLCK {
                LockKind::Exclusive
            } else {
                LockKind::Shared
            },
            whence: lock.l_whence,
            start: lock.l_start,
            length: lock.l_len,
            pid: lock.l_pid,
        })
    }
}

pub(crate) fn set_attribute(file: &File, name: &CStr, value: &[u8]) -> io::Result<()> {
    write_attribute(file, name, value, 0)
}

pub(crate) fn create_attribute(file: &File, name: &CStr, value: &[u8]) -> io::Result<()> {
    write_attribute(file, name, value, libc::XATTR_CREATE)
}

fn write_attribute(file: &File, name: &CStr, value: &[u8], options: libc::c_int) -> io::Result<()> {
    // SAFETY: name and value live through the call.
    let status = unsafe {
        libc::fsetxattr(
            file.as_raw_fd(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            options,
        )
    };
    if status < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Return a read-only capability to a nameless regular file. The supervisor
/// supplies a private directory. No writable handle survives publication.
pub(crate) fn readonly_snapshot(dir: &File, bytes: &[u8]) -> io::Result<File> {
    use std::{io::Write, os::unix::fs::MetadataExt};
    let meta = dir.metadata()?;
    // SAFETY: geteuid takes no arguments and transfers no ownership.
    if !meta.is_dir() || meta.mode() & 0o7777 != 0o700 || meta.uid() != unsafe { libc::geteuid() } {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut nonce = [0; 16];
    super::super::process::entropy(&mut nonce)?;
    let name = format!("aether-{:032x}", u128::from_ne_bytes(nonce));
    let mut writer = open(dir, name.as_bytes(), false, true, true)?;
    let reader = open(dir, name.as_bytes(), true, false, false);
    remove(dir, name.as_bytes())?;
    let reader = reader?;
    let read_meta = reader.metadata()?;
    let write_meta = writer.metadata()?;
    if read_meta.nlink() != 0
        || (read_meta.dev(), read_meta.ino()) != (write_meta.dev(), write_meta.ino())
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    writer.write_all(bytes)?;
    drop(writer);
    Ok(reader)
}

#[cfg(feature = "keystore")]
pub(crate) fn clone_file(source: &File, dir: &File, name: &[u8]) -> io::Result<()> {
    let name = component(name)?;
    if !source.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // SAFETY: the source file, directory and checked name remain live and
    // borrowed. A new file is created exclusively and no FD is transferred.
    if unsafe { libc::fclonefileat(source.as_raw_fd(), dir.as_raw_fd(), name.as_ptr(), 0) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Clone a private tree on the same APFS volume. Never overwrite a prior session.
#[cfg(feature = "keystore")]
pub(crate) fn clone_directory(
    parent: &File,
    source: &[u8],
    destination: &File,
    name: &[u8],
) -> io::Result<()> {
    let source = component(source)?;
    let name = component(name)?;
    let _directory = directory_at(parent, &source)?;
    // SAFETY: both descriptors and checked, NUL-terminated single components
    // remain live through this synchronous call. No descriptor is transferred.
    if unsafe {
        libc::clonefileat(
            parent.as_raw_fd(),
            source.as_ptr(),
            destination.as_raw_fd(),
            name.as_ptr(),
            0,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Pin a CoW snapshot so truncating the staging file cannot cause SIGBUS.
/// The caller holds the private volume lock and supplies a fresh hidden name.
pub(crate) fn readonly_clone(dir: &File, source: &File, name: &str) -> io::Result<File> {
    use std::os::unix::fs::MetadataExt;
    let name = CString::new(name).map_err(|_| io::ErrorKind::InvalidInput)?;
    if name.as_bytes().contains(&b'/') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let meta = dir.metadata()?;
    if !meta.is_dir() || meta.mode() & 0o7777 != 0o700 || source.metadata()?.uid() != meta.uid() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // SAFETY: both capabilities and the NUL-terminated relative name stay
    // live. fclonefileat creates a new inode and never overwrites an entry.
    if unsafe { libc::fclonefileat(source.as_raw_fd(), dir.as_raw_fd(), name.as_ptr(), 0) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let reader = open(dir, name.as_bytes(), true, false, false);
    remove(dir, name.as_bytes())?;
    let reader = reader?;
    let cloned = reader.metadata()?;
    if !cloned.is_file() || cloned.nlink() != 0 || cloned.len() != source.metadata()?.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(reader)
}

/// Reserve physical storage before exposing the logical length of a fresh file.
/// F_PEOFPOSMODE allocates after physical EOF, not at an arbitrary byte offset.
pub(crate) fn allocate_empty(file: &File, length: i64) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.nlink() != 1
        || metadata.len() != 0
        || metadata.blocks() != 0
        || length <= 0
    {
        return Err(io::Error::from_raw_os_error(libc::ENOTSUP));
    }
    let mut request = libc::fstore_t {
        fst_flags: libc::F_ALLOCATEALL,
        fst_posmode: libc::F_PEOFPOSMODE,
        fst_offset: 0,
        fst_length: length,
        fst_bytesalloc: 0,
    };
    // SAFETY: F_PREALLOCATE takes a pointer to an initialized, exclusive fstore_t.
    // The caller pins the writable descriptor and serializes guest mutations.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_PREALLOCATE, &mut request) } < 0 {
        return Err(io::Error::last_os_error());
    }
    if request.fst_bytesalloc < length {
        return Err(io::Error::from_raw_os_error(libc::ENOSPC));
    }
    file.set_len(length as u64)
}
