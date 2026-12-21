//! Private datagrams between the foreground authority and its AppKit window.
//! Neither endpoint enters the Android process. One request is outstanding.
#[cfg(feature = "keystore")]
use std::time::Duration;
use std::{io, os::unix::net::UnixDatagram, sync::Mutex};

pub(crate) struct WindowActions(Mutex<Option<UnixDatagram>>);

impl WindowActions {
    #[cfg(feature = "keystore")]
    pub(crate) fn pair() -> io::Result<(Self, UnixDatagram)> {
        let (owner, window) = UnixDatagram::pair()?;
        owner.set_write_timeout(Some(Duration::from_secs(1)))?;
        owner.set_read_timeout(Some(Duration::from_secs(3)))?;
        Ok((Self(Mutex::new(Some(owner))), window))
    }

    pub(crate) fn open_web(&self, url: &str) -> io::Result<bool> {
        self.request(1, url)
    }

    pub(crate) fn toast(&self, text: &str, long: bool) -> io::Result<bool> {
        self.request(if long { 3 } else { 2 }, text)
    }

    pub(crate) fn hide_toast(&self) -> io::Result<bool> {
        self.request(4, "")
    }

    fn request(&self, kind: u8, text: &str) -> io::Result<bool> {
        if (kind != 4 && text.is_empty()) || text.len() > 4095 || text.contains('\0') {
            return Ok(false);
        }
        let mut guard = self.0.lock().map_err(|_| io::ErrorKind::BrokenPipe)?;
        // Revoke on timeout or malformed reply. Never reuse a late receipt.
        let Some(socket) = guard.take() else {
            return Ok(false);
        };
        let mut message = Vec::with_capacity(text.len() + 1);
        message.push(kind);
        message.extend_from_slice(text.as_bytes());
        if socket.send(&message)? != message.len() {
            return Err(io::ErrorKind::WriteZero.into());
        }
        let mut receipt = [0; 2];
        if socket.recv(&mut receipt)? != 1 || receipt[0] > 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        *guard = Some(socket);
        Ok(receipt[0] == 1)
    }
}

#[cfg(all(test, feature = "keystore"))]
mod tests {
    use super::*;

    #[test]
    fn one_receipt_per_action_and_bad_reply_revokes_the_channel() -> io::Result<()> {
        let (actions, window) = WindowActions::pair()?;
        window.set_read_timeout(Some(Duration::from_secs(2)))?;
        std::thread::scope(|scope| -> io::Result<()> {
            let peer = scope.spawn(|| -> io::Result<()> {
                let mut bytes = [0; 32];
                for (expected, reply) in [
                    (&b"\x01web"[..], &b"\x00"[..]),
                    (b"\x02short", b"\x01"),
                    (b"\x04", b"\x01"),
                    (b"\x03long", b"\x01\x01"),
                ] {
                    let n = window.recv(&mut bytes)?;
                    assert_eq!(&bytes[..n], expected);
                    window.send(reply)?;
                }
                Ok(())
            });
            assert!(!actions.open_web(&"x".repeat(4096))?);
            assert!(!actions.toast("embedded\0null", true)?);
            assert!(!actions.open_web("web")?);
            assert!(actions.toast("short", false)?);
            assert!(actions.hide_toast()?);
            assert!(actions.toast("long", true).is_err());
            assert!(!actions.open_web("revoked")?);
            peer.join().unwrap()
        })
    }
}
