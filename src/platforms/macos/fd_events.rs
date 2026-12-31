//! Owned native pipes and descriptor readiness on Darwin.
use std::{
    io,
    os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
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

impl From<PipeError> for io::Error {
    fn from(value: PipeError) -> Self {
        match value {
            PipeError::PerProcessLimit => Self::from_raw_os_error(libc::EMFILE),
            PipeError::SystemLimit => Self::from_raw_os_error(libc::ENFILE),
            PipeError::Unavailable => Self::other("native pipe unavailable"),
        }
    }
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

/// The access mode, `O_RDONLY`, `O_WRONLY` or `O_RDWR`, and whether every
/// write goes to the end. Both systems share the three numbers. A pipe can
/// also refuse to wait.
pub(crate) struct StatusFlags {
    pub(crate) access: u32,
    pub(crate) append: bool,
    pub(crate) nonblocking: bool,
}

pub(crate) fn status_flags(fd: BorrowedFd<'_>) -> io::Result<StatusFlags> {
    // SAFETY: fd is live and F_GETFL takes no argument.
    let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(StatusFlags {
        access: (flags & libc::O_ACCMODE) as u32,
        append: flags & libc::O_APPEND != 0,
        nonblocking: flags & libc::O_NONBLOCK != 0,
    })
}

pub(crate) fn set_nonblocking(fd: BorrowedFd<'_>, nonblocking: bool) -> io::Result<()> {
    // SAFETY: the caller keeps the native pipe descriptor open and serializes flag changes.
    let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFL) };
    if flags == -1 {
        return Err(io::Error::last_os_error());
    }
    let nonblocking = if nonblocking { libc::O_NONBLOCK } else { 0 };
    // SAFETY: F_SETFL takes the integer status flags.
    if unsafe {
        libc::fcntl(
            fd.as_raw_fd(),
            libc::F_SETFL,
            flags & !libc::O_NONBLOCK | nonblocking,
        )
    } == -1
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) fn read_pipe(fd: BorrowedFd<'_>, bytes: &mut [u8]) -> io::Result<usize> {
    // SAFETY: fd stays open and read writes at most bytes.len() bytes.
    let count = unsafe { libc::read(fd.as_raw_fd(), bytes.as_mut_ptr().cast(), bytes.len()) };
    usize::try_from(count).map_err(|_| io::Error::last_os_error())
}

pub(crate) fn write_pipe(fd: BorrowedFd<'_>, bytes: &[u8]) -> io::Result<usize> {
    // SAFETY: fd stays open and write reads at most bytes.len() bytes.
    let count = unsafe { libc::write(fd.as_raw_fd(), bytes.as_ptr().cast(), bytes.len()) };
    usize::try_from(count).map_err(|_| io::Error::last_os_error())
}

pub(crate) fn pipe_has_data(fd: BorrowedFd<'_>) -> io::Result<bool> {
    Ok(available(fd)? > 0)
}

/// Number of bytes currently readable on a pipe or socket, including zero at EOF.
pub(crate) fn available(fd: BorrowedFd<'_>) -> io::Result<i32> {
    let mut count = 0i32;
    // SAFETY: fd is live and FIONREAD writes one int into count.
    if unsafe { libc::ioctl(fd.as_raw_fd(), libc::FIONREAD, &mut count) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(count)
}

/// Every integer option of a socket. The caller names a pair of level and
/// option whose value is one `c_int`.
pub(super) fn set_socket_option(
    fd: BorrowedFd<'_>,
    level: libc::c_int,
    option: libc::c_int,
    value: libc::c_int,
) -> io::Result<()> {
    // SAFETY: the descriptor is live and the integer lives through the call,
    // which reads no more than the size that it is told.
    let status = unsafe {
        libc::setsockopt(
            fd.as_raw_fd(),
            level,
            option,
            (&raw const value).cast(),
            size_of::<libc::c_int>() as libc::socklen_t,
        )
    };
    if status < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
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

fn delay(timeout: Option<Duration>) -> io::Result<i32> {
    match timeout {
        None => Ok(-1),
        Some(duration) => i32::try_from(duration.as_nanos().div_ceil(1_000_000))
            .map_err(|_| io::ErrorKind::Unsupported.into()),
    }
}

impl Interest<'_> {
    fn request(&self) -> libc::pollfd {
        libc::pollfd {
            fd: self.fd.as_raw_fd(),
            // Darwin requires explicit interest in HUP for an eventless pipe.
            events: libc::POLLHUP
                | libc::POLLERR
                | (if self.read { libc::POLLIN } else { 0 })
                | (if self.write { libc::POLLOUT } else { 0 }),
            revents: 0,
        }
    }

    fn ready(&self, bits: i16) -> Ready {
        Ready {
            read: self.read && bits & libc::POLLIN != 0,
            write: self.write && bits & libc::POLLOUT != 0,
            hangup: bits & libc::POLLHUP != 0,
            error: bits & libc::POLLERR != 0,
            invalid: bits & libc::POLLNVAL != 0,
        }
    }
}

fn wait_native(requests: &mut [libc::pollfd], delay: i32) -> io::Result<()> {
    let count = libc::nfds_t::try_from(requests.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: requests is initialized, contiguous and exclusively borrowed.
    // Its source interests keep every fd live until this synchronous call returns.
    if unsafe { libc::poll(requests.as_mut_ptr(), count, delay) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Wait for a single control channel without allocating either poll vector.
/// The caller still owns retries, disconnect policy and the absolute deadline.
pub(crate) fn poll_one(interest: Interest<'_>, timeout: Option<Duration>) -> io::Result<Ready> {
    let mut request = interest.request();
    wait_native(std::slice::from_mut(&mut request), delay(timeout)?)?;
    Ok(interest.ready(request.revents))
}

pub(crate) fn poll(
    interests: &[Interest<'_>],
    timeout: Option<Duration>,
) -> io::Result<Vec<Ready>> {
    let delay = delay(timeout)?;
    let len = interests.len();
    const EMPTY: libc::pollfd = libc::pollfd {
        fd: -1,
        events: 0,
        revents: 0,
    };
    let mut local = [EMPTY; 16];
    let mut large;
    // A unique slot per fd is essential on Darwin. XNU associates the
    // returned event with one index, so repeated registrations may lose
    // readiness on other rows. Linux ppoll requires a result for every row.
    let (requests, direct) = if len <= local.len() {
        // Short groups (Binder, LMKD) often arrive in role order. Distinct
        // low bits prove uniqueness. Collisions only select the exact path.
        let mut seen = 0u64;
        for (slot, interest) in local.iter_mut().zip(interests) {
            *slot = interest.request();
            seen |= 1u64 << (slot.fd & 63);
        }
        (&mut local[..len], seen.count_ones() as usize == len)
    } else {
        large = interests.iter().map(Interest::request).collect::<Vec<_>>();
        let ordered = large.windows(2).all(|pair| pair[0].fd < pair[1].fd);
        (large.as_mut_slice(), ordered)
    };
    let requests = if direct {
        requests
    } else {
        // Sort just the scratch buffer. Coalesce equal fds in place, then
        // look up each original mask in O(log n) without a second index.
        requests.sort_unstable_by_key(|item| item.fd);
        let mut used = 0;
        for index in 0..requests.len() {
            let item = requests[index];
            if used > 0 && requests[used - 1].fd == item.fd {
                requests[used - 1].events |= item.events;
            } else {
                requests[used] = item;
                used += 1;
            }
        }
        &mut requests[..used]
    };
    wait_native(requests, delay)?;
    Ok(interests
        .iter()
        .enumerate()
        .map(|(i, interest)| {
            let slot = if direct {
                i
            } else {
                requests
                    .binary_search_by_key(&interest.fd.as_raw_fd(), |item| item.fd)
                    .expect("each live interest has a native slot")
            };
            interest.ready(requests[slot].revents)
        })
        .collect())
}

/// A one-byte marker on an owned nonblocking pipe.
pub(crate) fn write_marker(fd: BorrowedFd<'_>) -> io::Result<()> {
    let marker = 1u8;
    // SAFETY: the borrowed descriptor and one-byte input live through write.
    let result = unsafe { libc::write(fd.as_raw_fd(), (&marker as *const u8).cast(), 1) };
    if result == 1 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

pub(crate) fn read_marker(fd: BorrowedFd<'_>) -> io::Result<()> {
    let mut marker = 0u8;
    // SAFETY: the descriptor and one-byte output live through read.
    let result = unsafe { libc::read(fd.as_raw_fd(), (&mut marker as *mut u8).cast(), 1) };
    match result {
        1 => Ok(()),
        0 => Err(io::ErrorKind::UnexpectedEof.into()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Level-triggered read observation for Linux descriptors admitted to a looper.
pub(crate) struct ReadQueue(OwnedFd);

pub(crate) struct QueueEvent {
    #[cfg(all(test, feature = "keystore"))]
    pub exit_pid: Option<u32>,
    pub token: usize,
    /// Room to write, and not something to read.
    pub write: bool,
    pub hangup: bool,
    pub error: bool,
    /// The peer ended with an error, such as a refused connection.
    pub failed: bool,
}

/// What a descriptor is watched for, and whether only changes count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Watch {
    pub read: bool,
    pub write: bool,
    pub edge: bool,
}

/// Seal a newly acquired descriptor before publishing it to other code.
/// Prefer atomic creation flags when available. Each descriptor returned by
/// recvmsg needs its own flag, even when several name the same open file.
pub(crate) fn close_on_exec(fd: BorrowedFd<'_>) -> io::Result<()> {
    // SAFETY: the caller retains ownership of the live descriptor.
    if unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn new_queue() -> io::Result<OwnedFd> {
    // SAFETY: kqueue returns a newly owned descriptor on success.
    let fd = unsafe { libc::kqueue() };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: kqueue transferred ownership to the caller.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    close_on_exec(fd.as_fd())?;
    Ok(fd)
}

/// Subscribe or unsubscribe, without taking any event. The errno is that of
/// the kernel, and the caller decides what a refusal means. Whoever names a
/// descriptor in `change` keeps it open while it is watched.
pub(super) fn register(queue: BorrowedFd<'_>, change: &libc::kevent) -> io::Result<()> {
    // SAFETY: a live queue and one initialized change, read during the call.
    // There is no room for events, so the kernel writes nothing.
    if unsafe {
        libc::kevent(
            queue.as_raw_fd(),
            change,
            1,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
        )
    } < 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl ReadQueue {
    pub(crate) fn new() -> io::Result<Self> {
        new_queue().map(Self)
    }

    pub(crate) fn change(&self, fd: BorrowedFd<'_>, token: Option<usize>) -> io::Result<()> {
        self.change_raw(fd.as_raw_fd(), token)
    }

    pub(crate) fn forget(&self, fd: BorrowedFd<'_>) {
        let _ = self.watch(fd, 0, Watch::default());
    }

    /// Replace what the descriptor is watched for. Watching again reports a
    /// state that is already there, also by edge.
    pub(crate) fn watch(&self, fd: BorrowedFd<'_>, token: usize, watch: Watch) -> io::Result<()> {
        for (filter, wanted) in [
            (libc::EVFILT_READ, watch.read),
            (libc::EVFILT_WRITE, watch.write),
        ] {
            match self.apply(fd.as_raw_fd(), filter, libc::EV_DELETE, 0) {
                Err(error) if error.raw_os_error() != Some(libc::ENOENT) => return Err(error),
                _ => {}
            }
            if wanted {
                let edge = if watch.edge { libc::EV_CLEAR } else { 0 };
                let flags = libc::EV_ADD | libc::EV_ENABLE | edge;
                self.apply(fd.as_raw_fd(), filter, flags, token)?;
            }
        }
        Ok(())
    }

    fn change_raw(&self, fd: i32, token: Option<usize>) -> io::Result<()> {
        let flags = if token.is_some() {
            libc::EV_ADD | libc::EV_ENABLE
        } else {
            libc::EV_DELETE
        };
        self.apply(fd, libc::EVFILT_READ, flags, token.unwrap_or(0))
    }

    fn apply(&self, fd: i32, filter: i16, flags: u16, token: usize) -> io::Result<()> {
        let change = libc::kevent {
            ident: fd as _,
            filter,
            flags,
            fflags: 0,
            data: 0,
            udata: token as *mut libc::c_void,
        };
        register(self.0.as_fd(), &change)
    }

    pub(crate) fn wait(
        &self,
        capacity: usize,
        timeout: Option<Duration>,
    ) -> io::Result<Vec<QueueEvent>> {
        let timeout = timeout.map(|d| libc::timespec {
            tv_sec: d.as_secs() as _,
            tv_nsec: d.subsec_nanos() as _,
        });
        let limit = i32::try_from(capacity).map_err(|_| io::ErrorKind::InvalidInput)?;
        // Small control queues need no heap scratch, even on timeout. Keep
        // the full native capacity for epoll and pass zero through unchanged.
        let mut local = [std::mem::MaybeUninit::<libc::kevent>::uninit(); 16];
        let mut large;
        let output = if capacity <= local.len() {
            &mut local[..capacity]
        } else {
            large = vec![std::mem::MaybeUninit::uninit(); capacity];
            large.as_mut_slice()
        };
        // SAFETY: kevent initializes the reported prefix of the owned output.
        let count = unsafe {
            libc::kevent(
                self.0.as_raw_fd(),
                std::ptr::null(),
                0,
                output.as_mut_ptr().cast(),
                limit,
                timeout.as_ref().map_or(std::ptr::null(), |t| t),
            )
        };
        if count < 0 {
            return Err(io::Error::last_os_error());
        }
        let ready = output
            .get(..count as usize)
            .ok_or(io::ErrorKind::InvalidData)?;
        Ok(ready
            .iter()
            .map(|entry| {
                // SAFETY: elements before the reported count were initialized by kevent.
                let event = unsafe { entry.assume_init_ref() };
                QueueEvent {
                    #[cfg(all(test, feature = "keystore"))]
                    exit_pid: (event.filter == libc::EVFILT_PROC
                        && event.fflags & libc::NOTE_EXIT != 0
                        && event.flags & libc::EV_ERROR == 0)
                        .then_some(event.ident as u32),
                    token: event.udata as usize,
                    write: event.filter == libc::EVFILT_WRITE,
                    hangup: event.flags & libc::EV_EOF != 0,
                    error: event.flags & libc::EV_ERROR != 0,
                    failed: event.flags & libc::EV_EOF != 0 && event.fflags != 0,
                }
            })
            .collect())
    }
}

impl AsFd for ReadQueue {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl ReadQueue {
    pub(crate) fn arm_timer(
        &self,
        nanos: i64,
        repeating: bool,
        continuous: bool,
    ) -> io::Result<()> {
        let flags = if nanos == 0 {
            libc::EV_DELETE
        } else {
            libc::EV_ADD | libc::EV_ENABLE | if repeating { 0 } else { libc::EV_ONESHOT }
        };
        let change = libc::kevent {
            ident: 1,
            filter: libc::EVFILT_TIMER,
            flags,
            // sys/event.h NOTE_MACH_CONTINUOUS_TIME. Include sleep without waking the Mac.
            fflags: libc::NOTE_NSECONDS | if continuous { 0x80 } else { 0 },
            data: nanos as _,
            udata: std::ptr::null_mut(),
        };
        match register(self.0.as_fd(), &change) {
            Err(error) if nanos == 0 && error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }

    pub(crate) fn read_timer(&self, nonblocking: bool) -> io::Result<Option<u64>> {
        let timeout = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let mut event = std::mem::MaybeUninit::<libc::kevent>::uninit();
        // SAFETY: there is one writable event slot, initialized on return count 1.
        let count = unsafe {
            libc::kevent(
                self.0.as_raw_fd(),
                std::ptr::null(),
                0,
                event.as_mut_ptr(),
                1,
                if nonblocking {
                    &timeout
                } else {
                    std::ptr::null()
                },
            )
        };
        if count < 0 {
            return Err(io::Error::last_os_error());
        }
        if count == 0 {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        // SAFETY: count 1 initialized the event slot.
        let event = unsafe { event.assume_init() };
        if event.filter == libc::EVFILT_READ && event.flags & libc::EV_ERROR == 0 {
            return Ok(None);
        }
        if event.filter != libc::EVFILT_TIMER
            || event.data <= 0
            || event.flags & libc::EV_ERROR != 0
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(event.data as u64))
    }
}

// notify.h owns the fd until the last token is cancelled. No NOTIFY_REUSE.
pub(crate) struct Notification {
    fd: libc::c_int,
    token: libc::c_int,
}

unsafe extern "C" {
    fn notify_register_file_descriptor(
        name: *const libc::c_char,
        fd: *mut libc::c_int,
        flags: libc::c_int,
        token: *mut libc::c_int,
    ) -> u32;
    fn notify_cancel(token: libc::c_int) -> u32;
}

impl AsFd for Notification {
    fn as_fd(&self) -> BorrowedFd<'_> {
        // SAFETY: libnotify keeps this private descriptor open through Drop.
        unsafe { BorrowedFd::borrow_raw(self.fd) }
    }
}

impl Drop for Notification {
    fn drop(&mut self) {
        // SAFETY: this unique registration was created by subscribe and is never shared with C.
        unsafe {
            notify_cancel(self.token);
        }
    }
}

impl Notification {
    pub(crate) fn watch_clock(queue: &ReadQueue) -> io::Result<Self> {
        let changes = Self::subscribe(c"com.apple.system.clock_set")?;
        queue.change(changes.as_fd(), Some(1))?;
        Ok(changes)
    }

    pub(crate) fn subscribe(name: &std::ffi::CStr) -> io::Result<Self> {
        let mut fd = -1;
        let mut token = -1;
        // SAFETY: name is terminated and the two output slots are exclusive
        // throughout registration. libnotify owns fd until notify_cancel.
        let code =
            unsafe { notify_register_file_descriptor(name.as_ptr(), &mut fd, 0, &mut token) };
        if code != 0 {
            return Err(io::Error::other(format!(
                "notify registration failed: {code}"
            )));
        }
        let changes = Self { fd, token };
        set_nonblocking(changes.as_fd(), true)?;
        Ok(changes)
    }

    pub(crate) fn consume(&self) -> io::Result<()> {
        if read_pipe(self.as_fd(), &mut [0; 4])? != 4 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }
}
