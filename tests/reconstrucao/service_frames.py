"""AET-249. Shared parcel framing and refusal frame of the native services."""
import re
import unittest

from .common_adapters import ANDROID, item
from .selecao import function
from .constant_modules import pilot

BINDER = ANDROID / "binder"
WIRE = (BINDER / "wire.rs").read_text().split("#[cfg(test)]")[0]
BACKFILL = re.compile(r"\.bytes\[\w+\.\.\w+ \+ 4\]\s*\.copy_from_slice")

MODULES = ("use crate::core::constants::android::binder::{PING, INTERFACE};\n"
           + "mod binder {\npub const TYPE_FD:u32=0x6664_2a85;\npub mod wire {\n" + WIRE
           + "}\npub mod refusal {\n" + (BINDER / "refusal.rs").read_text() + "}\n}\n"
           + "#[allow(unused_imports)] use binder::{refusal,wire::{Reader,Writer}};\n")

# stderr is a real descriptor. A datagram socket keeps every write(2) apart,
# and its closed peer makes each later write fail.
SINK = r"""
use std::os::{fd::AsRawFd,unix::net::UnixDatagram};
unsafe extern "C" { fn dup2(from:i32,to:i32)->i32; }
fn sink()->UnixDatagram{
    let (ours,theirs)=UnixDatagram::pair().unwrap();
    ours.set_nonblocking(true).unwrap();
    // The hook of the test cannot use the descriptor under test.
    std::panic::set_hook(Box::new(|why|println!("{why}")));
    // SAFETY: both descriptors are open and fd 2 belongs to this process.
    assert_eq!(unsafe{dup2(theirs.as_raw_fd(),2)},2);
    ours
}
fn lines(from:&UnixDatagram)->Vec<String>{
    let mut all=vec![];let mut b=[0;512];
    while let Ok(n)=from.recv(&mut b){all.push(String::from_utf8(b[..n].to_vec()).unwrap())}
    all
}
struct Call<'a>{node:u64,code:u32,parcel:&'a[u8]}
#[derive(Debug,PartialEq)]
struct Parcel(Vec<u8>);
impl Parcel{fn new(bytes:Vec<u8>,_:Vec<u64>)->Self{Self(bytes)}}
fn refused(code:i32,name:&str)->Vec<u8>{
    let mut b=code.to_le_bytes().to_vec();
    b.extend((name.len() as i32).to_le_bytes());
    for u in name.encode_utf16(){b.extend(u.to_le_bytes())}
    b.extend([0,0]);while b.len()%4!=0{b.push(0)}
    b.extend([0;4]);b
}
"""


def service(body, main):
    pilot(MODULES + SINK + body + "\nfn main(){\n" + main + "\n}")


class ServiceFrames(unittest.TestCase):
    def test_checkpoint_messages(self):
        service("", r"""
use crate::core::constants::android::service_log::*;
let log = sink();
refusal::note_static(VOLD_NEEDS_CHECKPOINT);
refusal::note_static(VOLD_NO_CHECKPOINT);
assert_eq!(lines(&log), ["vold: needsCheckpoint true\n", "vold: needsCheckpoint false\n"]);
drop(log);
refusal::note_static(VOLD_NO_CHECKPOINT);
""")

    def test_prefix(self):
        source = (BINDER / "bundle/validation.rs").read_text()
        self.assertEqual(len(BACKFILL.findall(item(source, "write"))), 1, "only the envelope skips its magic")
        accounts = (ANDROID / "facades/accounts/protocol.rs").read_text()
        self.assertEqual(len(BACKFILL.findall(accounts)), 0)
        service("", r"""
    let mut w=Writer::default();
    w.i32(7);
    w.sized(|w|{w.i32(1);w.sized(|w|{w.string8(Some("abcd"));});}).i32(9);
    w.sized(|_|{});
    let words=[7i32,20,1,12,4,i32::from_le_bytes(*b"abcd"),0,9,0];
    assert_eq!(w.bytes,words.map(i32::to_le_bytes).concat());
""")

    def test_lists(self):
        places = {"facades/content.rs": 0, "facades/channels/protocol.rs": 0,
                  "facades/accounts/protocol.rs": 0, "audio/attributes.rs": 0}
        found = {p: len(BACKFILL.findall((ANDROID / p).read_text())) for p in places}
        self.assertEqual(found, places)
        channels = (ANDROID / "facades/channels/protocol.rs").read_text()
        service(function(channels, "write_slice").replace("pub(super) ", ""), r"""
    use std::cell::Cell;
    for kept in [vec![],vec![5,6]] {
        let seen=Cell::new(0);
        let items=[4,5,6];
        let mut w=Writer::default();w.i32(8);
        write_slice(&mut w,"C",items.iter().filter(|n|{seen.set(seen.get()+1);kept.contains(*n)}),|n,w|{w.i32(*n);});
        let mut e=Writer::default();e.i32(8).i32(kept.len() as i32);
        for (i,n) in kept.iter().enumerate(){if i==0{e.string("C");}e.i32(1).i32(*n);}
        assert_eq!(w.bytes,e.bytes);
        assert_eq!(seen.get(),3);
        let mut list=Writer::default();
        list.inline_list("C",kept.iter(),|w,n|{w.i32(*n);});
        assert_eq!(&list.bytes[..4],&[1,0,0,0]);
        assert_eq!(&list.bytes[4..],&e.bytes[4..]);
    }
""")

    def test_vold(self):
        answer = item((ANDROID / "vold/endpoint.rs").read_text(), "answer")
        service(r"""
const DESCRIPTOR:&str="android.os.IVold";
struct Vold;
impl Vold {
    fn dispatch(&mut self,_:&Call<'_>,out:&mut Writer)->Result<(),i32>{out.i32(0).i32(41);Err(-7)}
""" + answer + "}", r"""
    let log=sink();
    let call=Call{node:1,code:8,parcel:&[]};
    assert_eq!(Vold.answer(&call).0,refused(-7,"IVold"));
    assert_eq!(lines(&log),["vold: rejected code=8 exception=-7\n"]);
    drop(log);
    assert_eq!(Vold.answer(&call).0,refused(-7,"IVold"));
""")

    def test_storaged(self):
        answer = item((ANDROID / "storaged.rs").read_text(), "answer")
        service(r"""
const DESCRIPTOR:&str="android.os.IStoraged";
struct History;
impl History {
    fn load(&mut self,_:&Call<'_>)->Result<(),i32>{Err(-5)}
""" + answer + "}", r"""
    let log=sink();
    let call=Call{node:1,code:2,parcel:&[]};
    assert_eq!(History.answer(&call).0,refused(-5,"IStoraged"));
    assert_eq!(lines(&log),["storaged: rejected code=2 exception=-5\n"]);
    drop(log);
    assert_eq!(History.answer(&call).0,refused(-5,"IStoraged"));
""")

    def test_netd(self):
        netd = (ANDROID / "netd/mod.rs").read_text()
        codes = "\n".join(re.findall(r"^const (?:TETHER|BANDWIDTH)\w+: \w+ = .*;", netd, re.M))
        service(codes + r"""
use crate::core::constants::android::parcel::EX_SERVICE_SPECIFIC;
const DESCRIPTOR:&str="android.net.INetd";
mod resolver{pub struct Resolver;pub fn answer(_:Option<&Resolver>,_:&crate::Call<'_>)->crate::Parcel{unreachable!()}}
fn tether_stats(_:&Call<'_>)->Result<Vec<u8>,i32>{Err(-1)}
fn global_alert(c:&Call<'_>)->Result<(i32,&'static str),i32>{if c.parcel.is_empty(){Err(-2)}else{Ok((95,"no"))}}
struct Reporter{resolver:Option<resolver::Resolver>}
impl Reporter {
    fn update(&mut self,_:&Call<'_>)->Result<(),i32>{Err(-7)}
""" + item(netd, "answer").replace("super::binder::host_service::NODE", "1") + "}\n"
              + (function(netd, "reject") if "fn reject(" in netd else ""), r"""
    let mut service=Reporter{resolver:None};
    let log=sink();
    for closed in [false,true] {
        if closed {assert_eq!(unsafe{dup2(UnixDatagram::pair().unwrap().0.as_raw_fd(),2)},2);}
        for (code,exception) in [(14,-1),(49,-2),(90,-7)] {
            let reply=service.answer(&Call{node:1,code,parcel:&[]});
            assert_eq!(reply.0,refused(exception,"INetd"));
            if !closed {assert_eq!(lines(&log),[format!("netd: rejected code={code} exception={exception}\n")]);}
        }
        let alert=service.answer(&Call{node:1,code:49,parcel:&[1]});
        let mut expected=refused(-8,"no");expected.extend(95i32.to_le_bytes());
        assert_eq!(alert.0,expected);
        if !closed {assert_eq!(lines(&log),["netd: global alert unavailable errno=95\n"]);}
    }
""")

    def test_resolver(self):
        source = (ANDROID / "netd/resolver.rs").read_text()
        service(r"""
const DESCRIPTOR:&str="android.net.IDnsResolver";
const EX_SECURITY:i32=-1;
struct Resolver{node:u64}
impl Resolver{fn dispatch(&self,_:&Call<'_>,_:&mut Writer)->Result<(),i32>{Err(-7)}}
""" + function(source, "answer").replace("pub(super) ", ""), r"""
    let log=sink();
    let call=Call{node:2,code:3,parcel:&[]};
    assert_eq!(answer(None,&call).0,refused(-1,DESCRIPTOR));
    assert_eq!(answer(Some(&Resolver{node:2}),&call).0,refused(-7,DESCRIPTOR));
    assert_eq!(lines(&log),["dnsresolver: rejected transaction 3 exception=-1\n",
                            "dnsresolver: rejected transaction 3 exception=-7\n"]);
    drop(log);
    assert_eq!(answer(None,&call).0,refused(-1,DESCRIPTOR));
""")

    def test_gatekeeper(self):
        source = (ANDROID / "gatekeeper.rs").read_text()
        service(r"""
use std::{fs::File,io,os::unix::net::UnixStream};
const NAME:&str="android.service.gatekeeper.IGateKeeperService";
mod private_files{pub fn entries(_:&std::fs::File)->std::io::Result<Vec<u8>>{Ok(vec![])}}
enum FixturePrincipal{Gatekeeper}
enum Stability{System}
struct Domain;
impl Domain{fn remote(_:UnixStream,_:FixturePrincipal)->io::Result<Self>{Ok(Self)}}
struct HostService;
impl HostService{
    fn register_with_security_context(_:Domain,_:&str,_:Stability)->io::Result<Self>{Ok(Self)}
    fn run(&self,f:&mut impl FnMut(&Call<'_>)->Vec<u8>)->io::Result<()>{
        let call=Call{node:1,code:7,parcel:&[]};
        let log=sink();
        assert_eq!(f(&call),refused(-7,NAME));
        assert_eq!(lines(&log),["gatekeeper: rejected method=7 exception=-7\n"]);
        drop(log);
        assert_eq!(f(&call),refused(-7,NAME));
        Ok(())
    }
}
fn query(_:&Call<'_>,_:&File)->Result<i64,i32>{Err(-7)}
""" + function(source.replace("pub fn serve", "fn serve"), "serve"), r"""
    serve(UnixStream::pair().unwrap().0,File::open(".").unwrap()).unwrap();
""")

    def test_events(self):
        # A closed or full log never ends a service. No event may panic, and
        # each one is a single write.
        services = ["vold", "storaged.rs", "gatekeeper.rs", "netd", "audio", "lmkd", "keystore",
                    "settings", "properties", "intent", "facades"]
        left = []
        for name in services:
            path = ANDROID / name
            for file in [path] if path.suffix else sorted(path.rglob("*.rs")):
                if file.name == "tests.rs":
                    continue
                if "eprintln!" in file.read_text().split("#[cfg(test)]\nmod tests {")[0]:
                    left.append(str(file.relative_to(ANDROID)))
        self.assertEqual(left, [])
