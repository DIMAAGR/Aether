//! Private datagrams between the foreground authority and its AppKit window.
//! Neither endpoint enters the Android process. One request is outstanding.
#[cfg(feature = "keystore")]
use std::time::Duration;
use std::{
    io,
    os::{
        fd::{AsFd, BorrowedFd},
        unix::net::UnixDatagram,
    },
};

pub(crate) struct WindowActions {
    socket: Option<UnixDatagram>,
    choosing: bool,
}

impl WindowActions {
    #[cfg(feature = "keystore")]
    pub(crate) fn pair() -> io::Result<(Self, UnixDatagram)> {
        let (owner, window) = UnixDatagram::pair()?;
        owner.set_write_timeout(Some(Duration::from_secs(1)))?;
        owner.set_read_timeout(Some(Duration::from_secs(3)))?;
        Ok((
            Self {
                socket: Some(owner),
                choosing: false,
            },
            window,
        ))
    }

    pub(crate) fn open_web(&mut self, url: &str) -> io::Result<bool> {
        self.request(1, url)
    }

    pub(crate) fn toast(&mut self, text: &str, long: bool) -> io::Result<bool> {
        self.request(if long { 3 } else { 2 }, text)
    }

    pub(crate) fn hide_toast(&mut self) -> io::Result<bool> {
        self.request(4, "")
    }

    pub(crate) fn choose_language(
        &mut self,
        selected: usize,
        languages: &[String],
    ) -> io::Result<bool> {
        if languages.is_empty()
            || selected > languages.len()
            || languages
                .iter()
                .any(|tag| tag.is_empty() || tag.contains('\n'))
        {
            return Ok(false);
        }
        self.choosing = self.request(5, &format!("{selected}\n{}", languages.join("\n")))?;
        Ok(self.choosing)
    }

    pub(crate) fn pending(&self) -> Option<BorrowedFd<'_>> {
        self.socket
            .as_ref()
            .filter(|_| self.choosing)
            .map(AsFd::as_fd)
    }

    // Only the sheet completion writes a two-byte index. No second
    // synchronous action can consume this reply while the sheet is up.
    pub(crate) fn selection(&mut self) -> io::Result<Option<u16>> {
        if !self.choosing {
            return Ok(None);
        }
        let socket = self.socket.take().ok_or(io::ErrorKind::BrokenPipe)?;
        self.choosing = false;
        socket.set_nonblocking(true)?;
        let mut bytes = [0; 3];
        let choice = match socket.recv(&mut bytes) {
            Ok(2) => Some(u16::from_be_bytes([bytes[0], bytes[1]])),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => None,
            Err(e) => return Err(e),
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        socket.set_nonblocking(false)?;
        self.choosing = choice.is_none();
        self.socket = Some(socket);
        Ok(choice)
    }

    fn request(&mut self, kind: u8, text: &str) -> io::Result<bool> {
        if (kind != 4 && text.is_empty()) || text.len() > 4095 || text.contains('\0') {
            return Ok(false);
        }
        if self.choosing {
            return Ok(false);
        }
        // Revoke on timeout or malformed reply. Never reuse a late receipt.
        let Some(socket) = self.socket.take() else {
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
        self.socket = Some(socket);
        Ok(receipt[0] == 1)
    }
}

#[cfg(all(test, feature = "keystore"))]
mod tests {
    use super::*;

    #[test]
    fn sheet_receipts_are_exclusive_and_cancellation_releases_the_channel() -> io::Result<()> {
        let (mut actions, window) = WindowActions::pair()?;
        let tags = ["pt-BR".into(), "en".into()];
        for choice in [u16::MAX, 0, 2] {
            window.send(&[1])?;
            assert!(actions.choose_language(1, &tags)?);
            let mut buf = [0; 32];
            let size = window.recv(&mut buf)?;
            assert_eq!(&buf[..size], b"\x051\npt-BR\nen");
            assert!(actions.pending().is_some());
            assert!(!actions.open_web("test")?);
            assert_eq!(actions.selection()?, None);
            window.send(&choice.to_be_bytes())?;
            assert_eq!(actions.selection()?, Some(choice));
            assert!(actions.pending().is_none());
        }
        Ok(())
    }

    #[test]
    fn one_receipt_per_action_and_bad_reply_revokes_the_channel() -> io::Result<()> {
        let (mut actions, window) = WindowActions::pair()?;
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
