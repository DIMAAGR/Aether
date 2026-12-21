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
    sync::Arc,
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
    files: Vec<(PathBuf, u64)>,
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

fn identities(paths: &[PathBuf]) -> Vec<(PathBuf, u64)> {
    paths
        .iter()
        .filter_map(|p| Some((p.clone(), p.metadata().ok()?.ino())))
        .collect()
}

impl Watch {
    /// Whether the watch still covers what `paths` name now. A file that was
    /// created or replaced since then needs a new one.
    pub fn covers(&self, paths: &[PathBuf]) -> bool {
        identities(paths) == self.files
    }
    pub fn files(&self) -> usize {
        self.files.len()
    }
    /// Paths that do not exist are ignored. Dropping the value stops it.
    pub fn new(paths: &[PathBuf], notify: impl Fn() + Send + 'static) -> io::Result<Self> {
        // SAFETY: kqueue takes no argument and returns a new descriptor.
        let fd = unsafe { libc::kqueue() };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the descriptor was just created and has no other owner.
        let queue = Arc::new(unsafe { OwnedFd::from_raw_fd(fd) });
        // Taken before the files open, so a change in between is not lost.
        let known = identities(paths);
        let files: Vec<File> = paths
            .iter()
            .filter_map(|p| {
                File::options()
                    .read(true)
                    .custom_flags(O_EVTONLY | libc::O_CLOEXEC)
                    .open(p)
                    .ok()
            })
            .collect();
        let fflags = libc::NOTE_WRITE | libc::NOTE_EXTEND | libc::NOTE_DELETE | libc::NOTE_RENAME;
        let mut changes: Vec<_> = files
            .iter()
            .map(|f| {
                change(
                    f.as_raw_fd() as usize,
                    libc::EVFILT_VNODE,
                    libc::EV_ADD | libc::EV_CLEAR,
                    fflags,
                )
            })
            .collect();
        changes.push(change(
            STOP,
            libc::EVFILT_USER,
            libc::EV_ADD | libc::EV_CLEAR,
            0,
        ));
        submit(&queue, &changes)?;
        let own = queue.clone();
        let thread = std::thread::Builder::new()
            .name("aether-watch".into())
            .spawn(move || {
                let _files = files;
                while let Some(e) = wait(&own) {
                    if e.filter == libc::EVFILT_USER {
                        break;
                    }
                    notify();
                    std::thread::sleep(SETTLE);
                }
            })?;
        Ok(Self {
            queue,
            thread: Some(thread),
            files: known,
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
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
