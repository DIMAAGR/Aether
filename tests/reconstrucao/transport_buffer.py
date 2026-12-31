"""R249. Count request construction only, up to the transport lock."""
import unittest

from .allocations import FRESH_COUNTER
from .constant_modules import UNIT_CONTRACT
from .linux_words import WORDS
from .selecao import ROOT, function, pilot


def method(source, name):
    start = source.index("    pub(super) fn " + name + "(")
    # The pilot puts RemoteContext in the crate root, without its parent.
    return source[start:source.index("\n    }", start) + len("\n    }")].replace("pub(super) fn", "fn")


def check(body, adapt=lambda source: source):
    binder = ROOT / "src/subsystems/android/binder"
    transport = ((binder / "context_transport/mod.rs").read_text()
                 + (binder / "context_transport/client.rs").read_text().replace(
                     "pub(in super::super) fn ", "pub(super) fn "))
    codec = "\n".join((binder / "parcel" / f"{name}.rs").read_text()
                      for name in ("mod", "codec", "lifetime")).replace("pub(in super::super)", "pub(super)")
    counter = FRESH_COUNTER.replace(
        "unsafe { System.realloc(ptr, layout, size) }",
        "GROW.fetch_add(1, Relaxed); unsafe { System.realloc(ptr, layout, size) }",
    )
    assert counter != FRESH_COUNTER
    constants = transport[transport.index("const INSTALL"):transport.index("pub(super) struct RemoteContext")]
    methods = "\n".join(method(transport, name) for name in (
        "compute_access", "submit_parcel", "receive_parcel", "thread_exit",
        "acknowledge", "retire", "suspend_blocker",
    ))
    limits = "\n".join(line for line in codec.splitlines() if line.startswith((
        "pub(crate) const MAX_PARCEL:", "pub(crate) const MAX_OFFSETS:", "pub(crate) const CLEAR_BUF:",
    )))
    region = codec[codec.index("pub(crate) enum SharedRegion"):codec.index("impl SharedRegion")]
    wipe = function(codec, "wipe").replace("fn wipe(", "fn scrub(")
    writer = "\n".join(function(codec, name) for name in (
        "payload_len", "write_body", "write_payload", "parcel_kind", "write_parcel", "encode_offsets",
        "with_layout", "write_parts", "encode_parcel"
    ) if f"fn {name}" in codec)
    pilot(adapt(counter + WORDS + "mod core {" + UNIT_CONTRACT + "}\n" + r'''
use crate::core::constants::units::KIB;
use shared::codecs::binary::little_endian::{u32_at, u64_at};
use std::{cell::RefCell,io::{self,Read,Write},os::{fd::AsFd,unix::net::UnixStream}};
static GROW:AtomicUsize=AtomicUsize::new(0);
static WIPED:AtomicUsize=AtomicUsize::new(0);
const TID:i64=0x102030405060708;
const HANDLE:u32=0xfedcba98;
const COOKIE:u64=0x8877665544332211;
fn cost()->(usize,usize){ (FRESH.load(Relaxed),GROW.load(Relaxed)) }

mod parcel {
    use super::*;
''' + limits + "\n#[derive(Clone, Copy)]\n" + region + r'''
    // Only presence is tested by the writer. No host rights enter this pilot.
    #[derive(Default)]
    pub struct Parcel {
        pub bytes:Vec<u8>,pub offsets:Vec<u64>,pub region:Option<SharedRegion>,
        pub file:Option<()>,pub graphics_reader:Option<()>,pub graphics_credit:Option<()>,
        pub tube:Option<()>,pub clear:bool,pub input_channel:bool,pub document:bool,
        pub provided:bool,pub bridge:bool,pub shared:bool,pub withheld:bool,pub write_only:bool,
    }
    impl Parcel {fn check_tube(&self)->io::Result<()> {unreachable!()}}
    pub fn read_parcel(_:&UnixStream,_:u32)->io::Result<Parcel> {unreachable!()}
    pub fn read_payload(_:&UnixStream)->io::Result<Vec<u8>> {unreachable!()}
    pub fn wipe(bytes:&mut [u8]){
        scrub(bytes);
        assert!(bytes.iter().all(|&b| b==0));
        WIPED.store(bytes.len(),Relaxed);
    }
''' + wipe + "\n" + writer + r'''
}
use parcel::{Parcel,SharedRegion::*,MAX_PARCEL};
mod unix_rights {
    pub fn receive_marked_descriptor(_:std::os::fd::BorrowedFd<'_>)->std::io::Result<()> {unreachable!()}
}
enum Delivery {
    Wait(()), Node{binder:u64,cookie:u64,acquire:u8,release:u8},
    DeadReply, Death(u64), DeathCleared(u64), Parcel(ReceivedParcel),
}
struct ReceivedParcel {
    binder:u64,cookie:u64,code:u32,pid:u32,uid:u32,flags:u32,
    reply:bool,parcel:Parcel,security_context:Vec<u8>
}
''' + constants + "\n" + function(transport, "read_access_frame") + r'''
struct RemoteContext {
    expected:Vec<u8>, status:u8, input:RefCell<UnixStream>, parcel:Option<*const Parcel>,
    seen:std::cell::Cell<Option<(usize,usize)>>,
}
impl RemoteContext {
    fn fixture(expected:Vec<u8>, status:u8, reply:&[u8], parcel:Option<&Parcel>)->Self {
        let (reader,mut peer)=UnixStream::pair().unwrap();
        peer.write_all(reply).unwrap();
        drop(peer);
        let context=Self{expected,status,input:RefCell::new(reader),parcel:parcel.map(std::ptr::from_ref),
                         seen:std::cell::Cell::new(None)};
        FRESH.store(0,Relaxed);
        GROW.store(0,Relaxed);
        WIPED.store(0,Relaxed);
        context
    }
    fn exchange<T>(&self, request:&[u8], read:impl FnOnce(&mut UnixStream,u8)->io::Result<T>)->io::Result<T>{
        self.exchange_with_file(request,None,read)
    }
    fn exchange_with_file<T>(&self,request:&[u8],parcel:Option<&Parcel>,
                         read:impl FnOnce(&mut UnixStream,u8)->io::Result<T>)->io::Result<T>{
        assert_eq!(self.seen.replace(Some(cost())),None);
        assert_eq!(request,self.expected);
        assert_eq!(parcel.map(std::ptr::from_ref),self.parcel);
        read(&mut self.input.borrow_mut(),self.status)
    }
''' + methods + "\n}\nfn main(){\n" + body + "\n}"))


class TransportBuffer(unittest.TestCase):
    def test_access(self):
        check(r'''
    let mut costs=vec![];
    for n in [0usize,1,768] {
        let request=vec![0x75;n];
        let mut expected=vec![4,8,7,6,5,4,3,2,1];
        expected.extend((n as u16).to_le_bytes());
        expected.extend(&request);
        let r=RemoteContext::fixture(expected,0,&[2,0,17,18],None);
        assert_eq!(r.compute_access(TID,&request).unwrap(),[17,18]);
        costs.push(r.seen.get().unwrap());
    }
    for (status,response,kind) in [
        (0,&[1,3][..],io::ErrorKind::InvalidData),
        (0,&[1,0][..],io::ErrorKind::UnexpectedEof),
        (2,&[][..],io::ErrorKind::PermissionDenied),
        (5,&[][..],io::ErrorKind::InvalidInput),
    ] {
        let r=RemoteContext::fixture(vec![4,8,7,6,5,4,3,2,1,0,0],status,response,None);
        assert_eq!(r.compute_access(TID,&[]).unwrap_err().kind(),kind);
    }
    let r=RemoteContext::fixture(vec![],0,&[],None);
    assert_eq!(r.compute_access(TID,&[0;769]).unwrap_err().kind(),io::ErrorKind::InvalidInput);
    assert_eq!(r.seen.get(),None);
    assert_eq!(cost(),(0,0));
    eprintln!("access {costs:?}");
    assert!(costs.iter().all(|&(alloc,grow)|alloc<=1 && grow==0));
''')

    def test_submission(self):
        check(r'''
    let mut costs=vec![];
    for (region,kind,suffix) in [
        (None,0,vec![]),
        (Some(Graphics(7)),6,7u64.to_le_bytes().to_vec()),
        (Some(Fonts(8)),2,8u64.to_le_bytes().to_vec()),
        (Some(Drawing(9,5)),7,vec![9,0,0,0,0,0,0,0,5,0,0,0]),
        (Some(Profile(11)),9,11u32.to_le_bytes().to_vec()),
        (Some(Settings([12;36])),4,vec![12;36]),
    ] {
        for (reply,n,count,clear,flags,status) in [
            (false,0usize,0usize,false,0u32,0),(true,73,2,false,0,0),
            (false,262144,64,false,0,0),(false,112,0,false,32,2),
            (false,34,0,true,0,0)
        ] {
            let p=Parcel{bytes:vec![0x55;n],offsets:(0..count).map(|i|24*i as u64).collect(),
                clear,region,file:region.map(|_|()),graphics_reader:matches!(region,Some(Graphics(_))).then_some(()),
                ..Default::default()};
            let mut expected=vec![if reply{6}else{5},8,7,6,5,4,3,2,1];
            expected.extend(HANDLE.to_le_bytes());
            expected.extend(31u32.to_le_bytes());
            expected.extend(flags.to_le_bytes());
            expected.extend([count as u8,if clear && region.is_none(){8}else{kind}]);
            for index in 0..count {expected.extend((24*index as u64).to_le_bytes());}
            expected.extend((n as u32).to_le_bytes());
            expected.extend(&p.bytes);
            expected.extend(&suffix);
            let r=RemoteContext::fixture(expected,status,&[],Some(&p));
            let result=r.submit_parcel(TID,reply,HANDLE,31,flags,&p);
            if status==2 {assert_eq!(result.unwrap_err().kind(),io::ErrorKind::PermissionDenied)}
            else {result.unwrap();}
            let wipe=if clear || flags==32 {r.expected.len()} else {0};
            assert_eq!(WIPED.load(Relaxed),wipe);
            assert!(p.bytes.iter().all(|&v|v==0x55));
            costs.push(r.seen.get().unwrap());
        }
    }
    for p in [
        Parcel{bytes:vec![0;262145],..Default::default()},
        Parcel{offsets:vec![0;65],..Default::default()},
        Parcel{region:Some(Graphics(1)),file:Some(()),..Default::default()},
    ] {
        let r=RemoteContext::fixture(vec![],0,&[],Some(&p));
        assert_eq!(r.submit_parcel(TID,false,1,2,0,&p).unwrap_err().kind(),io::ErrorKind::InvalidInput);
        assert_eq!(r.seen.get(),None);
    }
    eprintln!("submit {costs:?}");
    assert!(costs.iter().all(|&c|c==(1,0)));
''')

    def test_fixed_requests(self):
        check(r'''
    let mut costs=vec![];
    let r=RemoteContext::fixture(vec![12,8,7,6,5,4,3,2,1],0,&[],None);
    r.thread_exit(TID).unwrap();
    costs.push(r.seen.get().unwrap());
    for (nodes,wait,opcode) in [(true,false,14),(true,true,14),(false,false,7),(false,true,32)] {
        let r=RemoteContext::fixture(vec![opcode,8,7,6,5,4,3,2,1,31,0,0,0],7,&[],None);
        assert!(r.receive_parcel(TID,31,nodes,wait).unwrap().is_none());
        costs.push(r.seen.get().unwrap());
    }
    for (kind,status) in [(1,0),(2,5)] {
        let mut expected=vec![13,kind,8,7,6,5,4,3,2,1];
        expected.extend(COOKIE.to_le_bytes());
        let r=RemoteContext::fixture(expected,status,&[],None);
        let result=r.acknowledge(TID as u64,COOKIE,kind);
        if status==5 {assert_eq!(result.unwrap_err().kind(),io::ErrorKind::InvalidInput)}
        else {result.unwrap();}
        costs.push(r.seen.get().unwrap());
    }
    for (force,status) in [(false,7),(true,0),(true,2)] {
        let mut expected=vec![33,u8::from(force)];
        expected.extend(COOKIE.to_le_bytes());
        let r=RemoteContext::fixture(expected,status,&[],None);
        let result=r.retire(COOKIE,force);
        if status==2 {assert_eq!(result.unwrap_err().kind(),io::ErrorKind::PermissionDenied)}
        else {assert_eq!(result.unwrap(),status==0);}
        costs.push(r.seen.get().unwrap());
    }
    eprintln!("fixed {costs:?}");
    assert!(costs.iter().all(|&c|c==(0,0)));
''')

    def test_suspend_names(self):
        check(r'''
    let mut costs=vec![];
    for (acquire,n,opcode,status) in [(true,0,17,0),(false,0,18,0),(true,1,15,7),
                                      (false,1,16,5),(true,255,15,0),(false,255,16,2)] {
        let name=vec![65;n];
        let mut expected=vec![opcode,n as u8];
        expected.extend(&name);
        let r=RemoteContext::fixture(expected,status,&[],None);
        let result=r.suspend_blocker(acquire,&name);
        match status {
            0=>result.unwrap(),
            2=>assert_eq!(result.unwrap_err().kind(),io::ErrorKind::PermissionDenied),
            5=>assert_eq!(result.unwrap_err().kind(),io::ErrorKind::InvalidInput),
            7=>assert_eq!(result.unwrap_err().kind(),io::ErrorKind::WouldBlock),
            _=>unreachable!(),
        }
        costs.push(r.seen.get().unwrap());
    }
    let r=RemoteContext::fixture(vec![],0,&[],None);
    assert_eq!(r.suspend_blocker(true,&[65;256]).unwrap_err().kind(),io::ErrorKind::InvalidInput);
    assert_eq!(r.seen.get(),None);
    assert_eq!(cost(),(0,0));
    eprintln!("suspend {costs:?}");
    assert!(costs.iter().all(|&c|c==(0,0)));
''')
