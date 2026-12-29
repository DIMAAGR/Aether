"""Exercise the shutdown contract with a live duplicate. The caller still owns its FD."""
import unittest

from .selecao import ROOT, function, pilot


PLATFORM = ROOT / "src/platforms/macos/unix_stream.rs"
ANDROID = ROOT / "src/subsystems/android"
ZYGOTE = ANDROID / "zygote/channel.rs"


def implementation():
    source = PLATFORM.read_text()
    if "fn retire(" in source:
        return function(source, "retire")
    # Before extraction, the cancellation side of the Zygote slot used Both.
    before = ZYGOTE.read_text()
    line = next(x for x in before.splitlines() if "self.cancel.shutdown(" in x)
    return "fn retire(socket:&UnixStream) {\n" + line.replace("self.cancel", "socket") + "\n}"


def module():
    return ("pub mod unix_stream {\nuse std::os::unix::net::UnixStream;\n"
            + implementation() + "\n}\n")


def host():
    return "mod platforms { " + module() + "}\n"


def zygote_host():
    # Poll wakeup is a separate platform proof. Keep the blocking reader used
    # by both isolated Zygote fixtures, and link the real shutdown primitive.
    return r"""
mod platforms { pub mod unix_stream {
    use std::os::unix::net::UnixStream;
    pub struct Interruptible<'a>(pub &'a UnixStream);
    impl std::io::Read for Interruptible<'_> {
        fn read(&mut self, bytes:&mut [u8])->std::io::Result<usize>{
            std::io::Read::read(&mut self.0,bytes)
        }
    }
""" + implementation() + "\n}}\n"


def exercise(case):
    pilot(r"""
use std::{io::{Read,Write},net::Shutdown,os::unix::net::UnixStream,time::Duration};
""" + implementation() + r"""
fn main(){
    let (mut local,mut peer)=UnixStream::pair().unwrap();
    let mut duplicate=local.try_clone().unwrap();
    let deadline=Some(Duration::from_secs(2));
    peer.set_read_timeout(deadline).unwrap();
    local.set_read_timeout(deadline).unwrap();
""" + case + "\n}")


class UnixRetire(unittest.TestCase):
    def test_eof(self):
        exercise(r'''
    local.write_all(b"accepted").unwrap();
    peer.shutdown(Shutdown::Write).unwrap();
    assert_eq!(local.read(&mut [0]).unwrap(),0);
    retire(&local);
    assert!(duplicate.write_all(b"late").is_err());
    let mut bytes=Vec::new();
    peer.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes,b"accepted");
    assert!(duplicate.peer_addr().is_ok() || duplicate.local_addr().is_ok());
''')

    def test_write_closed(self):
        exercise(r'''
    local.shutdown(Shutdown::Write).unwrap();
    retire(&local);
    retire(&duplicate);
    assert_eq!(duplicate.read(&mut [0]).unwrap(),0);
    assert_eq!(peer.read(&mut [0]).unwrap(),0);
    assert!(duplicate.write_all(b"late").is_err());
''')

    def test_owners(self):
        self.assertIn("pub(crate) fn retire(", PLATFORM.read_text())
        for path in [ZYGOTE, ANDROID / "binder/context_transport/client.rs"]:
            code = path.read_text()
            self.assertIn("crate::platforms::unix_stream::retire", code)
            self.assertNotIn(".shutdown(Shutdown::", code)
            self.assertNotIn("fn retire_channel(", code)
