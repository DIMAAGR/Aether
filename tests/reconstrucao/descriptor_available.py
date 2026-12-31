"""Probe the Darwin FIONREAD adapter with live pipes and sockets."""
import fcntl
import os
import termios
import unittest

from .selecao import ROOT, function, pilot


class DescriptorAvailable(unittest.TestCase):
    def test_available(self):
        mac = ROOT / "src/platforms/macos"
        events = (mac / "fd_events.rs").read_text()
        inet = (mac / "inet.rs").read_text()
        count = function(events, "available")
        projected = function(events, "pipe_has_data")
        alias = next(line for line in inet.splitlines() if "use super::fd_events::available;" in line)
        pilot(r"""
use std::{io::{self, Read, Write}, os::{fd::{AsFd, AsRawFd, BorrowedFd}, unix::net::UnixStream}};
mod libc {
    use std::ffi::{c_int, c_ulong};
    pub const FIONREAD: c_ulong = @FIONREAD@;
    unsafe extern "C" {
        pub fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
        pub fn fcntl(fd: c_int, operation: c_int, ...) -> c_int;
        pub fn kqueue() -> c_int;
    }
}
mod fd_events {
    use super::*;
    @COUNT@
    @PROJECTED@
}
mod inet { @ALIAS@ }
fn check(mut reader: impl Read + AsFd, mut writer: impl Write) -> io::Result<()> {
    let fd = reader.as_fd().as_raw_fd();
    // SAFETY: reader owns fd throughout and the two flag commands take
    // respectively no further argument and an int.
    let flags = unsafe { libc::fcntl(fd, @GETFL@) };
    assert!(flags >= 0);
    assert_eq!(unsafe { libc::fcntl(fd, @SETFL@, flags | @NONBLOCK@) }, 0);
    let state = |reader: BorrowedFd<'_>, count| {
        assert_eq!(inet::available(reader).unwrap(), count);
        assert_eq!(fd_events::pipe_has_data(reader).unwrap(), count > 0);
        assert_eq!(unsafe { libc::fcntl(fd, @GETFL@) }, flags | @NONBLOCK@);
    };
    state(reader.as_fd(), 0);
    writer.write_all(b"abc")?;
    state(reader.as_fd(), 3);
    reader.read_exact(&mut [0; 1])?;
    state(reader.as_fd(), 2);
    drop(writer);
    state(reader.as_fd(), 2);
    reader.read_exact(&mut [0; 2])?;
    state(reader.as_fd(), 0);
    assert_eq!(reader.read(&mut [0])?, 0);
    Ok(())
}
fn main() -> io::Result<()> {
    use std::os::fd::{FromRawFd, OwnedFd};
    let (r, w) = io::pipe()?;
    check(r, w)?;
    let (r, w) = UnixStream::pair()?;
    check(r, w)?;
    // SAFETY: a successful kqueue transfers its descriptor to this owner.
    let raw = unsafe { libc::kqueue() };
    assert!(raw >= 0);
    let queue = unsafe { OwnedFd::from_raw_fd(raw) };
    let mut count = 0i32;
    // SAFETY: the queue is live and count is writable during ioctl.
    assert_eq!(unsafe { libc::ioctl(raw, libc::FIONREAD, &mut count) }, -1);
    let error = io::Error::last_os_error().raw_os_error();
    assert_eq!(inet::available(queue.as_fd()).unwrap_err().raw_os_error(), error);
    assert_eq!(fd_events::pipe_has_data(queue.as_fd()).unwrap_err().raw_os_error(), error);
    Ok(())
}
""".replace("@COUNT@", count).replace("@PROJECTED@", projected).replace("@ALIAS@", alias)
        .replace("@FIONREAD@", str(termios.FIONREAD)).replace("@GETFL@", str(fcntl.F_GETFL))
        .replace("@SETFL@", str(fcntl.F_SETFL)).replace("@NONBLOCK@", str(os.O_NONBLOCK)))
