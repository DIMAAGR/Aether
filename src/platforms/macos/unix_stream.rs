//! Connected Unix streams admitted by the host. No address selection in the guest.
use std::{
    io,
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd},
        unix::net::{UnixListener, UnixStream},
    },
};

/// Retire a private protocol stream even when another owner holds a duplicate.
/// After peer EOF, Darwin can reject SHUT_RDWR before disabling writes. End
/// each direction independently so a discarded frame cannot be followed by
/// another request. Preserve the caller's original protocol or I/O error.
///
/// This is terminal cancellation. Guest shutdown must instead keep queued
/// input readable and report errors through `Connected::shutdown`.
pub(crate) fn retire(socket: &UnixStream) {
    use std::net::Shutdown;
    let _ = socket.shutdown(Shutdown::Write);
    let _ = socket.shutdown(Shutdown::Read);
}

/// The reader of a blocking stream that another thread ends by `shutdown`.
/// macOS 27.0 may leave a thread asleep in `recv` when that happens, about once
/// in some thousand times. It always wakes one in `poll` (AET-240).
/// The Zygote command channel needs the same wakeup in headless builds.
pub(crate) struct Interruptible<'a>(pub(crate) &'a UnixStream);

impl io::Read for Interruptible<'_> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let mut event = libc::pollfd {
            fd: self.0.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid descriptor and one writable record, for the call.
        if unsafe { libc::poll(&mut event, 1, -1) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut stream = self.0;
        stream.read(bytes)
    }
}

/// Single reader on a blocking stream, before transferring it to the provider.
#[cfg(feature = "keystore")]
pub(crate) fn first_byte(stream: &UnixStream) -> io::Result<Option<u8>> {
    let mut byte = 0u8;
    loop {
        // SAFETY: the borrowed socket remains open and byte is writable for
        // exactly one byte. MSG_PEEK leaves the protocol for its sole reader.
        match unsafe {
            libc::recv(
                stream.as_raw_fd(),
                std::ptr::from_mut(&mut byte).cast(),
                1,
                libc::MSG_PEEK,
            )
        } {
            0 => return Ok(None),
            1 => return Ok(Some(byte)),
            _ => {
                let error = io::Error::last_os_error();
                if error.kind() != io::ErrorKind::Interrupted {
                    return Err(error);
                }
            }
        }
    }
}

pub(crate) struct Connected(UnixStream);

pub(crate) struct Listener {
    socket: UnixListener,
    peer_pid: libc::pid_t,
}

impl AsFd for Listener {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }
}

impl Listener {
    pub(crate) fn new(socket: UnixListener, peer_pid: i32) -> io::Result<Self> {
        // The supervisor owns bind/listen. Darwin does not provide SO_ACCEPTCONN
        // on AF_UNIX, so validate the type and require a named Unix socket here.
        if peer_pid <= 0
            || socket.local_addr()?.as_pathname().is_none()
            || integer_option(socket.as_fd(), libc::SOL_SOCKET, libc::SO_TYPE)? != libc::SOCK_STREAM
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        super::fd_events::close_on_exec(socket.as_fd())?;
        socket.set_nonblocking(true)?;
        Ok(Self { socket, peer_pid })
    }

    pub(crate) fn accept(&self) -> io::Result<Connected> {
        let (socket, _) = self.socket.accept()?;
        // SOL_LOCAL and LOCAL_PEERPID, from the public Darwin sys/un.h ABI.
        if integer_option(socket.as_fd(), 0, 2)? != self.peer_pid {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Connected::new(socket)
    }
}

fn integer_option(fd: BorrowedFd<'_>, level: i32, option: i32) -> io::Result<i32> {
    let mut value = 0i32;
    let mut size = size_of::<i32>() as libc::socklen_t;
    // SAFETY: a valid integer and socklen are writable for the duration of getsockopt.
    if unsafe {
        libc::getsockopt(
            fd.as_raw_fd(),
            level,
            option,
            (&mut value as *mut i32).cast(),
            &mut size,
        )
    } < 0
    {
        return Err(io::Error::last_os_error());
    }
    if size as usize != size_of::<i32>() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(value)
}

impl AsFd for Connected {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

pub(crate) struct Received {
    pub count: usize,
    pub control_truncated: bool,
    pub truncated: bool,
    pub files: Vec<std::fs::File>,
}

impl Connected {
    pub(crate) fn pair() -> io::Result<[Self; 2]> {
        let (a, b) = UnixStream::pair()?;
        Ok([Self::new(a)?, Self::new(b)?])
    }

    pub(crate) fn new(stream: UnixStream) -> io::Result<Self> {
        let fd = stream.as_raw_fd();
        let mut address = std::mem::MaybeUninit::<libc::sockaddr_storage>::zeroed();
        let mut address_len = size_of::<libc::sockaddr_storage>() as libc::socklen_t;
        // SAFETY: the output address and length are writable and sized for getpeername.
        if unsafe { libc::getpeername(fd, address.as_mut_ptr().cast(), &mut address_len) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let kind = integer_option(stream.as_fd(), libc::SOL_SOCKET, libc::SO_TYPE)?;
        // SAFETY: storage was zeroed before getpeername filled its address.
        if unsafe { address.assume_init() }.ss_family as i32 != libc::AF_UNIX
            || kind != libc::SOCK_STREAM
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        super::fd_events::close_on_exec(stream.as_fd())?;
        stream.set_nonblocking(true)?;
        let enabled: libc::c_int = 1;
        // SAFETY: socket is live and the option reads only the supplied integer.
        let result = unsafe {
            libc::setsockopt(
                fd,
                libc::SOL_SOCKET,
                libc::SO_NOSIGPIPE,
                (&enabled as *const libc::c_int).cast(),
                size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
        if result < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(stream))
    }

    pub(crate) fn has_unnamed_peer(&self) -> io::Result<bool> {
        Ok(self.0.peer_addr()?.as_pathname().is_none())
    }

    pub(crate) fn send(&self, bytes: &[u8]) -> io::Result<usize> {
        // SAFETY: buffer and socket remain live and the operation is nonblocking.
        let result = unsafe {
            libc::send(
                self.0.as_raw_fd(),
                bytes.as_ptr().cast(),
                bytes.len(),
                libc::MSG_DONTWAIT,
            )
        };
        if result < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(result as usize)
        }
    }

    /// End one or both directions with the rules of Linux: again, or after the
    /// peer left, is no error, and what already arrived stays readable. macOS
    /// would discard it, so then the read side ends when the peer closes.
    pub(crate) fn shutdown(&self, direction: std::net::Shutdown) -> io::Result<()> {
        use std::net::Shutdown::{Both, Read, Write};
        let end = |direction| match self.0.shutdown(direction) {
            Err(error) if error.kind() == io::ErrorKind::NotConnected => Ok(()),
            result => result,
        };
        if matches!(direction, Write | Both) {
            end(Write)?;
        }
        if matches!(direction, Read | Both) && super::inet::available(self.0.as_fd())? == 0 {
            end(Read)?;
        }
        Ok(())
    }

    pub(crate) fn set_buffer(&self, send: bool, size: i32) -> io::Result<()> {
        let option = if send {
            libc::SO_SNDBUF
        } else {
            libc::SO_RCVBUF
        };
        // SAFETY: the live socket reads exactly one initialized integer.
        let result = unsafe {
            libc::setsockopt(
                self.0.as_raw_fd(),
                libc::SOL_SOCKET,
                option,
                (&size as *const i32).cast(),
                size_of::<i32>() as libc::socklen_t,
            )
        };
        if result == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub(crate) fn set_send_low_water(&self, bytes: i32) -> io::Result<()> {
        // SAFETY: the stream is live and setsockopt reads a single integer.
        let status = unsafe {
            libc::setsockopt(
                self.0.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_SNDLOWAT,
                (&bytes as *const i32).cast(),
                size_of::<i32>() as libc::socklen_t,
            )
        };
        if status == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub(crate) fn send_files(&self, bytes: &[u8], files: &[BorrowedFd<'_>]) -> io::Result<usize> {
        if files.is_empty() {
            self.send(bytes)
        } else {
            super::unix_rights::send(self.as_fd(), bytes, files)
        }
    }

    pub(crate) fn receive_property_status(&self, status: &mut [u8; 4]) -> io::Result<usize> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let mut received = 0;
        while received < status.len() {
            match self.receive(&mut status[received..], false, false) {
                Ok(item) if item.count == 0 => break,
                Ok(item) => received += item.count,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    let remaining = deadline.saturating_duration_since(std::time::Instant::now());
                    if remaining.is_zero() {
                        return Err(io::ErrorKind::WouldBlock.into());
                    }
                    let mut event = libc::pollfd {
                        fd: self.0.as_raw_fd(),
                        events: libc::POLLIN,
                        revents: 0,
                    };
                    // SAFETY: the poll array has one live descriptor and writable entry.
                    if unsafe { libc::poll(&mut event, 1, remaining.as_millis().max(1) as i32) } < 0
                    {
                        return Err(io::Error::last_os_error());
                    }
                }
                Err(error) => return Err(error),
            }
        }
        Ok(received)
    }

    pub(crate) fn receive(
        &self,
        bytes: &mut [u8],
        peek: bool,
        rights: bool,
    ) -> io::Result<Received> {
        let mut storage;
        let control: &mut [usize] = if rights {
            storage = super::unix_rights::buffer();
            &mut storage
        } else {
            &mut []
        };
        let mut vector = libc::iovec {
            iov_base: bytes.as_mut_ptr().cast(),
            iov_len: bytes.len(),
        };
        let mut message = libc::msghdr {
            msg_name: std::ptr::null_mut(),
            msg_namelen: 0,
            msg_iov: &mut vector,
            msg_iovlen: 1,
            msg_control: if rights {
                control.as_mut_ptr().cast()
            } else {
                std::ptr::null_mut()
            },
            msg_controllen: std::mem::size_of_val(control) as libc::socklen_t,
            msg_flags: 0,
        };
        let flags = libc::MSG_DONTWAIT | if peek { libc::MSG_PEEK } else { 0 };
        // SAFETY: the message can only write to the payload slice and owned native control buffer.
        let result = unsafe { libc::recvmsg(self.0.as_raw_fd(), &mut message, flags) };
        if result < 0 {
            return Err(io::Error::last_os_error());
        }
        let files = if rights {
            // SAFETY: a successful recvmsg filled the message and ancillary data in control.
            unsafe { super::unix_rights::received(&message)? }
        } else {
            Vec::new()
        };
        Ok(Received {
            count: result as usize,
            control_truncated: message.msg_flags & libc::MSG_CTRUNC != 0,
            truncated: message.msg_flags & libc::MSG_TRUNC != 0,
            files,
        })
    }
}

#[test]
fn ending_a_stream_follows_linux() {
    use std::{
        io::{Read, Write},
        net::Shutdown,
    };
    let (own, mut peer) = UnixStream::pair().unwrap();
    let own = Connected(own);
    own.shutdown(Shutdown::Both).unwrap();
    own.shutdown(Shutdown::Both).unwrap();
    assert_eq!((&own.0).read(&mut [0]).unwrap(), 0);
    let refused = (&own.0).write(&[1]).unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(peer.read(&mut [0]).unwrap(), 0);

    // What arrived before is still read, from a live peer and from a gone one.
    for leaves in [false, true] {
        let (own, mut peer) = UnixStream::pair().unwrap();
        let own = Connected(own);
        peer.write_all(b"left").unwrap();
        let peer = (!leaves).then_some(peer);
        own.shutdown(Shutdown::Both).unwrap();
        let mut bytes = [0; 4];
        (&own.0).read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes, b"left");
        drop(peer);
        assert_eq!((&own.0).read(&mut bytes).unwrap(), 0);
    }
}
