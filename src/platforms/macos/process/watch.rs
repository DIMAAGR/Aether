//! Observe and signal only the unreaped child held by the caller.
use super::super::fd_events::{ReadQueue, read_pipe, set_nonblocking};
use std::io;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::process::{Child, ExitStatus};
use std::time::{Duration, Instant};

#[cfg(feature = "keystore")]
fn terminate_child(child: &mut Child) -> io::Result<bool> {
    if child.try_wait()?.is_some() {
        return Ok(false);
    }
    let pid = i32::try_from(child.id()).map_err(|_| io::ErrorKind::InvalidInput)?;
    if pid <= 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // SAFETY: the caller exclusively owns this unreaped Child. An exit
    // racing with kill cannot release the PID until the caller waits.
    if unsafe { libc::kill(pid, libc::SIGTERM) } == -1 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            return Ok(false);
        }
        return Err(error);
    }
    Ok(true)
}

/// Ends this process when the one that started it goes away without a word,
/// as after a SIGKILL. A session holds its volume while one process of it
/// lives, so no app of that volume would open again.
pub fn follow_parent() -> io::Result<()> {
    let queue = ReadQueue::new()?;
    // SAFETY: getppid has no arguments and cannot fail.
    let parent = unsafe { libc::getppid() };
    let change = move || libc::kevent {
        ident: parent as _,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD | libc::EV_ONESHOT,
        fflags: libc::NOTE_EXIT,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    let wait = move |changes: &[libc::kevent], events: &mut [libc::kevent]| {
        // SAFETY: both slices are live and exclusive for the call, with their
        // own lengths, and the queue belongs to the closure.
        unsafe {
            libc::kevent(
                queue.as_fd().as_raw_fd(),
                changes.as_ptr(),
                changes.len() as _,
                events.as_mut_ptr(),
                events.len() as _,
                std::ptr::null(),
            )
        }
    };
    if parent > 1 && wait(&[change()], &mut []) < 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(error);
        }
    }
    // It may have left before the subscription, and launchd took its place.
    // SAFETY: as above.
    if parent <= 1 || unsafe { libc::getppid() } != parent {
        return Err(io::ErrorKind::NotConnected.into());
    }
    std::thread::Builder::new()
        .name("parent-watch".into())
        .stack_size(64 << 10)
        .spawn(move || {
            let mut event = [change()];
            while wait(&[], &mut event) < 1 {}
            // SAFETY: nobody is left to hand anything over to.
            unsafe { libc::_exit(1) }
        })?;
    Ok(())
}

/// Owned waitpid endpoints used by Command and by the Mach-port launcher.
/// The implementation owns collection exclusively and caches a final status.
pub(crate) trait WaitChild {
    fn id(&self) -> u32;
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>>;
    fn wait(&mut self) -> io::Result<ExitStatus>;
}

impl WaitChild for Child {
    fn id(&self) -> u32 {
        self.id()
    }
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.try_wait()
    }
    fn wait(&mut self) -> io::Result<ExitStatus> {
        self.wait()
    }
}

/// Watch only an owned, unreaped child. Token zero is reserved for exit.
/// None means that the registration succeeded. A child already reaped
/// during registration returns its final status instead.
pub(crate) fn watch_child(
    queue: &ReadQueue,
    child: &mut impl WaitChild,
    start: Instant,
    timeout: Duration,
) -> io::Result<Option<ExitStatus>> {
    let change = libc::kevent {
        ident: child.id() as _,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD | libc::EV_ONESHOT,
        fflags: libc::NOTE_EXIT,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    loop {
        // SAFETY: a live private kqueue and one initialized change, no output
        // slots. Closing the owned queue removes the subscription on all paths.
        let registered = unsafe {
            libc::kevent(
                queue.as_fd().as_raw_fd(),
                &change,
                1,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
            )
        };
        if registered >= 0 {
            break;
        }
        let error = io::Error::last_os_error();
        // Darwin may already have removed a short-lived child before EV_ADD.
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        // During exit Darwin can reject EVFILT_PROC before waitpid(WNOHANG)
        // can reap our child. No PID lookup grants ownership. Retry only
        // this registration race, with bounded backoff and the same deadline.
        // A large process takes far longer than a few tries to finish exiting.
        if error.raw_os_error() == Some(libc::ESRCH) {
            let left = timeout.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(left.min(Duration::from_millis(1)));
            if let Some(status) = child.try_wait()? {
                return Ok(Some(status));
            }
            if start.elapsed() >= timeout {
                return Err(io::ErrorKind::TimedOut.into());
            }
            continue;
        }
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
        if start.elapsed() >= timeout {
            return Err(io::ErrorKind::TimedOut.into());
        }
    }
    Ok(None)
}

/// One subscription for the caller's unreaped child. The status always comes
/// from the owner via waitpid. No other thread may reap this child.
pub(crate) fn wait_for_exit<const N: usize>(
    child: &mut impl WaitChild,
    timeout: Duration,
    pipes: [BorrowedFd<'_>; N],
    capture: impl FnMut(usize, &[u8]),
) -> io::Result<Option<ExitStatus>> {
    watch_and_wait(child, timeout, pipes, capture, |_| Ok(()))
}

/// Arm NOTE_EXIT before signalling. A service may exit immediately on
/// SIGTERM while Darwin still has no status available to waitpid.
#[cfg(all(test, feature = "keystore"))]
pub(crate) fn terminate_and_wait(
    child: &mut Child,
    timeout: Duration,
) -> io::Result<Option<ExitStatus>> {
    Ok(terminate_observed(child, timeout)?.map(|exit| exit.status))
}

#[cfg(feature = "keystore")]
pub(crate) struct StopObservation {
    pub(crate) status: ExitStatus,
    /// kill succeeded. This does not establish which sender caused the exit.
    pub(crate) sent: bool,
}

/// A worker withdrawal may consume an existing status. An intentional
/// service stop additionally needs evidence of a successful signal request.
/// Keep one preflight here and recheck after NOTE_EXIT has been armed.
#[cfg(feature = "keystore")]
pub(crate) fn terminate_observed(
    child: &mut Child,
    timeout: Duration,
) -> io::Result<Option<StopObservation>> {
    if let Some(status) = child.try_wait()? {
        return Ok(Some(StopObservation {
            status,
            sent: false,
        }));
    }
    if timeout.is_zero() {
        return Ok(None);
    }
    let mut sent = false;
    let status = watch_and_wait(
        child,
        timeout,
        [],
        |_, _| {},
        |child| {
            sent = terminate_child(child)?;
            Ok(())
        },
    )?;
    Ok(status.map(|status| StopObservation { status, sent }))
}

fn watch_and_wait<const N: usize, C: WaitChild>(
    child: &mut C,
    timeout: Duration,
    pipes: [BorrowedFd<'_>; N],
    mut capture: impl FnMut(usize, &[u8]),
    registered: impl FnOnce(&mut C) -> io::Result<()>,
) -> io::Result<Option<ExitStatus>> {
    let start = Instant::now();
    let queue = ReadQueue::new()?;
    for (index, fd) in pipes.iter().copied().enumerate() {
        set_nonblocking(fd, true)?;
        queue.change(fd, Some(index))?;
    }
    if timeout.is_zero() {
        return child.try_wait();
    }
    let mut buffer = [0u8; 16384];
    match watch_child(&queue, child, start, timeout) {
        Ok(None) => {}
        Err(e) if e.kind() == io::ErrorKind::TimedOut => return child.try_wait(),
        other => return other,
    }
    registered(child)?;
    // Close the race with an exit before subscription, including zombies.
    if let Some(status) = child.try_wait()? {
        return Ok(Some(status));
    }
    loop {
        let left = timeout.saturating_sub(start.elapsed());
        if left.is_zero() {
            return child.try_wait();
        }
        let limit = libc::timespec {
            tv_sec: left.as_secs().min(i32::MAX as u64) as _,
            tv_nsec: left.subsec_nanos() as _,
        };
        let mut event = std::mem::MaybeUninit::<libc::kevent>::uninit();
        // SAFETY: one writable event, no changes, timeout valid through kevent.
        let count = unsafe {
            libc::kevent(
                queue.as_fd().as_raw_fd(),
                std::ptr::null(),
                0,
                event.as_mut_ptr(),
                1,
                &limit,
            )
        };
        if count < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if count == 0 {
            continue;
        }
        // SAFETY: kevent returned one complete event in the sole output slot.
        let event = unsafe { event.assume_init() };
        if event.flags & libc::EV_ERROR != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if event.filter == libc::EVFILT_READ {
            let index = event.udata as usize;
            let fd = *pipes.get(index).ok_or(io::ErrorKind::InvalidData)?;
            if event.ident != fd.as_raw_fd() as _ {
                return Err(io::ErrorKind::InvalidData.into());
            }
            // Level triggered. One bounded read per turn keeps the other
            // stream, the exit event and the original deadline observable.
            match read_pipe(fd, &mut buffer) {
                Ok(0) => queue.change(fd, None)?,
                Ok(n) => capture(index, &buffer[..n]),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                    ) => {}
                Err(e) => return Err(e),
            }
            continue;
        }
        if event.filter != libc::EVFILT_PROC
            || event.ident != child.id() as _
            || event.fflags & libc::NOTE_EXIT == 0
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        return child.wait().map(Some);
    }
}
