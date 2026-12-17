//! Mapeamento Darwin de dados a partir de um objeto de arquivo já aberto.
use super::{Protection, page_size};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd};
use std::{fs::File, io};

pub(crate) fn lock_exclusive(file: BorrowedFd<'_>) -> io::Result<()> {
    // SAFETY: the caller owns the live descriptor for the lifetime of the lock.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Exclusive ownership of a volume writer, shared with its live mappings.
/// Closing an individual duplicate does not establish synchronous withdrawal.
#[derive(Debug)]
pub(crate) struct WriterLease(File);

impl WriterLease {
    pub(crate) fn acquire(root: &File) -> io::Result<Self> {
        let pin = root.try_clone()?;
        lock_exclusive(pin.as_fd())?;
        Ok(Self(pin))
    }
}

impl Drop for WriterLease {
    fn drop(&mut self) {
        unlock(self.0.as_fd());
    }
}

pub(crate) fn unlock(file: BorrowedFd<'_>) {
    // SAFETY: the descriptor remains live through flock. Closing the last
    // descriptor also releases the lock if explicit unlock fails.
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_UN) };
}

/// # Safety
/// Um endereço fixo deve pertencer integralmente ao espaço que chamou a função.
pub(crate) unsafe fn map(
    file: BorrowedFd<'_>,
    fixed: Option<usize>,
    len: usize,
    offset: i64,
    shared: bool,
    protection: Protection,
) -> io::Result<usize> {
    let page = page_size();
    if len == 0
        || len % page != 0
        || offset < 0
        || offset % page as i64 != 0
        || fixed.is_some_and(|addr| addr % page != 0 || addr.checked_add(len).is_none())
        || protection == Protection::ReadExecute
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mapeamento de arquivo fora do perfil",
        ));
    }
    let flags = if shared {
        libc::MAP_SHARED
    } else {
        libc::MAP_PRIVATE
    };
    let flags = flags | if fixed.is_some() { libc::MAP_FIXED } else { 0 };
    // SAFETY: o FD fica emprestado durante a syscall. Endereço fixo só pode
    // substituir páginas sob controle do chamador.
    let out = unsafe {
        libc::mmap(
            fixed.unwrap_or(0) as *mut _,
            len,
            protection.to_native(),
            flags,
            file.as_raw_fd(),
            offset,
        )
    };
    if out == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    Ok(out as usize)
}

/// Zeroed memory that several mappings can share. It has no name left.
pub(crate) fn shared_memory(length: u64, reader: bool) -> io::Result<(File, Option<File>)> {
    let length = libc::off_t::try_from(length).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut nonce = [0; 8];
    crate::platforms::process::entropy(&mut nonce)?;
    let name = format!("/aether.{:016x}\0", u64::from_ne_bytes(nonce));
    let flags = libc::O_RDWR | libc::O_CREAT | libc::O_EXCL;
    // SAFETY: the name is NUL-terminated. Darwin sets close-on-exec itself.
    let fd = unsafe { libc::shm_open(name.as_ptr().cast(), flags, 0o600) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful shm_open has transferred ownership of this descriptor.
    let file = unsafe { File::from_raw_fd(fd) };
    // dup would retain O_RDWR. Acquire a distinct O_RDONLY description
    // before unlink, but truncate only after removing the private name.
    let view = reader.then(|| {
        // SAFETY: same process-private, NUL-terminated name as above.
        let fd = unsafe { libc::shm_open(name.as_ptr().cast(), libc::O_RDONLY, 0) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the new open description is owned by this call.
        Ok(unsafe { File::from_raw_fd(fd) })
    });
    // SAFETY: the same buffer contains the name given to shm_open.
    if unsafe { libc::shm_unlink(name.as_ptr().cast()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let view = view.transpose()?;
    if let Some(view) = &view
        && view.metadata()?.len() != 0
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // SAFETY: the newly created descriptor remains owned by file.
    if unsafe { libc::ftruncate(fd, length) } < 0 {
        return Err(io::Error::last_os_error());
    }
    if let Some(view) = &view
        && !readonly_shm(view, length as u64)?
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((file, view))
}

pub(crate) fn readonly_shm(file: &File, length: u64) -> io::Result<bool> {
    check_shm(file, length, libc::O_RDONLY)
}

pub(crate) fn writable_shm(file: &File, length: u64) -> io::Result<bool> {
    check_shm(file, length, libc::O_RDWR)
}

fn check_shm(file: &File, length: u64, access: i32) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    // Darwin shm_open objects have no vnode type or link. Check the actual
    // status flags as well as the size, independently of the wire tag.
    let meta = file.metadata()?;
    // SAFETY: F_GETFL only inspects this live descriptor.
    let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(length > 0
        && meta.len() == length
        && meta.mode() & u32::from(libc::S_IFMT) == 0
        && meta.nlink() == 0
        && flags & libc::O_ACCMODE == access)
}

/// A private empty object for views whose unpopulated pages must fault with SIGBUS.
pub(crate) fn empty_backing() -> io::Result<File> {
    // Darwin resolves the process-private temporary directory within App
    // Sandbox. Never take a guest path or grant access to global /tmp.
    let mut path = vec![0u8; libc::PATH_MAX as usize];
    // SAFETY: confstr writes at most path.len() bytes including the NUL.
    let size = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            path.as_mut_ptr().cast(),
            path.len(),
        )
    };
    if size < 2 || size > path.len() || path[0] != b'/' || path[size - 1] != 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    path.truncate(size - 1);
    if !path.ends_with(b"/") {
        path.push(b'/');
    }
    path.extend_from_slice(b"aether-vm.XXXXXXXX\0");
    // SAFETY: the path is a writable NUL-terminated template. mkstemp creates
    // the object exclusively and returns a new descriptor owned by the caller.
    let fd = unsafe { libc::mkstemp(path.as_mut_ptr().cast()) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful mkstemp has transferred ownership of this descriptor.
    let file = unsafe { File::from_raw_fd(fd) };
    // SAFETY: the same buffer contains the name created by mkstemp.
    if unsafe { libc::unlink(path.as_ptr().cast()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the newly created descriptor remains owned by file.
    if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    #[test]
    fn binder_backing_has_no_name_content_or_exec_inheritance() {
        let file = empty_backing().unwrap();
        let meta = file.metadata().unwrap();
        assert_eq!(
            (meta.len(), meta.nlink(), meta.mode() & 0o777),
            (0, 0, 0o600)
        );
        // SAFETY: file keeps this owned descriptor live throughout the call.
        let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFD) };
        assert!(flags >= 0 && flags & libc::FD_CLOEXEC != 0);
    }
}
