//! Native operations on one component relative to an already open private directory.
use std::{
    ffi::{CStr, CString},
    fs::File,
    io,
    os::fd::{AsRawFd, FromRawFd},
};

fn component(name: &[u8]) -> io::Result<CString> {
    if name.is_empty() || matches!(name, b"." | b"..") || name.contains(&b'/') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    CString::new(name).map_err(Into::into)
}

pub(crate) fn open(
    dir: &File,
    name: &[u8],
    read: bool,
    write: bool,
    create_new: bool,
) -> io::Result<File> {
    let name = component(name)?;
    let access = match (read, write) {
        (true, true) => libc::O_RDWR,
        (false, true) => libc::O_WRONLY,
        (true, false) => libc::O_RDONLY,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let flags = libc::O_CLOEXEC
        | libc::O_NOFOLLOW
        | libc::O_NONBLOCK
        | access
        | if create_new {
            libc::O_CREAT | libc::O_EXCL
        } else {
            0
        };
    // SAFETY: the directory and NUL-terminated component live through openat.
    // The variadic mode is promoted to int. Existing entries are never truncated here.
    let fd = unsafe { libc::openat(dir.as_raw_fd(), name.as_ptr(), flags, 0o600 as libc::c_int) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful openat transferred sole ownership of fd.
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(crate) fn remove(dir: &File, name: &[u8]) -> io::Result<()> {
    let name = component(name)?;
    // SAFETY: unlinkat receives one validated component and a live directory descriptor.
    if unsafe { libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), 0) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub(crate) fn rename(
    from: &File,
    old: &[u8],
    to: &File,
    new: &[u8],
    replace: bool,
) -> io::Result<()> {
    let old = component(old)?;
    let new = component(new)?;
    // SAFETY: both pinned directories and terminated components outlive the call.
    let status = unsafe {
        libc::renameatx_np(
            from.as_raw_fd(),
            old.as_ptr(),
            to.as_raw_fd(),
            new.as_ptr(),
            if replace { 0 } else { libc::RENAME_EXCL },
        )
    };
    if status < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub(crate) fn open_directory(dir: &File, name: &[u8]) -> io::Result<File> {
    let file = directory_at(dir, &component(name)?)?;
    // The default APFS volume folds case. Android names do not, so an entry
    // reached by another spelling is not the entry that was asked for.
    let mut path = [0_u8; libc::PATH_MAX as usize];
    // SAFETY: F_GETPATH writes at most PATH_MAX bytes to a live buffer.
    if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, path.as_mut_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let path = path.split(|byte| *byte == 0).next().unwrap_or_default();
    if path.rsplit(|byte| *byte == b'/').next() != Some(name) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok(file)
}

fn directory_at(dir: &File, name: &CStr) -> io::Result<File> {
    let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
    // SAFETY: the directory and NUL-terminated component live through openat.
    let fd = unsafe { libc::openat(dir.as_raw_fd(), name.as_ptr(), flags) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful openat transferred sole ownership of fd.
    Ok(unsafe { File::from_raw_fd(fd) })
}

pub(crate) fn make_directory(dir: &File, name: &[u8]) -> io::Result<()> {
    let name = component(name)?;
    // SAFETY: mkdirat receives one validated component and a live directory descriptor.
    if unsafe { libc::mkdirat(dir.as_raw_fd(), name.as_ptr(), 0o700) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) fn remove_directory(dir: &File, name: &[u8]) -> io::Result<()> {
    let name = component(name)?;
    // SAFETY: unlinkat receives one validated component and a live directory descriptor.
    if unsafe { libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), libc::AT_REMOVEDIR) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Names inside a directory, and whether each one is itself a directory.
pub(crate) fn entries(dir: &File) -> io::Result<Vec<(Vec<u8>, bool)>> {
    // A new open file description: the caller's directory offset does not move.
    let file = directory_at(dir, c".")?;
    // SAFETY: fdopendir takes ownership of the descriptor only on success.
    let stream = unsafe { libc::fdopendir(file.as_raw_fd()) };
    if stream.is_null() {
        return Err(io::Error::last_os_error());
    }
    std::mem::forget(file);
    let mut found = Vec::new();
    let result = loop {
        // SAFETY: errno is thread local. The stream is live and used by this
        // thread alone; each entry is copied before the next readdir.
        unsafe {
            *libc::__error() = 0;
            let entry = libc::readdir(stream);
            if entry.is_null() {
                break match *libc::__error() {
                    0 => Ok(found),
                    code => Err(io::Error::from_raw_os_error(code)),
                };
            }
            let name = CStr::from_ptr((*entry).d_name.as_ptr()).to_bytes();
            if !matches!(name, b"." | b"..") {
                found.push((name.to_vec(), (*entry).d_type == libc::DT_DIR));
            }
        }
    };
    // SAFETY: closes the stream and its descriptor exactly once.
    unsafe { libc::closedir(stream) };
    result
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
    match usize::try_from(size) {
        Ok(size) => {
            value.truncate(size);
            Ok(Some(value))
        }
        Err(_) => match io::Error::last_os_error() {
            error if error.raw_os_error() == Some(libc::ENOATTR) => Ok(None),
            error => Err(error),
        },
    }
}

pub(crate) fn set_attribute(file: &File, name: &CStr, value: &[u8]) -> io::Result<()> {
    // SAFETY: name and value live through the call.
    let status = unsafe {
        libc::fsetxattr(
            file.as_raw_fd(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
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
    super::process::entropy(&mut nonce)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::Read,
        os::unix::fs::{DirBuilderExt, MetadataExt},
    };

    #[test]
    fn snapshot_retains_verified_bytes_with_no_link_or_writer() {
        let mut nonce = [0; 8];
        super::super::process::entropy(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "aether-snapshot-{:016x}",
            u64::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let directory = File::open(&root).unwrap();
        let mut input = b"signed fixture".to_vec();
        let mut file = readonly_snapshot(&directory, &input).unwrap();
        input.fill(0);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        assert_eq!(file.metadata().unwrap().nlink(), 0);
        assert!(crate::platforms::unix_rights::read_only_regular(&file).unwrap());
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"signed fixture");
        fs::remove_dir(root).unwrap();
    }
}
