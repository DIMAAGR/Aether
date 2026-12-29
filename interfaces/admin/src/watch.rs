//! Wakes an interface when a watched file or directory changes.
//!
//! One kernel queue blocks one thread. Nothing runs while the files are idle,
//! so an open page costs no periodic wakeup. Descriptors use `O_EVTONLY`,
//! which never delays the owner of the file.
use std::{
    fs::File,
    io,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

const O_EVTONLY: i32 = 0x8000;
const STOP: usize = 1;
/// Bursts from the executor become one refresh.
const SETTLE: Duration = Duration::from_millis(150);

pub struct Watch {
    queue: Arc<OwnedFd>,
    thread: Option<JoinHandle<()>>,
    files: Vec<(PathBuf, u64, u64)>,
    failed: Arc<AtomicBool>,
}

fn change(ident: usize, filter: i16, flags: u16, fflags: u32) -> libc::kevent {
    libc::kevent {
        ident,
        filter,
        flags,
        fflags,
        data: 0,
        udata: std::ptr::null_mut(),
    }
}

fn submit(queue: &OwnedFd, events: &[libc::kevent]) -> io::Result<()> {
    // SAFETY: the queue is open, the change list is a live slice and no output
    // buffer is requested.
    let n = unsafe {
        libc::kevent(
            queue.as_raw_fd(),
            events.as_ptr(),
            events.len() as i32,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
        )
    };
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn wait(queue: &OwnedFd) -> Option<libc::kevent> {
    let mut out = change(0, 0, 0, 0);
    loop {
        // SAFETY: the queue is open and `out` is writable for one event.
        let n = unsafe {
            libc::kevent(
                queue.as_raw_fd(),
                std::ptr::null(),
                0,
                &mut out,
                1,
                std::ptr::null(),
            )
        };
        match n {
            1 => return Some(out),
            _ if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted => (),
            _ => return None,
        }
    }
}

fn distinct(paths: &[PathBuf]) -> Vec<&PathBuf> {
    let mut names: Vec<_> = paths.iter().collect();
    names.sort_unstable();
    names.dedup();
    names
}

impl Watch {
    /// A failed wait has no listener. Its last notification tells Studio
    /// to retry on the fallback timer instead of trusting stale coverage.
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    /// Directory enumeration order can change without changing coverage.
    pub fn covers(&self, paths: &[PathBuf]) -> bool {
        if self.failed() {
            return false;
        }
        let mut active = self.files.iter();
        for path in distinct(paths) {
            let meta = match path.symlink_metadata() {
                Ok(meta) => meta,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(_) => return false,
            };
            if !active
                .next()
                .is_some_and(|(p, dev, ino)| p == path && *dev == meta.dev() && *ino == meta.ino())
            {
                return false;
            }
        }
        active.next().is_none()
    }
    pub fn files(&self) -> usize {
        if self.failed() { 0 } else { self.files.len() }
    }

    /// Absent optional paths can appear under a watched directory. With no
    /// reachable path the caller must poll until it can install a listener.
    pub fn new(paths: &[PathBuf], notify: impl Fn() + Send + 'static) -> io::Result<Self> {
        // SAFETY: kqueue takes no argument and returns a new descriptor.
        let fd = unsafe { libc::kqueue() };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the descriptor was just created and has no other owner.
        let queue = Arc::new(unsafe { OwnedFd::from_raw_fd(fd) });
        // Record identities of handles actually passed to kevent. A partial
        // subscription after e.g. EMFILE cannot cover the whole page.
        let paths = distinct(paths);
        let mut known = Vec::with_capacity(paths.len());
        let mut files = Vec::with_capacity(paths.len());
        for path in paths {
            let file = match File::options()
                .read(true)
                .custom_flags(O_EVTONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
                .open(path)
            {
                Ok(file) => file,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            let meta = file.metadata()?;
            known.push((path.clone(), meta.dev(), meta.ino()));
            files.push(file);
        }
        if files.is_empty() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let fflags = libc::NOTE_WRITE | libc::NOTE_EXTEND | libc::NOTE_DELETE | libc::NOTE_RENAME;
        let mut changes = Vec::with_capacity(files.len() + 1);
        changes.extend(files.iter().map(|f| {
            change(
                f.as_raw_fd() as usize,
                libc::EVFILT_VNODE,
                libc::EV_ADD | libc::EV_CLEAR,
                fflags,
            )
        }));
        changes.push(change(
            STOP,
            libc::EVFILT_USER,
            libc::EV_ADD | libc::EV_CLEAR,
            0,
        ));
        submit(&queue, &changes)?;
        let own = queue.clone();
        let failed = Arc::new(AtomicBool::new(false));
        let failure = failed.clone();
        let thread = std::thread::Builder::new()
            .name("aether-watch".into())
            .spawn(move || {
                let _files = files;
                while let Some(e) = wait(&own) {
                    if e.filter == libc::EVFILT_USER {
                        return;
                    }
                    notify();
                    std::thread::sleep(SETTLE);
                }
                failure.store(true, Ordering::Release);
                notify();
            })?;
        Ok(Self {
            queue,
            thread: Some(thread),
            files: known,
            failed,
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if self.failed() {
            return;
        }
        let _ = submit(
            &self.queue,
            &[change(STOP, libc::EVFILT_USER, 0, libc::NOTE_TRIGGER)],
        );
        // The thread ends by itself. Joining could hold a frame for `SETTLE`.
        drop(self.thread.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, sync::mpsc};
    #[test]
    fn wakes_on_append_and_stops_on_drop() {
        let path = std::env::temp_dir().join(format!("aether-watch-{}", std::process::id()));
        let mut file = File::create(&path).unwrap();
        let (tx, rx) = mpsc::channel();
        let watch = Watch::new(&[path.clone(), "/missing".into()], move || {
            let _ = tx.send(());
        })
        .unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
        file.write_all(b"x").unwrap();
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(watch.covers(std::slice::from_ref(&path)) && watch.files() == 1);
        // An editor that saves by renaming leaves the old file behind.
        let next = path.with_extension("next");
        std::fs::write(&next, "y").unwrap();
        std::fs::rename(&next, &path).unwrap();
        assert!(!watch.covers(std::slice::from_ref(&path)));
        drop(watch);
        // The sender lives in the thread, so a closed channel proves the end.
        let end = std::time::Instant::now();
        while rx.recv_timeout(Duration::from_secs(2)).is_ok() {}
        assert!(end.elapsed() < Duration::from_secs(2));
        let _ = std::fs::remove_file(path);
    }
}
