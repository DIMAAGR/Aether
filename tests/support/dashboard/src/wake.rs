//! One pipe that ends the wait of the interface.
//!
//! Changed files, signals and resizes write to it. The terminal is the other
//! descriptor, so an idle interface blocks in the kernel with no timer.
use std::{
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, RawFd},
        unix::net::UnixStream,
    },
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub struct Wake {
    read: UnixStream,
    write: UnixStream,
    files: Arc<AtomicBool>,
}

impl Wake {
    pub fn new() -> io::Result<Self> {
        let (read, write) = UnixStream::pair()?;
        read.set_nonblocking(true)?;
        write.set_nonblocking(true)?;
        for signal in [
            signal_hook::consts::SIGWINCH,
            signal_hook::consts::SIGTERM,
            signal_hook::consts::SIGINT,
            signal_hook::consts::SIGHUP,
        ] {
            signal_hook::low_level::pipe::register(signal, write.try_clone()?)?;
        }
        Ok(Self {
            read,
            write,
            files: Arc::default(),
        })
    }
    /// Callback for a file watch. It may run on any thread.
    pub fn notifier(&self) -> io::Result<impl Fn() + Send + 'static> {
        let files = self.files.clone();
        let write = self.write.try_clone()?;
        Ok(move || {
            files.store(true, Ordering::Release);
            // A full pipe already guarantees the wakeup.
            let _ = (&write).write(&[0]);
        })
    }
    /// Whether a watched file changed since the last call.
    pub fn changed(&self) -> bool {
        self.files.swap(false, Ordering::AcqRel)
    }
    /// Blocks until input, a write to the pipe, or the deadline.
    pub fn wait(&mut self, input: RawFd, until: Option<Instant>) -> io::Result<()> {
        let mut fds = [input, self.read.as_raw_fd()].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        let timeout = until.map_or(-1, |t| {
            // Rounded up, so the deadline has passed when poll returns.
            let left = t.saturating_duration_since(Instant::now()) + Duration::from_micros(999);
            left.as_millis().min(i32::MAX as u128) as i32
        });
        // SAFETY: the array holds two live records for the whole call, and the
        // kernel writes only their `revents`.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout) };
        if n < 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
        let mut sink = [0; 64];
        while self.read.read(&mut sink).is_ok_and(|n| n == sink.len()) {}
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ends_the_wait_for_files_input_and_deadlines() {
        let mut wake = Wake::new().unwrap();
        let (input, mut terminal) = UnixStream::pair().unwrap();
        let fd = input.as_raw_fd();
        let start = Instant::now();
        wake.wait(fd, Some(start + Duration::from_millis(30)))
            .unwrap();
        assert!(start.elapsed() >= Duration::from_millis(30) && !wake.changed());
        let notify = wake.notifier().unwrap();
        std::thread::spawn(notify);
        wake.wait(fd, None).unwrap();
        assert!(wake.changed() && !wake.changed());
        terminal.write_all(b"q").unwrap();
        wake.wait(fd, None).unwrap();
        assert!(!wake.changed());
    }
}
