//! How a user's own tool asks something of a session that is already open.
//!
//! A FIFO inside the private directory the session has locked. Opening it for
//! writing fails while nobody reads, so there is no process id to record, to
//! go stale or to search for. Signals that ask a process to end arrive at the
//! same place, and only the second one is allowed to cut the session short.
use super::{fd_events, private_files};
use std::{
    ffi::CStr,
    fs::File,
    io,
    os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd},
    os::unix::fs::{FileTypeExt, MetadataExt},
    sync::atomic::{AtomicBool, Ordering},
};

const NAME: &CStr = c"control";
/// A session without a window, which only other apps use. It is not the app
/// that its user opened, so what asks that one never reaches it.
const BACKGROUND: &CStr = c"background";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    Show,
    Close,
}

impl Request {
    fn byte(self) -> u8 {
        match self {
            Self::Show => b's',
            Self::Close => b'c',
        }
    }
}

pub(crate) struct SessionControl {
    name: &'static CStr,
    directory: File,
    fifo: File,
    queue: OwnedFd,
    closing: bool,
    signals: Option<Signals>,
}

/// The supervisor must restore flags and handler masks too. Darwin's
/// signal() only returns the pointer, losing e.g. the SA_SIGINFO convention.
struct Signals([Option<libc::sigaction>; ENDING.len()]);

static TAKEN: AtomicBool = AtomicBool::new(false);
static RESTORE_FAILED: AtomicBool = AtomicBool::new(false);
const ENDING: [libc::c_int; 3] = [libc::SIGINT, libc::SIGHUP, libc::SIGTERM];

extern "C" fn noted(_: libc::c_int) {}

impl Signals {
    /// A terminal sends SIGINT and SIGHUP to every process of the session.
    /// Ignoring them is inherited, so the workers leave in order with the
    /// supervisor. SIGTERM keeps its meaning for them: a handler does not
    /// survive exec. The queue sees the signals under both dispositions.
    fn take(queue: &OwnedFd) -> io::Result<Option<Self>> {
        if TAKEN.swap(true, Ordering::AcqRel) {
            if RESTORE_FAILED.load(Ordering::Acquire) {
                return Err(io::Error::other(
                    "falha anterior ao restaurar sinais da sessão",
                ));
            }
            return Ok(None);
        }
        // From here on Drop owns TAKEN and the successfully replaced prefix.
        // The caller still owns the queue and closes it on any setup error.
        let mut saved = Self([None; ENDING.len()]);
        for (signal, before) in ENDING.into_iter().zip(&mut saved.0) {
            let change = libc::kevent {
                ident: signal as _,
                filter: libc::EVFILT_SIGNAL,
                flags: libc::EV_ADD | libc::EV_CLEAR,
                fflags: 0,
                data: 0,
                udata: std::ptr::null_mut(),
            };
            let handler = match signal {
                libc::SIGTERM => noted as extern "C" fn(libc::c_int) as libc::sighandler_t,
                _ => libc::SIG_IGN,
            };
            let action = libc::sigaction {
                sa_sigaction: handler,
                sa_mask: 0,
                sa_flags: libc::SA_RESTART,
            };
            // SAFETY: one initialized change on a live queue, then SIG_IGN
            // or a static one-argument C handler. Only successful sigaction
            // initializes the previous disposition in the separate slot.
            unsafe {
                if libc::kevent(
                    queue.as_raw_fd(),
                    &change,
                    1,
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null(),
                ) < 0
                {
                    return Err(io::Error::last_os_error());
                }
                let mut previous = std::mem::MaybeUninit::uninit();
                if libc::sigaction(signal, &action, previous.as_mut_ptr()) != 0 {
                    return Err(io::Error::last_os_error());
                }
                *before = Some(previous.assume_init());
            }
        }
        Ok(Some(saved))
    }

    fn force(mut self, signal: libc::c_int) -> io::Result<()> {
        let i = ENDING
            .iter()
            .position(|&s| s == signal)
            .ok_or(io::ErrorKind::InvalidInput)?;
        let action = libc::sigaction {
            sa_sigaction: libc::SIG_DFL,
            sa_mask: 0,
            sa_flags: 0,
        };
        // SAFETY: this owner still holds all three dispositions. The default
        // action is valid for the selected signal and needs no callback.
        unsafe {
            if libc::sigaction(signal, &action, std::ptr::null_mut()) != 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::raise(signal) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        // Successful delivery can be deferred by a blocked signal. Preserve
        // its default action even when the other dispositions are restored.
        self.0[i] = None;
        Ok(())
    }
}

impl Drop for Signals {
    fn drop(&mut self) {
        let mut failed = false;
        for (signal, before) in ENDING.into_iter().zip(&self.0).rev() {
            let Some(before) = before else { continue };
            // SAFETY: sigaction returned this entire disposition for the same signal.
            if unsafe { libc::sigaction(signal, before, std::ptr::null_mut()) } != 0 {
                failed = true;
            }
        }
        if failed {
            // Leave TAKEN set. A next owner could otherwise capture a
            // temporary action as its baseline. A clean rollback is reusable.
            RESTORE_FAILED.store(true, Ordering::Release);
        } else {
            TAKEN.store(false, Ordering::Release);
        }
    }
}

fn checked(directory: &File, file: File) -> io::Result<File> {
    let metadata = file.metadata()?;
    if !metadata.file_type().is_fifo()
        || metadata.uid() != directory.metadata()?.uid()
        || metadata.mode() & 0o077 != 0
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(file)
}

impl SessionControl {
    /// The caller holds the exclusive lock of `directory`, so a FIFO found
    /// there belongs to a session that has ended.
    pub(crate) fn open(directory: &File) -> io::Result<Self> {
        Self::named(directory, NAME)
    }

    pub(crate) fn open_background(directory: &File) -> io::Result<Self> {
        Self::named(directory, BACKGROUND)
    }

    fn named(directory: &File, name: &'static CStr) -> io::Result<Self> {
        match private_files::remove(directory, name.to_bytes()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            other => other?,
        }
        // SAFETY: a live directory and a terminated single component.
        if unsafe { libc::mkfifoat(directory.as_raw_fd(), name.as_ptr(), 0o600) } < 0 {
            return Err(io::Error::last_os_error());
        }
        // Reading and writing: the last client leaving is not an end of file.
        let fifo = checked(
            directory,
            private_files::open(directory, name.to_bytes(), true, true, false)?,
        )?;
        let queue = fd_events::new_queue()?;
        let change = libc::kevent {
            ident: fifo.as_raw_fd() as _,
            filter: libc::EVFILT_READ,
            flags: libc::EV_ADD,
            fflags: 0,
            data: 0,
            udata: std::ptr::null_mut(),
        };
        // SAFETY: both descriptors are live and the change is initialized.
        if unsafe {
            libc::kevent(
                queue.as_raw_fd(),
                &change,
                1,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        let signals = Signals::take(&queue)?;
        Ok(Self {
            name,
            directory: directory.try_clone()?,
            fifo,
            queue,
            closing: false,
            signals,
        })
    }

    /// What was asked since the last call. Closing prevails over the rest.
    pub(crate) fn request(&mut self) -> io::Result<Option<Request>> {
        use std::io::Read;
        let mut asked = None;
        let mut signalled = None;
        loop {
            let mut event = std::mem::MaybeUninit::<libc::kevent>::uninit();
            let now = libc::timespec {
                tv_sec: 0,
                tv_nsec: 0,
            };
            // SAFETY: one output slot, initialized when the count is one.
            let count = unsafe {
                libc::kevent(
                    self.queue.as_raw_fd(),
                    std::ptr::null(),
                    0,
                    event.as_mut_ptr(),
                    1,
                    &now,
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
                break;
            }
            // SAFETY: kevent reported one event.
            let event = unsafe { event.assume_init() };
            if event.filter == libc::EVFILT_SIGNAL {
                signalled = Some(event.ident as libc::c_int);
                asked = Some(Request::Close);
                continue;
            }
            let mut bytes = [0; 64];
            let count = match self.fifo.read(&mut bytes) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                other => other?,
            };
            for byte in &bytes[..count] {
                match *byte {
                    b'c' => asked = Some(Request::Close),
                    b's' if asked.is_none() => asked = Some(Request::Show),
                    _ => (),
                }
            }
        }
        if self.closing
            && let Some(signal) = signalled
            && let Some(owner) = self.signals.take()
        {
            // The person insists. The next session collects what remains.
            owner.force(signal)?;
        }
        self.closing |= asked == Some(Request::Close);
        Ok(asked)
    }
}

impl AsFd for SessionControl {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.queue.as_fd()
    }
}

impl Drop for SessionControl {
    fn drop(&mut self) {
        let _ = private_files::remove(&self.directory, self.name.to_bytes());
    }
}

/// Whether a session has this directory open.
pub(crate) fn listening(directory: &File) -> io::Result<bool> {
    Ok(connect(directory, NAME)?.is_some())
}

/// Whether a session without a window has this directory open.
pub(crate) fn serving(directory: &File) -> io::Result<bool> {
    Ok(connect(directory, BACKGROUND)?.is_some())
}

fn connect(directory: &File, name: &CStr) -> io::Result<Option<File>> {
    match private_files::open(directory, name.to_bytes(), false, true, false) {
        Err(e) if e.kind() == io::ErrorKind::NotFound || e.raw_os_error() == Some(libc::ENXIO) => {
            Ok(None)
        }
        other => checked(directory, other?).map(Some),
    }
}

/// Close requires delivery. Show may coalesce with an already pending wake.
/// A false result means no live reader accepted the request.
pub(crate) fn ask(directory: &File, request: Request) -> io::Result<bool> {
    write(directory, NAME, request)
}

/// Whether a session without a window was there and was told to end.
pub(crate) fn end_background(directory: &File) -> io::Result<bool> {
    write(directory, BACKGROUND, Request::Close)
}

fn write(directory: &File, name: &CStr, request: Request) -> io::Result<bool> {
    let Some(fifo) = connect(directory, name)? else {
        return Ok(false);
    };
    match fd_events::write_pipe(fifo.as_fd(), &[request.byte()]) {
        Ok(1) => Ok(true),
        Ok(_) => Err(io::ErrorKind::WriteZero.into()),
        // A queue full of Show bytes wakes the reader but cannot end a session.
        // open_or_show treats WouldBlock as a competing launch and retries Show.
        // Keep a refused Close distinct so callers stop before waiting for exit.
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => match request {
            Request::Show => Ok(true),
            Request::Close => Err(io::Error::new(
                io::ErrorKind::ResourceBusy,
                "fila de controle cheia, pedido de encerramento não entregue",
            )),
        },
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(false),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn requests_reach_only_a_live_session_and_leave_nothing() -> io::Result<()> {
        let path = std::env::temp_dir().join(format!("aet-control-{}", std::process::id()));
        std::fs::create_dir(&path)?;
        let directory = File::open(&path)?;
        assert!(!ask(&directory, Request::Show)?);
        for _ in 0..2 {
            let mut session = SessionControl::open(&directory)?;
            assert_eq!(session.request()?, None);
            assert!(listening(&directory)?);
            assert_eq!(session.request()?, None);
            assert!(ask(&directory, Request::Show)? && ask(&directory, Request::Show)?);
            assert_eq!(session.request()?, Some(Request::Show));
            assert!(ask(&directory, Request::Close)? && ask(&directory, Request::Show)?);
            assert_eq!(session.request()?, Some(Request::Close));
            assert_eq!(session.request()?, None);
        }
        let ends = |mut heard: Box<dyn FnMut() -> io::Result<bool> + '_>| {
            crate::shared::testing::eventually(|| !heard().unwrap())
        };
        assert!(!path.join("control").exists());
        ends(Box::new(|| listening(&directory)));
        // A killed session leaves the FIFO, without a reader.
        let mut dead = std::mem::ManuallyDrop::new(SessionControl::open(&directory)?);
        dead.fifo = File::open("/dev/null")?;
        dead.signals = None;
        assert!(path.join("control").exists());
        ends(Box::new(|| ask(&directory, Request::Close)));
        drop(SessionControl::open(&directory)?);
        assert!(!path.join("control").exists());
        // Anything else under that name is not a session.
        std::fs::write(path.join("control"), b"")?;
        std::fs::set_permissions(path.join("control"), PermissionsExt::from_mode(0o600))?;
        assert!(ask(&directory, Request::Close).is_err());
        std::fs::remove_dir_all(path)
    }
}
