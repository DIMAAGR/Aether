//! Darwin ancillary messages. Native descriptor numbers never cross the guest ABI.
use std::{
    fs::File,
    io,
    os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd},
    time::{Duration, Instant},
};

use super::{fd_events, in_transit};

pub(crate) const LIMIT: usize = 64;
/// How long a peer may leave its buffer full before the message is given up.
const FULL: Duration = Duration::from_secs(10);

// Existing window code imports the operation here. Descriptor policy
// belongs to fd_events, including queues and sockets received without rights.
pub(crate) use super::fd_events::close_on_exec;

pub(crate) fn read_only_regular(file: &File) -> io::Result<bool> {
    // SAFETY: fcntl reads the status of the live file handle.
    let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) };
    if flags == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(flags & libc::O_ACCMODE == libc::O_RDONLY && file.metadata()?.is_file())
}

pub(crate) fn send_marked_file(socket: BorrowedFd<'_>, file: &File) -> io::Result<()> {
    if in_transit::is_socket(file)? {
        let receipt = in_transit::keep(file.as_fd())?;
        return marked(socket, 1, &[file.as_fd(), receipt.as_fd()]);
    }
    marked(socket, 1, &[file.as_fd()])
}

/// The modal opening carries both mappings in a single rights message.
pub(crate) fn send_modal_files(
    socket: BorrowedFd<'_>,
    dialog: &File,
    base: &File,
) -> io::Result<()> {
    marked(socket, 3, &[dialog.as_fd(), base.as_fd()])
}

fn marked(socket: BorrowedFd<'_>, marker: u8, files: &[BorrowedFd<'_>]) -> io::Result<()> {
    let enabled: libc::c_int = 1;
    // SAFETY: socket is live and setsockopt reads only the supplied integer.
    let status = unsafe {
        libc::setsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_NOSIGPIPE,
            (&enabled as *const libc::c_int).cast(),
            size_of::<libc::c_int>() as libc::socklen_t,
        )
    };
    if status < 0 {
        return Err(io::Error::last_os_error());
    }
    // The bytes before this message were written by a call that waits. This one
    // waits too, unless the owner made the socket nonblocking.
    let waits = !fd_events::status_flags(socket)?.nonblocking;
    let deadline = Instant::now() + FULL;
    loop {
        match send(socket, &[marker], files) {
            Ok(1) => return Ok(()),
            Ok(_) => return Err(io::ErrorKind::WriteZero.into()),
            Err(error) if waits && error.kind() == io::ErrorKind::WouldBlock => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(error);
                }
                fd_events::poll_one(
                    fd_events::Interest {
                        fd: socket,
                        read: false,
                        write: true,
                    },
                    Some(left),
                )?;
            }
            Err(error) => return Err(error),
        }
    }
}

pub(crate) fn receive_marked_file(socket: BorrowedFd<'_>) -> io::Result<File> {
    let file = receive_marked_descriptor(socket)?;
    if !read_only_regular(&file)? {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(file)
}

pub(crate) fn receive_marked_descriptor(socket: BorrowedFd<'_>) -> io::Result<File> {
    let Some((1, mut files)) = receive_marker(socket)? else {
        return Err(io::ErrorKind::InvalidData.into());
    };
    if files.len() == 2 && in_transit::is_socket(&files[0])? && in_transit::is_receipt(&files[1])? {
        // The socket is here. Closing the receipt tells its sender.
        files.pop();
    }
    if files.len() != 1 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(files.pop().expect("um descritor validado"))
}

/// The byte that starts a message, and every descriptor that came with it.
/// Nothing at the end of the stream.
pub(super) fn receive_marker(socket: BorrowedFd<'_>) -> io::Result<Option<(u8, Vec<File>)>> {
    let mut marker = 0u8;
    let mut vector = libc::iovec {
        iov_base: (&mut marker as *mut u8).cast(),
        iov_len: 1,
    };
    let mut control = buffer();
    // SAFETY: zero is a valid initial value for all fields in msghdr.
    let mut message: libc::msghdr = unsafe { std::mem::zeroed() };
    message.msg_iov = &mut vector;
    message.msg_iovlen = 1;
    message.msg_control = control.as_mut_ptr().cast();
    message.msg_controllen = std::mem::size_of_val(control.as_slice()) as libc::socklen_t;
    // SAFETY: both buffers are live and own their writable storage.
    let count = unsafe { libc::recvmsg(socket.as_raw_fd(), &mut message, 0) };
    if count < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the kernel filled the control data within the live buffer above.
    let files = unsafe { received(&message) }?;
    if message.msg_flags & (libc::MSG_CTRUNC | libc::MSG_TRUNC) != 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((count == 1).then_some((marker, files)))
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
    if files.len() > LIMIT {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let size = (files.len() * size_of::<libc::c_int>()) as libc::c_uint;
    // SAFETY: size is bounded by the same descriptor count used in buffer().
    let capacity = unsafe { libc::CMSG_SPACE(size) } as usize;
    let mut control = buffer();
    // SAFETY: usize storage aligns the header. CMSG_SPACE includes padding
    // as well as one c_int per borrowed file. Darwin aligns the payload to
    // four bytes. Write the native values individually, since BorrowedFd
    // itself is not the wire format. No ownership crosses until sendmsg.
    unsafe {
        let header = control.as_mut_ptr().cast::<libc::cmsghdr>();
        (*header).cmsg_len = libc::CMSG_LEN(size);
        (*header).cmsg_level = libc::SOL_SOCKET;
        (*header).cmsg_type = libc::SCM_RIGHTS;
        let data = libc::CMSG_DATA(header).cast::<libc::c_int>();
        for (index, file) in files.iter().enumerate() {
            data.add(index).write_unaligned(file.as_raw_fd());
        }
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
        let error = io::Error::last_os_error();
        // Darwin takes the unread bytes of the peer out of the send limit, and
        // compares the control data with what is left. A full peer therefore
        // looks like a message that never fits, although a stream has none.
        if error.raw_os_error() == Some(libc::EMSGSIZE) && !files.is_empty() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Err(error)
    } else {
        Ok(result as usize)
    }
}

// SAFETY: the Darwin payload for 64 native descriptors fits in c_uint.
const CONTROL_BYTES: usize =
    unsafe { libc::CMSG_SPACE((LIMIT * size_of::<libc::c_int>()) as _) } as usize;
const WORDS: usize = CONTROL_BYTES.div_ceil(size_of::<usize>());

/// One bounded, zero-padded control area for the duration of a single
/// sendmsg or recvmsg. Only the actual payload length is sent to the peer.
pub(super) fn buffer() -> [usize; WORDS] {
    [0; WORDS]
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
                let count = bytes / size_of::<libc::c_int>();
                // Take ownership of every installed FD before a fallible
                // flag change. A failure must also close the unvisited tail.
                files.reserve_exact(count);
                for index in 0..count {
                    // recvmsg installed each returned descriptor exactly once.
                    files.push(File::from_raw_fd(data.add(index).read_unaligned()));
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
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Read, os::unix::net::UnixStream};

    /// Fill the peer until no byte fits, and count what it holds.
    fn fill(sender: &UnixStream) -> usize {
        use std::io::Write;
        sender.set_nonblocking(true).unwrap();
        let mut count = 0;
        while let Ok(sent) = (&*sender).write(&[7; 64]) {
            count += sent;
        }
        count
    }

    #[test]
    fn a_descriptor_waits_for_a_peer_that_has_not_read_yet() {
        let (sender, mut receiver) = UnixStream::pair().unwrap();
        let file = File::open("/dev/null").unwrap();
        let count = fill(&sender);
        // The owner of a nonblocking socket decides when to try again.
        let error = send_marked_file(sender.as_fd(), &file).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
        sender.set_nonblocking(false).unwrap();
        std::thread::scope(|scope| {
            let sent = scope.spawn(|| send_marked_file(sender.as_fd(), &file));
            receiver.read_exact(&mut vec![0; count]).unwrap();
            receive_marked_descriptor(receiver.as_fd()).unwrap();
            sent.join().unwrap().unwrap();
        });
    }

    #[test]
    fn a_peer_that_left_with_a_full_buffer_ends_the_wait() {
        let (sender, receiver) = UnixStream::pair().unwrap();
        fill(&sender);
        sender.set_nonblocking(false).unwrap();
        drop(receiver);
        let file = File::open("/dev/null").unwrap();
        assert!(send_marked_file(sender.as_fd(), &file).is_err());
    }
}
