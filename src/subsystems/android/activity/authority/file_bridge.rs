//! `FileBridge` of r1: the app writes a staged file through a socket, so that
//! nothing it keeps can change the file after the session is sealed.
use crate::platforms::unix_stream;
use std::{
    fs::File,
    io::{self, Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

const WRITE: u32 = 1;
const FSYNC: u32 = 2;
const CLOSE: u32 = 3;

pub(super) struct FileBridge {
    server: UnixStream,
    closed: Arc<AtomicBool>,
}

impl FileBridge {
    /// Writes from where `target` is, up to `limit` bytes. The second value
    /// is the end of the app.
    pub(super) fn start(target: File, limit: u64) -> io::Result<(Self, File)> {
        let (server, client) = UnixStream::pair()?;
        let closed = Arc::new(AtomicBool::new(false));
        let (stream, done) = (server.try_clone()?, closed.clone());
        std::thread::Builder::new()
            .name("file-bridge".into())
            .spawn(move || {
                if let Err(error) = serve(&stream, target, limit, &done) {
                    eprintln!("file bridge: {error}");
                }
                done.store(true, Ordering::Release);
                // The session keeps the other descriptor of this end, so the
                // app learns of the end only from here.
                unix_stream::retire(&stream);
            })?;
        Ok((Self { server, closed }, File::from(OwnedFd::from(client))))
    }

    /// The app closed its stream, and everything it wrote is in the file.
    pub(super) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
}

impl Drop for FileBridge {
    fn drop(&mut self) {
        unix_stream::retire(&self.server);
    }
}

fn serve(
    mut stream: &UnixStream,
    mut target: File,
    limit: u64,
    closed: &AtomicBool,
) -> io::Result<()> {
    let mut left = limit;
    loop {
        let mut message = [0; 8];
        match stream.read_exact(&mut message) {
            // The app went away without a word, as when it dies.
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            other => other?,
        }
        let word = |at: usize| u32::from_be_bytes(message[at..at + 4].try_into().unwrap());
        match word(0) {
            WRITE => {
                let length = u64::from(word(4));
                left = left
                    .checked_sub(length)
                    .ok_or(io::ErrorKind::FileTooLarge)?;
                if io::copy(&mut stream.take(length), &mut target)? != length {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
            }
            FSYNC => {
                target.sync_data()?;
                stream.write_all(&message)?;
            }
            CLOSE => {
                target.sync_data()?;
                drop(target);
                closed.store(true, Ordering::Release);
                return stream.write_all(&message);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(command: u32, length: usize) -> Vec<u8> {
        [command.to_be_bytes(), (length as u32).to_be_bytes()].concat()
    }

    fn client(end: File) -> UnixStream {
        UnixStream::from(OwnedFd::from(end))
    }

    #[test]
    fn the_app_writes_until_it_closes_and_never_after() {
        let path = std::env::temp_dir().join(format!("file-bridge-{}", std::process::id()));
        let open = || File::create(&path).unwrap();
        let (bridge, end) = FileBridge::start(open(), 11).unwrap();
        let mut app = client(end);
        for part in ["hello ", "world"] {
            app.write_all(&message(WRITE, part.len())).unwrap();
            app.write_all(part.as_bytes()).unwrap();
        }
        let mut answer = [0; 8];
        for command in [FSYNC, CLOSE] {
            assert!(!bridge.is_closed());
            app.write_all(&message(command, 0)).unwrap();
            app.read_exact(&mut answer).unwrap();
            assert_eq!(answer[..], message(command, 0));
        }
        assert!(bridge.is_closed());
        let _ = app
            .write_all(&message(WRITE, 1))
            .and_then(|()| app.write_all(b"x"));
        assert_eq!(app.read(&mut answer).unwrap_or(0), 0);
        assert_eq!(std::fs::read(&path).unwrap(), b"hello world");
        // More than the limit is not written, and the session can cut it off.
        let (_bridge, end) = FileBridge::start(open(), 4).unwrap();
        let mut app = client(end);
        app.write_all(&message(WRITE, 5)).unwrap();
        assert_eq!(app.read(&mut answer).unwrap_or(0), 0);
        let (bridge, end) = FileBridge::start(open(), 4).unwrap();
        drop(bridge);
        assert_eq!(client(end).read(&mut answer).unwrap_or(0), 0);
        assert!(std::fs::read(&path).unwrap().is_empty());
        std::fs::remove_file(path).unwrap();
    }
}
