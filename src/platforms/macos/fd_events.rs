//! Owned native pipes and descriptor readiness on Darwin.
use std::{
    io,
    os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
    sync::OnceLock,
    time::Duration,
};

type Pipe2 = unsafe extern "C" fn(*mut libc::c_int, libc::c_int) -> libc::c_int;
static PIPE2: OnceLock<Option<Pipe2>> = OnceLock::new();

pub(crate) enum PipeError {
    PerProcessLimit,
    SystemLimit,
    Unavailable,
}

pub(crate) fn pipe(nonblocking: bool) -> Result<[OwnedFd; 2], PipeError> {
    let Some(create) = PIPE2.get_or_init(|| {
        // SAFETY: macOS 27 exposes this public symbol with the ABI above.
        let raw = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"pipe2".as_ptr()) };
        // SAFETY: a non-null address belongs to the named function.
        (!raw.is_null()).then(|| unsafe { std::mem::transmute::<*mut libc::c_void, Pipe2>(raw) })
    }) else {
        return Err(PipeError::Unavailable);
    };
    let mut pair = [-1; 2];
    let flags = libc::O_CLOEXEC | if nonblocking { libc::O_NONBLOCK } else { 0 };
    // SAFETY: pipe2 writes exactly two descriptors on success.
    if unsafe { create(pair.as_mut_ptr(), flags) } != 0 {
        return Err(match io::Error::last_os_error().raw_os_error() {
            Some(libc::EMFILE) => PipeError::PerProcessLimit,
            Some(libc::ENFILE) => PipeError::SystemLimit,
            _ => PipeError::Unavailable,
        });
    }
    // SAFETY: successful pipe2 returns two distinct, exclusively owned descriptors.
    Ok(pair.map(|fd| unsafe { OwnedFd::from_raw_fd(fd) }))
}

pub(crate) struct Interest<'a> {
    pub fd: BorrowedFd<'a>,
    pub read: bool,
    pub write: bool,
}

pub(crate) struct Ready {
    pub read: bool,
    pub write: bool,
    pub hangup: bool,
    pub error: bool,
    pub invalid: bool,
}

pub(crate) fn poll(
    interests: &[Interest<'_>],
    timeout: Option<Duration>,
) -> io::Result<Vec<Ready>> {
    let delay = match timeout {
        None => -1,
        Some(duration) => i32::try_from(duration.as_nanos().div_ceil(1_000_000))
            .map_err(|_| io::ErrorKind::Unsupported)?,
    };
    let mut requests: Vec<_> = interests
        .iter()
        .map(|item| libc::pollfd {
            fd: item.fd.as_raw_fd(),
            // Darwin requires explicit interest in HUP for an eventless pipe.
            events: libc::POLLHUP
                | libc::POLLERR
                | (if item.read { libc::POLLIN } else { 0 })
                | (if item.write { libc::POLLOUT } else { 0 }),
            revents: 0,
        })
        .collect();
    let count = libc::nfds_t::try_from(requests.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: the array and its borrowed descriptors live until poll returns.
    if unsafe { libc::poll(requests.as_mut_ptr(), count, delay) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(requests
        .iter()
        .map(|item| Ready {
            read: item.revents & libc::POLLIN != 0,
            write: item.revents & libc::POLLOUT != 0,
            hangup: item.revents & libc::POLLHUP != 0,
            error: item.revents & libc::POLLERR != 0,
            invalid: item.revents & libc::POLLNVAL != 0,
        })
        .collect())
}
