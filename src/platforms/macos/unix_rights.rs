//! Darwin ancillary messages. Native descriptor numbers never cross the guest ABI.
use std::{
    fs::File,
    io,
    os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
};

pub(crate) const LIMIT: usize = 64;

fn close_on_exec(fd: BorrowedFd<'_>) -> io::Result<()> {
    // SAFETY: the caller retains ownership of the live descriptor.
    if unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) fn read_only_regular(file: &File) -> io::Result<bool> {
    // SAFETY: fcntl reads the status of the live file handle.
    let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) };
    if flags == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(flags & libc::O_ACCMODE == libc::O_RDONLY && file.metadata()?.is_file())
}

pub(super) fn send(
    socket: BorrowedFd<'_>,
    bytes: &[u8],
    files: &[BorrowedFd<'_>],
) -> io::Result<usize> {
    let mut vector = libc::iovec {
        iov_base: bytes.as_ptr().cast_mut().cast(),
        iov_len: bytes.len(),
    };
    let fds: Vec<_> = files.iter().map(AsRawFd::as_raw_fd).collect();
    let size = std::mem::size_of_val(fds.as_slice()) as libc::c_uint;
    // SAFETY: native CMSG macros take validated sizes, bounded by LIMIT.
    let capacity = unsafe { libc::CMSG_SPACE(size) } as usize;
    let mut control = vec![0usize; capacity.div_ceil(size_of::<usize>())];
    // SAFETY: aligned control storage contains a cmsghdr and the complete payload.
    unsafe {
        let header = control.as_mut_ptr().cast::<libc::cmsghdr>();
        (*header).cmsg_len = libc::CMSG_LEN(size);
        (*header).cmsg_level = libc::SOL_SOCKET;
        (*header).cmsg_type = libc::SCM_RIGHTS;
        std::ptr::copy_nonoverlapping(
            fds.as_ptr().cast::<u8>(),
            libc::CMSG_DATA(header),
            size as usize,
        );
    }
    let message = libc::msghdr {
        msg_name: std::ptr::null_mut(),
        msg_namelen: 0,
        msg_iov: &mut vector,
        msg_iovlen: 1,
        msg_control: control.as_mut_ptr().cast(),
        msg_controllen: capacity as libc::socklen_t,
        msg_flags: 0,
    };
    // SAFETY: message buffers and borrowed handles remain live for sendmsg.
    let result = unsafe { libc::sendmsg(socket.as_raw_fd(), &message, libc::MSG_DONTWAIT) };
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(result as usize)
    }
}

pub(super) fn buffer() -> Vec<usize> {
    // SAFETY: the bounded byte count is a valid CMSG_SPACE input.
    let bytes = unsafe { libc::CMSG_SPACE((LIMIT * size_of::<libc::c_int>()) as _) } as usize;
    vec![0; bytes.div_ceil(size_of::<usize>())]
}

/// The message was filled by the kernel while the aligned control buffer was live.
pub(super) unsafe fn received(message: &libc::msghdr) -> io::Result<Vec<File>> {
    let mut files = Vec::new();
    // SAFETY: the caller supplies the initialized native recvmsg output.
    let mut header = unsafe { libc::CMSG_FIRSTHDR(message) };
    while !header.is_null() {
        // SAFETY: CMSG_FIRSTHDR/NXTHDR return aligned headers within that buffer.
        unsafe {
            if (*header).cmsg_level == libc::SOL_SOCKET && (*header).cmsg_type == libc::SCM_RIGHTS {
                let bytes = (*header).cmsg_len.saturating_sub(libc::CMSG_LEN(0)) as usize;
                let data = libc::CMSG_DATA(header).cast::<libc::c_int>();
                for index in 0..bytes / size_of::<libc::c_int>() {
                    // recvmsg installed each returned descriptor exactly once.
                    files.push(OwnedFd::from_raw_fd(data.add(index).read_unaligned()));
                }
            }
            header = libc::CMSG_NXTHDR(message, header);
        }
    }
    // Darwin does not expose MSG_CMSG_CLOEXEC. These handles are received in
    // the dedicated worker (no fork/exec ABI), and made CLOEXEC before publication.
    for fd in &files {
        close_on_exec(fd.as_fd())?;
    }
    Ok(files.into_iter().map(File::from).collect())
}
