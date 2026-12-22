//! Notice when names appear in or leave directories.
use std::{
    fs::File,
    io,
    os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
    ptr,
};

/// A queue that is readable while a directory changed and nobody asked which.
pub(crate) struct DirectoryChanges(OwnedFd);

impl AsFd for DirectoryChanges {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl DirectoryChanges {
    pub(crate) fn new() -> io::Result<Self> {
        // SAFETY: kqueue takes no argument and returns a new descriptor.
        let queue = unsafe { libc::kqueue() };
        if queue < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the successful call returned an exclusively owned descriptor.
        let queue = unsafe { OwnedFd::from_raw_fd(queue) };
        // SAFETY: queue is live and F_SETFD takes an integer.
        if unsafe { libc::fcntl(queue.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(queue))
    }

    /// Follow `directory` until it closes. Its descriptor is its name here.
    pub(crate) fn follow(&self, directory: &File) -> io::Result<()> {
        let change = libc::kevent {
            ident: directory.as_raw_fd() as usize,
            filter: libc::EVFILT_VNODE,
            flags: libc::EV_ADD | libc::EV_CLEAR,
            fflags: libc::NOTE_WRITE,
            data: 0,
            udata: ptr::null_mut(),
        };
        // SAFETY: one initialized change and no output array.
        if unsafe {
            libc::kevent(
                self.0.as_raw_fd(),
                &change,
                1,
                ptr::null_mut(),
                0,
                ptr::null(),
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// The descriptor of one changed directory, without waiting.
    pub(crate) fn next(&self) -> Option<i32> {
        let mut event = std::mem::MaybeUninit::<libc::kevent>::uninit();
        let now = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: event has room for the single result that is asked for.
        let count = unsafe {
            libc::kevent(
                self.0.as_raw_fd(),
                ptr::null(),
                0,
                event.as_mut_ptr(),
                1,
                &now,
            )
        };
        // SAFETY: a positive count means the kernel filled the event.
        (count > 0).then(|| unsafe { event.assume_init() }.ident as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platforms::fd_events::{Interest, poll};
    use std::{fs, time::Duration};

    #[test]
    fn a_waiting_poll_wakes_when_a_name_appears() {
        let root = std::env::temp_dir().join(format!("directory-changes-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let directory = File::open(&root).unwrap();
        let changes = DirectoryChanges::new().unwrap();
        changes.follow(&directory).unwrap();
        let ready = |wait| {
            let interest = Interest {
                fd: changes.as_fd(),
                read: true,
                write: false,
            };
            poll(&[interest], Some(wait)).unwrap()[0].read
        };
        assert!(!ready(Duration::ZERO));
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| ready(Duration::from_secs(5)));
            fs::write(root.join("new"), b"").unwrap();
            assert!(waiting.join().unwrap());
        });
        assert_eq!(changes.next(), Some(directory.as_raw_fd()));
        assert!(!ready(Duration::ZERO) && changes.next().is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}
