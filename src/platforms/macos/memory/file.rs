//! Mapeamento Darwin de dados a partir de um objeto de arquivo já aberto.
use super::{Protection, page_size};
use std::io;
use std::os::fd::{AsRawFd, BorrowedFd};

pub(crate) fn lock_exclusive(file: BorrowedFd<'_>) -> io::Result<()> {
    // SAFETY: the caller owns the live descriptor for the lifetime of the lock.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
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
