//! Where the session of one app finds the session of another.
//!
//! The socket is in the private temporary directory of the user, because the
//! path of an app data directory can be longer than a socket address holds.
//! Its name comes from the identity of the directory that the session has
//! locked. Guest processes have no network, and a connection to a socket with
//! a name is network for macOS, so only the supervisors reach it.
use super::{fd_events, memory::file::temporary_directory};
use std::{
    fs::{self, File},
    io,
    os::{
        fd::{AsFd, AsRawFd},
        unix::{
            fs::{MetadataExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::PathBuf,
    time::Duration,
};

/// A client that stops halfway does not hold the others.
const PATIENCE: Duration = Duration::from_secs(5);

fn place(directory: &File) -> io::Result<PathBuf> {
    let identity = directory.metadata()?;
    let name = format!("aether-{:x}-{:x}.session", identity.dev(), identity.ino());
    Ok(temporary_directory()?.join(name))
}

pub(crate) struct Meeting {
    listener: UnixListener,
    path: PathBuf,
}

/// Same user on the other side, which no other user can reach anyway.
fn checked(stream: UnixStream) -> io::Result<UnixStream> {
    let (mut uid, mut gid) = (0, 0);
    // SAFETY: a live socket and two initialized outputs.
    if unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: geteuid only reads the identity of this process.
    if uid != unsafe { libc::geteuid() } {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    Ok(stream)
}

impl Meeting {
    /// The caller holds the exclusive lock of `directory`, so a socket found
    /// there belongs to a session that has ended.
    pub(crate) fn open(directory: &File) -> io::Result<Self> {
        let path = place(directory)?;
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let listener = UnixListener::bind(&path)?;
        let meeting = Self { listener, path };
        fs::set_permissions(&meeting.path, fs::Permissions::from_mode(0o600))?;
        meeting.listener.set_nonblocking(true)?;
        Ok(meeting)
    }

    /// The next session that comes, or `None` once `stop` closes.
    pub(crate) fn next(&self, stop: &UnixStream) -> io::Result<Option<UnixStream>> {
        let watched = [self.listener.as_fd(), stop.as_fd()].map(|fd| fd_events::Interest {
            fd,
            read: true,
            write: false,
        });
        loop {
            let ready = match fd_events::poll(&watched, None) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                other => other?,
            };
            let end = &ready[1];
            if end.read || end.hangup || end.error || end.invalid {
                return Ok(None);
            }
            match self.listener.accept() {
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::Interrupted
                            | io::ErrorKind::ConnectionAborted
                    ) => {}
                Err(error) => return Err(error),
                Ok((stream, _)) => return checked(stream).map(Some),
            }
        }
    }
}

impl Drop for Meeting {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// The session that has this directory open, if there is one.
pub(crate) fn connect(directory: &File) -> io::Result<Option<UnixStream>> {
    match UnixStream::connect(place(directory)?) {
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(None)
        }
        other => checked(other?).map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn only_a_live_session_is_found_and_it_leaves_nothing() -> io::Result<()> {
        let path = std::env::temp_dir().join(format!("aet-meeting-{}", std::process::id()));
        fs::create_dir(&path)?;
        let directory = File::open(&path)?;
        assert!(connect(&directory)?.is_none());
        let (stop, stopped) = UnixStream::pair()?;
        for _ in 0..2 {
            let meeting = Meeting::open(&directory)?;
            let mut client = connect(&directory)?.unwrap();
            let mut server = meeting.next(&stopped)?.unwrap();
            client.write_all(b"x")?;
            server.read_exact(&mut [0])?;
        }
        assert!(connect(&directory)?.is_none() && !place(&directory)?.exists());
        // A session that was killed leaves the socket, and nobody answers.
        let meeting = Meeting::open(&directory)?;
        let left = place(&directory)?;
        let dead = std::mem::ManuallyDrop::new(meeting);
        // SAFETY: shuts down and closes the only descriptor of a listener that
        // is not used or dropped again. Shutdown prevents a sibling thread's
        // transient fork() from keeping the listening socket accepting.
        unsafe {
            libc::shutdown(dead.listener.as_raw_fd(), libc::SHUT_RDWR);
            libc::close(dead.listener.as_raw_fd());
        }
        // The shutdown is not enough: a child of another test has a copy of
        // the listener from its fork until it runs its program.
        let limit = std::time::Instant::now() + PATIENCE;
        while connect(&directory)?.is_some() {
            assert!(std::time::Instant::now() < limit, "somebody still answers");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(left.exists());
        let meeting = Meeting::open(&directory)?;
        drop(stop);
        assert!(meeting.next(&stopped)?.is_none());
        drop(meeting);
        fs::remove_dir(path)
    }
}
