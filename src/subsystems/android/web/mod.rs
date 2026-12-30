//! The pages of an app (AET-226). The classes of the provider run in the app
//! and speak to a service of the session, which speaks to the window. This is
//! the way between them: it checks each message and reads none.

use crate::core::constants::units::KIB;
use crate::core::constants::units::MIB;

pub(crate) mod provider;

use std::{
    io::{self, Read, Write},
    os::{
        fd::{AsFd, BorrowedFd},
        unix::net::UnixStream,
    },
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Sender, channel},
    },
};

pub(crate) const DESCRIPTOR: &str = "dev.aether.webview.IPages";
/// The calls of the service, and the one that it makes.
/// Codes of `webviewupdate`, far from its own: the policy of Android lets no
/// service in with a name that it does not know.
pub(crate) const ATTACH: u32 = 0x57_5601;
pub(crate) const SEND: u32 = 0x57_5602;
pub(crate) const RECEIVE: u32 = 1;

/// Said by the session before anything of the app: what the app may do.
const HELLO: u32 = 0;
/// What an app says: OPEN, CLOSE, PLACE, LOAD, COMMAND, EVALUATE, SETTING,
/// OBJECTS, MOVE, GET_COOKIE, SET_COOKIE, CLEAR_COOKIES, ANSWER, POINTER and
/// SCROLL.
const FROM_APP: std::ops::RangeInclusive<u32> = 1..=16;
/// What a page says: STARTED, COMMITTED, FINISHED, STATE, FAILED, REPLY,
/// CALL, NAVIGATE, DIALOG, HTTP_ERROR, DOWNLOAD and, after GONE, SCROLLED and
/// FETCH.
const FROM_PAGE: std::ops::RangeInclusive<u32> = 64..=77;
/// Said by the session when no page is left to answer.
pub(crate) const GONE: u32 = 75;

const HEAD: usize = 20;
/// Bytes in a piece. The provider counts characters, of up to three bytes.
const PIECE: usize = 240_000;
/// Bytes on their way to a window that does not read them.

const BACKLOG: usize = 64 * MIB as usize;

/// One piece of a message. The text goes on in the next one while `more`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Piece {
    pub(crate) kind: u32,
    pub(crate) page: u32,
    pub(crate) request: u32,
    pub(crate) more: bool,
    pub(crate) text: String,
}

impl Piece {
    fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEAD + self.text.len());
        for number in [
            self.kind,
            self.page,
            self.request,
            self.more.into(),
            self.text.len() as u32,
        ] {
            bytes.extend_from_slice(&number.to_le_bytes());
        }
        bytes.extend_from_slice(self.text.as_bytes());
        bytes
    }

    /// The first piece of `bytes` and its size, or `None` until it is whole.
    fn decode(bytes: &[u8]) -> io::Result<Option<(Self, usize)>> {
        let Some(head) = bytes.first_chunk::<HEAD>() else {
            return Ok(None);
        };
        let word =
            |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
        let (kind, more, size) = (word(0), word(12), word(16) as usize);
        if !FROM_PAGE.contains(&kind) || kind == GONE || more > 1 || size > PIECE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let Some(text) = bytes.get(HEAD..HEAD + size) else {
            return Ok(None);
        };
        let text = std::str::from_utf8(text).map_err(|_| io::ErrorKind::InvalidData)?;
        let piece = Self {
            kind,
            page: word(4),
            request: word(8),
            more: more == 1,
            text: text.to_owned(),
        };
        Ok(Some((piece, HEAD + size)))
    }
}

/// The end of the channel that the session has. The window has the other.
pub(crate) struct Pages {
    stream: UnixStream,
    read: Vec<u8>,
    /// A thread writes, so the session never waits for the window.
    writer: Option<Sender<Pending>>,
    backlog: Arc<AtomicUsize>,
    /// The app that attached, by its Binder.
    app: Option<u32>,
}

// The channel owns one reservation per frame. Dropping a failed send or
// the receiver's remaining queue releases the same charge as a completed write.
struct Pending {
    bytes: Vec<u8>,
    backlog: Arc<AtomicUsize>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.backlog.fetch_sub(self.bytes.len(), Ordering::Relaxed);
    }
}

impl Pages {
    pub(crate) fn new(stream: UnixStream) -> Self {
        Self {
            stream,
            read: Vec::new(),
            writer: None,
            backlog: Arc::default(),
            app: None,
        }
    }

    pub(crate) fn signal(&self) -> Option<BorrowedFd<'_>> {
        self.app.map(|_| self.stream.as_fd())
    }

    pub(crate) fn app(&self) -> Option<u32> {
        self.app
    }

    /// The window learns what the app may do before it hears from it.
    pub(crate) fn attach(&mut self, app: u32, internet: bool) -> io::Result<()> {
        if self.app.is_some() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let mut stream = self.stream.try_clone()?;
        let (writer, pieces) = channel::<Pending>();
        std::thread::Builder::new()
            .name("web-writer".into())
            .stack_size(128 * KIB as usize)
            .spawn(move || {
                for piece in pieces {
                    if stream.write_all(&piece.bytes).is_err() {
                        break;
                    }
                }
            })?;
        self.writer = Some(writer);
        self.app = Some(app);
        self.write(&Piece {
            kind: HELLO,
            page: 0,
            request: 0,
            more: false,
            text: format!("{{\"internet\":{internet}}}"),
        })
    }

    /// Hand a piece of the app to the window.
    pub(crate) fn send(&self, piece: &Piece) -> io::Result<()> {
        if !FROM_APP.contains(&piece.kind) || piece.text.len() > PIECE {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.write(piece)
    }

    fn write(&self, piece: &Piece) -> io::Result<()> {
        let writer = self.writer.as_ref().ok_or(io::ErrorKind::NotConnected)?;
        let size = HEAD + piece.text.len();
        // The channel publishes the bytes. Only the capacity check and
        // charge must be atomic here, including concurrent senders.
        let mut queued = self.backlog.load(Ordering::Relaxed);
        loop {
            let total = queued
                .checked_add(size)
                .filter(|&total| total <= BACKLOG)
                .ok_or(io::ErrorKind::StorageFull)?;
            match self.backlog.compare_exchange_weak(
                queued,
                total,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(actual) => queued = actual,
            }
        }
        let pending = Pending {
            bytes: piece.encode(),
            backlog: Arc::clone(&self.backlog),
        };
        writer.send(pending).map_err(|_| io::ErrorKind::BrokenPipe.into())
    }

    /// What the window sent, without waiting. The end of the channel is an
    /// error.
    pub(crate) fn receive(&mut self) -> io::Result<Vec<Piece>> {
        use crate::platforms::fd_events::{Interest, poll_one};
        let mut pieces = Vec::new();
        let mut bytes = [0; 65536];
        loop {
            let ready = poll_one(
                Interest {
                    fd: self.stream.as_fd(),
                    read: true,
                    write: false,
                },
                Some(std::time::Duration::ZERO),
            )?;
            if !(ready.read || ready.hangup || ready.error) {
                return Ok(pieces);
            }
            let size = self.stream.read(&mut bytes)?;
            if size == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            self.read.extend_from_slice(&bytes[..size]);
            let mut at = 0;
            while let Some((piece, size)) = Piece::decode(&self.read[at..])? {
                pieces.push(piece);
                at += size;
            }
            self.read.drain(..at);
        }
    }

    /// Nothing more travels. The window closes its pages.
    pub(crate) fn end(&mut self) -> Option<u32> {
        // The writer has a duplicate and may be asleep in a full buffer. It
        // returns the backlog only once its own direction ends.
        crate::platforms::unix_stream::retire(&self.stream);
        self.writer = None;
        self.app.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(kind: u32, more: bool, text: &str) -> Piece {
        Piece {
            kind,
            page: 1,
            request: 7,
            more,
            text: text.into(),
        }
    }

    #[test]
    fn pieces_arrive_whole_and_in_order() {
        let (own, mut window) = UnixStream::pair().unwrap();
        let mut pages = Pages::new(own);
        assert!(pages.signal().is_none());
        assert!(pages.send(&piece(4, false, "{}")).is_err());
        pages.attach(9, false).unwrap();
        assert!(pages.attach(9, true).is_err());
        pages.send(&piece(4, true, "é")).unwrap();
        let mut bytes = [0; HEAD + 18 + HEAD + 2];
        window.read_exact(&mut bytes).unwrap();
        assert_eq!(&bytes[HEAD..HEAD + 18], b"{\"internet\":false}");
        assert_eq!(&bytes[HEAD + 18..], piece(4, true, "é").encode());

        assert!(pages.receive().unwrap().is_empty());
        let sent = piece(66, false, "{\"url\":\"about:blank\"}");
        let whole = sent.encode();
        window.write_all(&whole[..25]).unwrap();
        assert!(pages.receive().unwrap().is_empty());
        window.write_all(&whole[25..]).unwrap();
        assert_eq!(pages.receive().unwrap(), [sent]);
        drop(window);
        assert!(pages.receive().is_err());
        assert_eq!(pages.end(), Some(9));
        assert!(pages.signal().is_none());
    }

    #[test]
    fn each_side_says_only_its_own() {
        let (own, mut window) = UnixStream::pair().unwrap();
        let mut pages = Pages::new(own);
        pages.attach(9, true).unwrap();
        for kind in [HELLO, 17, 64, GONE] {
            assert!(pages.send(&piece(kind, false, "{}")).is_err());
        }
        assert!(
            pages
                .send(&piece(4, false, &"a".repeat(PIECE + 1)))
                .is_err()
        );
        window.write_all(&piece(4, false, "{}").encode()).unwrap();
        assert!(pages.receive().is_err());
        for broken in [&[0xff][..], &[b'a'; 3]] {
            let mut bytes = piece(66, false, "abc").encode();
            bytes[HEAD..HEAD + broken.len()].copy_from_slice(broken);
            assert_eq!(Piece::decode(&bytes).is_ok(), broken[0] == b'a');
        }
        assert!(Piece::decode(&piece(76, false, "{}").encode()).is_ok());
        assert!(Piece::decode(&piece(GONE, false, "{}").encode()).is_err());
        let mut long = piece(66, false, "").encode();
        long[16..20].copy_from_slice(&(PIECE as u32 + 1).to_le_bytes());
        assert!(Piece::decode(&long).is_err());
    }
}
