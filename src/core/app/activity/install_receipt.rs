//! One private installd witness per visual request. No adapter endpoint,
//! transcript or previous launch can supply an app-data receipt.
use super::*;
use crate::platforms::fd_events;
use std::os::fd::AsFd;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;

#[derive(Clone, Default)]
pub(super) struct Grant(Arc<OnceLock<Mutex<Option<UnixStream>>>>);

pub(super) struct Registered {
    reader: UnixStream,
    data: (u64, u64),
}

fn data_id(volume: &File) -> io::Result<(u64, u64)> {
    let m = private_files::open_directory(volume, b"data")?.metadata()?;
    Ok((m.dev(), m.ino()))
}

// A partial write never restarts the deadline. ICE1 can be followed by
// APP1 in the same buffer. Both final record types require EOF.
fn expect(
    reader: &mut UnixStream,
    expected: &[u8],
    eof: bool,
    timeout: Duration,
) -> io::Result<()> {
    // The writer closes after the final record. Drain queued bytes and EOF
    // without changing socket timeouts on an already disconnected peer.
    reader.set_nonblocking(true)?;
    let deadline = Instant::now() + timeout;
    let mut offset = 0;
    let mut bytes = [0; 128];
    while offset < expected.len() || eof {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let limit = (expected.len() - offset + usize::from(eof)).min(bytes.len());
        let n = match reader.read(&mut bytes[..limit]) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                let interest = fd_events::Interest {
                    fd: reader.as_fd(),
                    read: true,
                    write: false,
                };
                match fd_events::poll_one(interest, Some(remaining)) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e),
                    Ok(event) if event.invalid => return Err(DENIED.into()),
                    Ok(_) => continue,
                }
            }
            result => result?,
        };
        if n == 0 && offset == expected.len() {
            return Ok(());
        }
        if n == 0 || expected.get(offset..offset + n) != Some(&bytes[..n]) {
            return Err(DENIED.into());
        }
        offset += n;
    }
    Ok(())
}

impl Grant {
    pub(super) fn issue(&self) -> io::Result<UnixStream> {
        let (reader, writer) = UnixStream::pair()?;
        self.0.set(Mutex::new(Some(reader))).map_err(|_| DENIED)?;
        Ok(writer)
    }

    pub(super) fn register(&self, volume: &File) -> io::Result<Registered> {
        let mut reader = self
            .0
            .get()
            .ok_or(DENIED)?
            .lock()
            .map_err(|_| DENIED)?
            .take()
            .ok_or(DENIED)?;
        let data = data_id(volume)?;
        // installd sends ICE1, dev and ino. Never read into a queued APP1.
        let mut expected = [0; 20];
        expected[..4].copy_from_slice(b"ICE1");
        expected[4..12].copy_from_slice(&data.0.to_le_bytes());
        expected[12..].copy_from_slice(&data.1.to_le_bytes());
        expect(&mut reader, &expected, false, Duration::from_secs(12))?;
        if data_id(volume)? != data {
            return Err(DENIED.into());
        }
        Ok(Registered { reader, data })
    }
}

impl Registered {
    pub(super) fn open(
        mut self,
        volume: &File,
        app: AdmittedApp,
        ce: u64,
        de: u64,
    ) -> io::Result<()> {
        if data_id(volume)? != self.data {
            return Err(DENIED.into());
        }
        self.reader.write_all(b"O")?;
        self.verify(b"OPN1", volume, app, ce, de)
    }

    pub(super) fn consume(
        self,
        volume: &File,
        app: AdmittedApp,
        ce: u64,
        de: u64,
    ) -> io::Result<()> {
        self.verify(b"APP1", volume, app, ce, de)
    }

    fn verify(
        mut self,
        tag: &[u8; 4],
        volume: &File,
        app: AdmittedApp,
        ce: u64,
        de: u64,
    ) -> io::Result<()> {
        // Size the wire record from admission, never from the peer.
        // The fixed part is tag, uid, target SDK and two 64-bit inodes.
        const HEADER: usize = 4 + 4 + 4 + 8 + 8;
        let package = app.package().as_bytes();
        let mut expected = Vec::with_capacity(HEADER + package.len());
        expected.extend_from_slice(tag);
        let uid = crate::android::binder::FixturePrincipal::VisualProbe(app).uid();
        expected.extend(uid.to_le_bytes());
        // Both operations bind the manifest targetSdkVersion.
        expected.extend(i32::from(app.target_sdk()).to_le_bytes());
        expected.extend(ce.to_le_bytes());
        expected.extend(de.to_le_bytes());
        expected.extend_from_slice(package);
        expect(&mut self.reader, &expected, true, Duration::from_secs(1))?;
        if data_id(volume)? != self.data {
            return Err(DENIED.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragmented_input_requires_final_close_within_deadline() -> io::Result<()> {
        let (mut reader, mut writer) = UnixStream::pair()?;
        writer.write_all(b"IC")?;
        std::thread::scope(|scope| -> io::Result<()> {
            let sender = scope.spawn(move || {
                std::thread::sleep(Duration::from_millis(10));
                writer.write_all(b"E1APP1")
            });
            expect(&mut reader, b"ICE1", false, Duration::from_secs(1))?;
            expect(&mut reader, b"APP1", true, Duration::from_secs(1))?;
            sender.join().unwrap()
        })?;
        let (mut reader, mut writer) = UnixStream::pair()?;
        writer.write_all(b"APP1")?;
        let err = expect(&mut reader, b"APP1", true, Duration::from_millis(20)).unwrap_err();
        assert!(matches!(
            err.kind(),
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
        ));
        Ok(())
    }
}
