"""Exercise the production Binder inbox with inert descriptors and object bodies."""
import unittest

from .selecao import ROOT, pilot


class Inbox(unittest.TestCase):
    def test_routes_and_control(self):
        path = ROOT / "src/subsystems/android/binder/parcel/inbox.rs"
        pilot(r"""
mod platforms {
    pub mod fd_events {
        pub fn pipe(_: bool) -> std::io::Result<[std::os::fd::OwnedFd; 2]> { unreachable!() }
    }
}
mod parcel {
    use std::{collections::VecDeque, fs::File, io, os::fd::{AsFd, BorrowedFd, OwnedFd},
              sync::{Arc, Condvar, Mutex, Weak}, time::Duration};
    fn read_marker(_: BorrowedFd<'_>) -> io::Result<()> { unreachable!() }
    fn write_marker(_: BorrowedFd<'_>) -> io::Result<()> { unreachable!() }
    const ONE_WAY: u32 = 1;
    const MAX_ASYNC: usize = 256;
    const MAX_ASYNC_FILES: usize = 8;
    const ASYNC_SPACE: usize = 4096;
    struct Parcel { bytes: Vec<u8>, offsets: Vec<u64>, file: Option<File> }
    struct Incoming { flags: u32, parcel: Parcel, return_to: Option<Weak<()>> }
    enum Message {
        Call(Incoming), Reply { destination: Weak<()> }, Dead((), Weak<()>),
        Death(u64), DeathCleared(u64), NodeWork((), Option<i64>),
    }
    struct Inbox {
        wake: Option<(Arc<File>, OwnedFd)>, alive: bool, messages: VecDeque<Message>,
    }
    struct Endpoint {
        inbox: Mutex<Inbox>, changed: Condvar, notification: Option<[OwnedFd; 2]>,
    }
    #[path="INBOX_PATH"] mod inbox;

    pub fn check() {
        use Message::*;
        let endpoint = Endpoint {
            inbox: Mutex::new(Inbox { wake: None, alive: true, messages: VecDeque::new() }),
            changed: Condvar::new(), notification: None,
        };
        let call = |return_to| Call(Incoming {
            flags: 0, return_to, parcel: Parcel { bytes: vec![], offsets: vec![], file: None },
        });
        let owner = Arc::new(());
        let route = Arc::downgrade(&owner);
        for _ in 0..8 { endpoint.post(call(None)).unwrap(); }
        assert_eq!(endpoint.post(call(None)).unwrap_err().kind(), io::ErrorKind::WouldBlock);
        for _ in 8..24 { endpoint.post(call(Some(route.clone()))).unwrap(); }
        endpoint.post(Death(1)).unwrap();
        endpoint.post(NodeWork((), Some(11))).unwrap();
        endpoint.post(DeathCleared(3)).unwrap();
        assert_eq!(endpoint.drain(false).len(), 24);
        endpoint.post(Reply { destination: route.clone() }).unwrap();
        endpoint.post(Dead((), route.clone())).unwrap();
        endpoint.post(call(Some(route.clone()))).unwrap();
        endpoint.post(call(None)).unwrap();
        assert!(endpoint.cancel_thread(7).unwrap().is_empty());
        drop(owner);
        assert_eq!(endpoint.cancel_thread(7).unwrap().len(), 3);
        endpoint.post(Reply { destination: route.clone() }).unwrap();
        endpoint.post(Dead((), route.clone())).unwrap();
        assert_eq!(endpoint.post(call(Some(route))).unwrap_err().kind(), io::ErrorKind::NotConnected);
        let rest = endpoint.drain(true);
        assert!(matches!(rest.into_iter().collect::<Vec<_>>().as_slice(), [Death(1), NodeWork((), Some(11)), DeathCleared(3), Call(_)]));
        assert_eq!(endpoint.post(Death(2)).unwrap_err().kind(), io::ErrorKind::BrokenPipe);
    }
}
fn main() { parcel::check() }
""".replace("INBOX_PATH", str(path)))
        source = path.read_text()
        self.assertEqual(source.count(".destination_expired()"), 2)
        self.assertIn("partition(Message::is_control)", source)
        self.assertEqual(source.count(".is_control()"), 2)
