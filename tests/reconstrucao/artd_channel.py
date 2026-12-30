"""Local sockets only. Stand in for marked transfer, never launch artd."""
import unittest

from .selecao import function, pilot
from .unix_retire import ANDROID, host


SOURCE = ANDROID / "binder/context_transport/mod.rs"


def exercise(body):
    text = SOURCE.read_text()
    source = function(text, "request_artd")
    if "fn activate_artd(" in text:
        source += "\n" + function(text, "activate_artd")
    # The initial single-borrow API permits reuse of the same socket.
    argument = ("slot.as_ref().unwrap()" if "mut control: &UnixStream" in source else "slot")
    pilot(host() + r"""
use std::{fs::File, io::{self, Read, Write, ErrorKind}, net::Shutdown,
    os::{fd::{OwnedFd, AsFd, BorrowedFd}, unix::net::UnixStream}, time::Duration};
mod unix_rights {
    use super::*;
    use std::sync::Mutex;
    pub static PEERS: Mutex<Vec<UnixStream>> = Mutex::new(Vec::new());
    pub static CALLS: Mutex<usize> = Mutex::new(0);
    pub static LOCAL_FAILURE: Mutex<bool> = Mutex::new(false);
    pub fn send_marked_file(fd: BorrowedFd<'_>, file: &File) -> io::Result<()> {
        *CALLS.lock().unwrap() += 1;
        if std::mem::take(&mut *LOCAL_FAILURE.lock().unwrap()) {
            return Err(ErrorKind::OutOfMemory.into());
        }
        let mut writer = UnixStream::from(fd.try_clone_to_owned()?);
        writer.write_all(&[1])?;
        let peer = UnixStream::from(OwnedFd::from(file.try_clone()?));
        peer.set_read_timeout(Some(Duration::from_secs(1)))?;
        PEERS.lock().unwrap().push(peer);
        Ok(())
    }
}
use unix_rights::{CALLS, PEERS, LOCAL_FAILURE};
fn setup() -> (Option<UnixStream>,UnixStream,UnixStream) {
    *CALLS.lock().unwrap()=0;
    PEERS.lock().unwrap().clear();
    let (client,peer)=UnixStream::pair().unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
    let duplicate=client.try_clone().unwrap();
    (Some(client),peer,duplicate)
}
fn attempt(slot:&mut Option<UnixStream>) -> io::Result<Option<UnixStream>> {
    request_artd(ARG)
}
fn ended(slot: &mut Option<UnixStream>, mut peer: UnixStream, mut duplicate: UnixStream) {
    let before=*CALLS.lock().unwrap();
    assert!(attempt(slot).is_err());
    assert_eq!(*CALLS.lock().unwrap(),before,"another descriptor was offered");
    assert!(slot.is_none());
    assert!(duplicate.write_all(b"late").is_err());
    let mut seen=Vec::new();
    peer.read_to_end(&mut seen).unwrap();
    assert_eq!(seen,vec![1;before]);
    assert_eq!(PEERS.lock().unwrap().last_mut().unwrap().read(&mut [0]).unwrap(),0);
}
""".replace("ARG", argument) + source + "\nfn main() {\n" + body + "\n}")


class ArtdChannel(unittest.TestCase):
    def test_listener_refusal_is_terminal(self):
        exercise(r"""
let (mut slot,mut peer,duplicate)=setup();
peer.write_all(&[2,1]).unwrap();
activate_artd(&mut slot, |_| panic!("busy generation needs no listener")).unwrap();
let err=activate_artd(&mut slot, |_endpoint|Err(ErrorKind::WouldBlock.into())).unwrap_err();
assert_eq!(err.kind(), ErrorKind::WouldBlock);
assert_eq!(*CALLS.lock().unwrap(),2);
ended(&mut slot,peer,duplicate);

let (mut slot,mut peer,_duplicate)=setup();
peer.write_all(&[1,2]).unwrap();
let mut active=None;
activate_artd(&mut slot, |endpoint|{active=Some(endpoint);Ok(())}).unwrap();
activate_artd(&mut slot, |_| panic!("second listener")).unwrap();
active.unwrap().write_all(b"A").unwrap();
let mut reply=[0];PEERS.lock().unwrap()[0].read_exact(&mut reply).unwrap();
assert_eq!(&reply,b"A");
""")

    def test_terminal_read(self):
        exercise(r"""
for eof in [true,false] {
    let (mut slot, peer, duplicate)=setup();
    if eof {peer.shutdown(Shutdown::Write).unwrap();}
    else {duplicate.set_nonblocking(true).unwrap();}
    let error=attempt(&mut slot).unwrap_err();
    assert_eq!(error.kind(),if eof {ErrorKind::UnexpectedEof} else {ErrorKind::WouldBlock});
    ended(&mut slot,peer,duplicate);
}
""")

    def test_refusal(self):
        exercise(r"""
for status in [0,255] {
    let (mut slot, mut peer, duplicate)=setup();
    peer.write_all(&[status,1]).unwrap();
    let error=attempt(&mut slot).unwrap_err();
    assert_eq!(error.kind(),ErrorKind::Other);
    assert_eq!(error.to_string(),"artd launch refused");
    ended(&mut slot,peer,duplicate);
}
""")

    def test_reuse(self):
        exercise(r"""
let (mut slot,mut peer,duplicate)=setup();
*LOCAL_FAILURE.lock().unwrap()=true;
assert_eq!(attempt(&mut slot).unwrap_err().kind(), ErrorKind::OutOfMemory);
assert!(PEERS.lock().unwrap().is_empty());
*CALLS.lock().unwrap()=0;
peer.write_all(&[1,2,1,0,1]).unwrap();
let mut first=attempt(&mut slot).unwrap().unwrap();
assert!(attempt(&mut slot).unwrap().is_none());
let mut next=attempt(&mut slot).unwrap().unwrap();
assert_eq!(*CALLS.lock().unwrap(),3);
assert_eq!(PEERS.lock().unwrap()[1].read(&mut [0]).unwrap(),0);
assert!(attempt(&mut slot).is_err());
first.write_all(b"A").unwrap();
next.write_all(b"B").unwrap();
for (index,expected) in [(0,b'A'),(2,b'B')]{
    let mut byte=[0]; PEERS.lock().unwrap()[index].read_exact(&mut byte).unwrap();
    assert_eq!(byte,[expected]);
}
ended(&mut slot,peer,duplicate);
""")
