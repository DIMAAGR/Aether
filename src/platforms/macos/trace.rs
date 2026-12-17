//! Append-only trace and producer lifetime, observed on a single Darwin queue.
use super::fd_events::new_queue;
use std::{
    fs::File,
    io,
    os::fd::{AsRawFd, OwnedFd},
    time::Instant,
};

const INVALID: u32 = libc::NOTE_DELETE | libc::NOTE_RENAME | libc::NOTE_REVOKE;

pub(crate) struct Watch(OwnedFd);

impl Watch {
    pub(crate) fn new(log: &File, pid: u32) -> io::Result<Self> {
        let queue = new_queue()?;
        let file = libc::kevent {
            ident: log.as_raw_fd() as usize,
            filter: libc::EVFILT_VNODE,
            flags: libc::EV_ADD | libc::EV_CLEAR,
            fflags: libc::NOTE_WRITE | libc::NOTE_EXTEND | INVALID,
            data: 0,
            udata: std::ptr::null_mut(),
        };
        let producer = libc::kevent {
            ident: pid as usize,
            filter: libc::EVFILT_PROC,
            flags: libc::EV_ADD | libc::EV_ONESHOT,
            fflags: libc::NOTE_EXIT,
            ..file
        };
        let changes = [file, producer];
        // SAFETY: Both records are initialized and borrowed synchronously, with
        // no output buffer. The caller keeps the file live and owns child reaping.
        if unsafe {
            libc::kevent(
                queue.as_raw_fd(),
                changes.as_ptr(),
                2,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(queue))
    }

    pub(crate) fn producer_exited(&self, deadline: Instant) -> io::Result<bool> {
        loop {
            let delay = deadline
                .checked_duration_since(Instant::now())
                .ok_or(io::ErrorKind::TimedOut)?;
            let timeout = libc::timespec {
                tv_sec: delay.as_secs() as _,
                tv_nsec: delay.subsec_nanos() as _,
            };
            let mut events = [std::mem::MaybeUninit::<libc::kevent>::uninit(); 2];
            // SAFETY: The queue is live. Darwin writes at most two complete
            // records into the owned array and retains neither pointer.
            let n = unsafe {
                libc::kevent(
                    self.0.as_raw_fd(),
                    std::ptr::null(),
                    0,
                    events.as_mut_ptr().cast(),
                    2,
                    &timeout,
                )
            };
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(e);
            }
            if n == 0 {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let mut exited = false;
            for event in &events[..n as usize] {
                // SAFETY: Only the initialized prefix reported by kevent is read.
                let e = unsafe { event.assume_init() };
                if e.flags & libc::EV_ERROR != 0 {
                    return Err(io::Error::from_raw_os_error(e.data as i32));
                }
                if e.filter == libc::EVFILT_PROC {
                    exited = true
                } else if e.fflags & INVALID != 0 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
            }
            return Ok(exited);
        }
    }
}
