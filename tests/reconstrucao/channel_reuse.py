"""O16. Actual client handshake, frames and shutdown against a private Unix peer."""
import unittest

from .common_adapters import item
from .unix_retire import host
from .selecao import ROOT, pilot


def exchange(case):
    folder = ROOT / "src/subsystems/android/binder/context_transport"
    module = (folder / "mod.rs").read_text()
    client = (folder / "client.rs").read_text()
    definitions = module[module.index("const INSTALL:"):module.index("fn slot_frame(")]
    methods = "\n".join(item(client, name) for name in (
        "new", "disconnect", "compute_access", "display_descriptor", "display_refresh_hz",
        "require_manager_policy",
    ))
    methods += client[client.index("    pub(super) fn exchange<T>"):client.rindex("\n}")]
    fixed = ""
    if "fn display_value<" in client:
        start = client.index("fn display_value<")
        fixed = client[start:client.index("\n}",start)+2]
    pilot(host() + r"""
use std::{io::{self,ErrorKind::*,Read,Write},net::Shutdown,
    os::{fd::{AsFd,BorrowedFd},unix::net::UnixStream},sync::Mutex,time::Duration};
struct Parcel;
fn send_parcel_files(_:BorrowedFd<'_>,_:&Parcel)->io::Result<()> {unreachable!()}
mod process {
    pub fn supervisor_gone()->bool {false}
    pub fn exit_worker(_:i32)->! {unreachable!()}
}
mod transport {
use super::*;
""" + definitions + "\nmod client {\nuse super::*;\n" + item(client, "policy_status") + fixed
          + "\nimpl RemoteContext {\n" + methods + "\n}\n}\n}\n" + PEER + "\nfn main(){\n" + case + "\n}")


PEER = r"""
use transport::RemoteContext;

fn expect(peer:&mut UnixStream,bytes:&[u8]){
    let mut received=vec![0;bytes.len()];
    peer.read_exact(&mut received).unwrap();
    assert_eq!(received,bytes);
}

fn pair()->(RemoteContext,UnixStream){
    let (socket,mut peer)=UnixStream::pair().unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let client=RemoteContext::new(socket).unwrap();
    expect(&mut peer,&std::process::id().to_le_bytes());
    (client,peer)
}

fn send(client:&RemoteContext,peer:&mut UnixStream,opcode:u8)->io::Result<Vec<u8>>{
    let result=match opcode {
        4=>client.compute_access(7,b"x"),
        19=>client.display_descriptor().map(Vec::from),
        28=>client.display_refresh_hz().map(|hz|hz.to_le_bytes().to_vec()),
        _=>unreachable!(),
    };
    if opcode==4 {expect(peer,&[4,7,0,0,0,0,0,0,0,1,0,b'x'])}
    else {expect(peer,&[opcode])}
    result
}

fn revoked(opcode:u8,frame:&[u8],eof:bool,expected:io::ErrorKind){
    let (client,mut peer)=pair();
    peer.write_all(frame).unwrap();
    if eof {peer.shutdown(Shutdown::Write).unwrap()}
    let first=send(&client,&mut peer,opcode);
    // With a stale zero byte, a still-open channel could report permission.
    let second=client.require_manager_policy();
    assert!(second.is_err(),"opcode {opcode}, first {first:?}: stale byte accepted");
    let mut extra=[0];
    assert_eq!(peer.read(&mut extra).unwrap(),0,
        "second request reached peer: frame={frame:?}, opcode={opcode} first={first:?} second={second:?} extra={extra:?}");
    assert_eq!(first.unwrap_err().kind(),expected);
}
"""


class ChannelReuse(unittest.TestCase):
    def test_refusal(self):
        exchange(r"""
let (client,mut peer)=pair();
for opcode in [4,19,28] {
    peer.write_all(&[2,0]).unwrap();
    assert_eq!(send(&client,&mut peer,opcode).unwrap_err().kind(),PermissionDenied);
    client.require_manager_policy().unwrap();
    expect(&mut peer,&[3]);
}
for (code,kind) in [(4,Other),(5,InvalidInput),(6,Other),(7,Other)] {
    peer.write_all(&[code]).unwrap();
    assert_eq!(send(&client,&mut peer,4).unwrap_err().kind(),kind);
}
peer.write_all(&[0,2,0,32,44]).unwrap();
assert_eq!(send(&client,&mut peer,4).unwrap(),[32,44]);
peer.write_all(&[0]).unwrap();
peer.write_all(&[31;32]).unwrap();
assert_eq!(send(&client,&mut peer,19).unwrap(),[31;32]);
peer.write_all(&[0,60,0,0,0]).unwrap();
assert_eq!(send(&client,&mut peer,28).unwrap(),[60,0,0,0]);
""")

    def test_short(self):
        exchange(r"""
for (opcode,frame) in [(4,&[0,1][..]),(4,&[0,2,0,7]),(19,&[0;32]),(28,&[0;4])] {
    revoked(opcode,frame,true,UnexpectedEof);
}
revoked(4,&[0,1,3,0],false,InvalidData);
""")

    def test_display(self):
        exchange(r"""
for opcode in [19,28] {
    for code in 1..=255 {
        if code!=2 {revoked(opcode,&[code,0],false,InvalidData)}
    }
}
""")

    def test_access(self):
        exchange(r"""
let (client,mut peer)=pair();
assert_eq!(client.compute_access(7,&[0;769]).unwrap_err().kind(),InvalidInput);
peer.write_all(&[0]).unwrap();
client.require_manager_policy().unwrap();
expect(&mut peer,&[3]);
for code in 1..=255 {
    if !matches!(code,2|4..=7) {revoked(4,&[code,0],false,InvalidData)}
}
""")

    def test_disconnect(self):
        exchange(r"""
let (socket,mut peer)=UnixStream::pair().unwrap();
let mut witness=socket.try_clone().unwrap();
let client=RemoteContext::new(socket).unwrap();
peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
expect(&mut peer,&std::process::id().to_le_bytes());
peer.shutdown(Shutdown::Write).unwrap();
let mut byte=[0];
assert_eq!(witness.read(&mut byte).unwrap(),0);
client.disconnect();
client.disconnect();
assert!(client.require_manager_policy().is_err());
assert_eq!(peer.read(&mut byte).unwrap(),0);
revoked(4,&[],true,UnexpectedEof);
""")
