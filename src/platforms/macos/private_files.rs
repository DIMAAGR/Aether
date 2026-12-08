//! Native operations on one component relative to an already open private directory.
use std::{
    ffi::CString,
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
