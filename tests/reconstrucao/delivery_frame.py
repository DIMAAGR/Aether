"""Exact delivery bytes, cut points and marker ordering without live rights."""
import unittest

from .selecao import ROOT, function
from .transport_buffer import check


def probe(main):
    source = (ROOT / "src/subsystems/android/binder/context_transport/delivery.rs").read_text()
    source = source.replace("pub(super) fn send_received", "fn send_received")
    sender = function(source, "send_received").replace("UnixStream", "Channel")

    codec = (ROOT / "src/subsystems/android/binder/parcel/rights.rs").read_text()
    i = codec.index("    pub(crate) fn check_tube(")
    tube = codec[i:codec.index("\n    }", i)+6]
    def setup(code):
        code = code.replace("fn check_tube(&self)->io::Result<()> {unreachable!()}",
                            tube.replace("TYPE_FD", "0x66642a85u32").replace("OBJECT_SIZE", "24"))
        return code.replace("fn main(){", MODEL + sender + "\nfn main(){", 1)

    check(main, setup)


MODEL = r'''
use std::io::IoSlice;
struct Channel{
    buf:Vec<u8>,limit:usize,stop:usize,zero:bool,interrupt:bool,calls:usize,
    fail_right:bool,right:Option<usize>,
}
impl Default for Channel{
    fn default()->Self{Self{buf:Vec::with_capacity(2048),limit:usize::MAX,stop:usize::MAX,
        zero:false,interrupt:false,calls:0,fail_right:false,right:None}}
}
impl Channel{fn as_fd(&mut self)->&mut Self{self}}
impl Write for Channel{
    fn write(&mut self,b:&[u8])->io::Result<usize>{self.write_vectored(&[IoSlice::new(b)])}
    fn write_vectored(&mut self,parts:&[IoSlice<'_>])->io::Result<usize>{
        self.calls+=1;
        if std::mem::take(&mut self.interrupt){return Err(io::ErrorKind::Interrupted.into())}
        if self.buf.len()==self.stop{
            return if self.zero{Ok(0)}else{Err(io::ErrorKind::BrokenPipe.into())}
        }
        let mut n=0;
        for part in parts{
            let take=part.len().min(self.limit-n).min(self.stop-self.buf.len());
            self.buf.extend_from_slice(&part[..take]);
            n+=take;
            if take<part.len(){break}
        }
        Ok(n)
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
fn send_parcel_files(c:&mut Channel,p:&Parcel)->io::Result<()>{
    if p.file.is_some()||p.tube.is_some(){
        assert!(c.right.replace(c.buf.len()).is_none());
        if c.fail_right{return Err(io::ErrorKind::BrokenPipe.into())}
    }
    Ok(())
}
fn record(file:bool,reply:bool)->ReceivedParcel{
    ReceivedParcel{
        binder:0x0102030405060708,cookie:COOKIE,code:12,pid:44,uid:10093,flags:42,reply,
        parcel:Parcel{bytes:vec![9;128],offsets:(0..64).collect(),file:file.then_some(()),
            region:file.then_some(Drawing(512,23)),..Default::default()},
        security_context:vec![11,22,33],
    }
}
fn expected(file:bool,reply:bool)->(Vec<u8>,usize){
    let mut b=vec![if reply{9}else{8},8,7,6,5,4,3,2,1];
    b.extend(COOKIE.to_le_bytes());
    for word in [12u32,44,10093,42]{b.extend(word.to_le_bytes())}
    b.extend([64,if file{7}else{0}]);
    for offset in 0..64u64{b.extend(offset.to_le_bytes())}
    b.extend(128u32.to_le_bytes());b.extend([9;128]);
    if file{b.extend(512u64.to_le_bytes());b.extend(23u32.to_le_bytes())}
    let at=b.len();b.extend([3,0,0,0,11,22,33]);(b,at)
}
'''


class DeliveryFrame(unittest.TestCase):
    def test_preflight(self):
        probe(r'''
let mut seen=vec![];
for fault in 0..5 {
    let mut p=record(true,false);
    match fault {
        0=>p.parcel.bytes.resize(MAX_PARCEL+1,0),
        1=>p.parcel.offsets.push(1),
        2=>p.parcel.file=None,
        3=>p.security_context.resize(MAX_PARCEL+1,0),
        _=>p.parcel.graphics_reader=Some(()),
    }
    let mut c=Channel::default();
    assert_eq!(send_received(&mut c,&p).unwrap_err().kind(),io::ErrorKind::InvalidInput);
    seen.push((c.buf.len(),c.right));
}
assert_eq!(seen,[(0,None);5]);
''')

    def test_writes(self):
        probe(r'''
let mut calls=vec![];
for file in [false,true]{
    for reply in [false,true]{
        let p=record(file,reply);let (expected,at)=expected(file,reply);
        let mut c=Channel::default();
        FRESH.store(0,Relaxed);GROW.store(0,Relaxed);
        send_received(&mut c,&p).unwrap();
        assert_eq!(cost(),(0,0));
        assert_eq!(c.buf,expected);assert_eq!(c.right,file.then_some(at));
        calls.push(c.calls);
    }
}
assert_eq!(calls,[1,1,2,2]);
''')

    def test_cuts(self):
        probe(r'''
let mut max_calls=0;
for file in [false,true]{
    let p=record(file,false);let (expected,at)=expected(file,false);
    for zero in [false,true]{
        for stop in 0..=expected.len(){
            let mut c=Channel{limit:17,stop,zero,interrupt:true,..Default::default()};
            let result=send_received(&mut c,&p);
            if stop==expected.len(){result.unwrap()}else{
                assert_eq!(result.unwrap_err().kind(),if zero{io::ErrorKind::WriteZero}else{io::ErrorKind::BrokenPipe});
            }
            assert_eq!(c.buf,&expected[..stop]);
            assert_eq!(c.right,(file&&stop>=at).then_some(at));
            max_calls=max_calls.max(c.calls);
        }
    }
    if file{
        let mut c=Channel{fail_right:true,..Default::default()};
        assert_eq!(send_received(&mut c,&p).unwrap_err().kind(),io::ErrorKind::BrokenPipe);
        assert_eq!(c.buf,&expected[..at]);assert_eq!(c.right,Some(at));
    }
}
assert!(max_calls<=46,"{max_calls}");
''')

    # Exercise the outer protocol separately. A response callback can fail
    # after a successful status with the very same kind as a complete refusal.
    def test_response(self):
        root = ROOT / "src/subsystems/android/binder/context_transport"
        source = ((root / "mod.rs").read_text()
                  + (root / "client.rs").read_text().replace("pub(super) fn exchange<", "fn exchange<"))
        start = source.index("    fn exchange<T>(")
        end = source.index("\n}", start)
        constants = source[source.index("const INSTALL"):source.index("pub(super) struct RemoteContext")]
        from .selecao import pilot
        from .unix_retire import host
        pilot(host() + constants + r'''
use std::{sync::Mutex,io::{self,Read,Write,ErrorKind::*},os::{fd::AsFd,unix::net::UnixStream},net::Shutdown};
struct RemoteContext{channel:Mutex<UnixStream>}
struct Parcel;
fn send_parcel_files(_fd:std::os::fd::BorrowedFd<'_>,_:&Parcel)->io::Result<()>{unreachable!()}
mod process{
    pub fn supervisor_gone()->bool{false}
    pub fn exit_worker(_:i32)->!{panic!("no supervisor action expected")}
}
impl RemoteContext{
''' + source[start:end] + r'''
}
fn main(){
    for (opcode,status,kind) in [(CALL,2,PermissionDenied),(REPLY,7,WouldBlock),(CALL,5,InvalidInput)]{
        let (c,mut peer)=UnixStream::pair().unwrap();
        let owner=RemoteContext{channel:Mutex::new(c)};
        peer.write_all(&[status,0]).unwrap();
        let err=owner.exchange(&[opcode],|_,s|{assert_eq!(s,status);Err::<(),_>(kind.into())});
        assert_eq!(err.unwrap_err().kind(),kind);
        assert_eq!(owner.exchange(&[RELEASE],|_,s|Ok(s)).unwrap(),0);
        let mut wire=[0;2];peer.read_exact(&mut wire).unwrap();assert_eq!(wire,[opcode,RELEASE]);
    }
    let mut retained=vec![];
    for (opcode,status,kind) in [(COMPUTE_ACCESS,0,WouldBlock),(CONNECT_DISPLAY_VSYNC,0,Other),
        (RECEIVE_OR_WAIT,WAIT_FOR_WORK,WouldBlock),(RECEIVE,8,PermissionDenied),
        (NODE_WORK,NODE_WORK,InvalidInput),(RECEIVE,9,NotConnected),(RECEIVE,42,InvalidData)]{
        let (c,mut peer)=UnixStream::pair().unwrap();
        let owner=RemoteContext{channel:Mutex::new(c)};
        peer.write_all(&[status,77]).unwrap();
        let err=owner.exchange(&[opcode],|socket,s|{
            assert_eq!(s,status);
            let mut prefix=[0];socket.read_exact(&mut prefix)?;assert_eq!(prefix,[77]);
            Err::<(),_>(kind.into())
        });
        assert_eq!(err.unwrap_err().kind(),kind);
        let mut wire=[0];peer.read_exact(&mut wire).unwrap();assert_eq!(wire,[opcode]);
        peer.set_nonblocking(true).unwrap();
        match peer.read(&mut wire){
            Ok(0)=>(),
            Err(e) if e.kind()==WouldBlock=>retained.push(opcode),
            other=>panic!("{other:?}"),
        }
    }
    assert!(retained.is_empty(),"{retained:?}");
}
''')

    def test_tube(self):
        probe(r'''
let mut p=record(false,false);
p.security_context.clear();
p.parcel.offsets=vec![8,32];
p.parcel.bytes=vec![0;56];p.parcel.bytes[4]=1;
for i in [8,32]{p.parcel.bytes[i..i+4].copy_from_slice(&0x66642a85u32.to_le_bytes());}
p.parcel.tube=Some(());
let mut c=Channel::default();
send_received(&mut c,&p).unwrap();
assert_eq!(c.right,Some(33+2+16+4+56));
assert_eq!(&c.buf[33..35],&[2,3]);
assert_eq!(&c.buf[c.right.unwrap()..],&[0;4]);
p.parcel.bytes[36]=1;
let mut bad=Channel::default();
assert_eq!(send_received(&mut bad,&p).unwrap_err().kind(),io::ErrorKind::InvalidData);
assert!(bad.buf.is_empty()&&bad.right.is_none());
''')
