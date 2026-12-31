"""Private wire and lifetime probes. No live broker or guest."""
import unittest

from .allocations import FRESH_COUNTER
from .linux_words import WORDS
from .selecao import ROOT, function
from .constant_modules import pilot
from .unix_retire import host


def fixture(*, transport=True):
    root = ROOT / "src/subsystems/android/binder/bridge"
    front = (root / "mod.rs").read_text()

    def child(name):
        return (root / (name + ".rs")).read_text().split("use super::*;")[1].replace("pub(super) fn ", "fn ")

    wire = child("wire")
    # Reassemble the owning impls in the order expected by the injected transport.
    source = (front[:front.index("#[derive(Default)]")]
              + wire[:wire.index("/// Read and rewrite")]
              + front[front.index("#[derive(Default)]"):front.index("/// Name the caller")]
              + wire[wire.index("/// Read and rewrite"):] + front[front.index("/// Name the caller"):front.index("#[cfg(test)]")]
              + child("lifecycle") + child("outgoing") + front[front.index("#[cfg(test)]"):])
    part = "use crate::core::constants::android::binder::{TYPE_HANDLE, TYPE_BINDER};\n"
    part += source[source.index("use std::{"):source.index("/// Name the caller")]
    if not transport:
        end = part.rindex("\n    }", 0, part.index("    fn write("))
        part = part[:end] + "\n    }\n}\n" + part[part.index("#[derive(Default)]"):]
    elif "write_parts(stream" in part:
        codec = (ROOT / "src/subsystems/android/binder/parcel/codec.rs").read_text().replace("pub(in super::super)", "pub(super)")
        for name in ("write_parts", "encode_offsets", "read_offsets"):
            part += function(codec, name).replace("pub(super) ", "") + "\n"
    return source, FRESH_COUNTER + WORDS + part


def wire(main):
    _, body = fixture()
    pilot(body.replace("unix::net::UnixStream", "unix::net::UnixStream as Socket") + r"""
use std::io::IoSlice as Slice;
const MAX_PARCEL:usize=256*1024;
const MAX_OFFSETS:usize=64;
const STATUS_CODE:u32=8;
struct Domain;
static MARK:AtomicUsize=AtomicUsize::new(0);
mod unix_rights{
    use super::*;
    pub fn send_marked_file(_:std::os::fd::BorrowedFd<'_>,_:&File)->io::Result<()>{
        MARK.fetch_add(1,Relaxed);Ok(())
    }
    pub fn receive_marked_descriptor(_:std::os::fd::BorrowedFd<'_>)->io::Result<File>{
        MARK.fetch_add(1,Relaxed);File::open("/dev/null")
    }
}
use std::cell::Cell;
struct UnixStream {
    socket: Socket, reads:Cell<usize>, limit:usize, interrupt:Cell<bool>,
}
impl AsFd for UnixStream{
    fn as_fd(&self)->std::os::fd::BorrowedFd<'_>{self.socket.as_fd()}
}
impl Read for &UnixStream {
    fn read(&mut self, buf:&mut [u8])->io::Result<usize>{
        self.reads.set(self.reads.get()+1);
        let n=buf.len().min(self.limit);
        (&self.socket).read(&mut buf[..n])
    }
}
impl Write for &UnixStream {
    fn write(&mut self,buf:&[u8])->io::Result<usize>{
        if self.interrupt.replace(false){return Err(ErrorKind::Interrupted.into())}
        (&self.socket).write(&buf[..buf.len().min(self.limit)])
    }
    fn write_vectored(&mut self,buf:&[Slice<'_>])->io::Result<usize>{
        if self.limit==usize::MAX{return (&self.socket).write_vectored(buf)}
        self.write(buf.iter().find(|b|!b.is_empty()).unwrap())
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
fn pair(limit:usize)->(UnixStream,Socket){
    let (socket,peer)=Socket::pair().unwrap();
    (UnixStream{socket,reads:Cell::new(0),limit,interrupt:Cell::new(true)},peer)
}
fn expected()->Vec<u8>{
    let mut b=vec![1,1,4,3,2,1,7,0,0,0,3,0,0,0,0,6,0,0,64,0,0,0];
    b.extend([85;1536]);
    for i in 0..64u64{b.extend((24*i).to_le_bytes());} b
}
fn main(){
""" + main + "\n}")


class BinderBridge(unittest.TestCase):
    def test_write(self):
        wire(r"""
let mut f=Frame::plain(CALL,0x01020304,7);
f.flags=3;f.bytes=vec![85;1536];f.offsets=(0..64).map(|i|i*24).collect();
f.file=Some(Arc::new(File::open("/dev/null").unwrap()));
let mut count=0;
for limit in [usize::MAX,17]{
    let (s,mut peer)=pair(limit);
    FRESH.store(0,Relaxed);
    f.write(&s).unwrap();
    Frame::plain(TAKEN,0,0).write(&s).unwrap();
    count+=FRESH.load(Relaxed);
    drop(s);
    let mut got=Vec::new();peer.read_to_end(&mut got).unwrap();
    let mut want=expected();want.push(3);want.extend([0;21]);
    assert_eq!(got,want);
}
let (s,_peer)=pair(0);
assert_eq!(f.write(&s).unwrap_err().kind(),ErrorKind::WriteZero);
let (s,peer)=pair(17);drop(peer); assert!(f.write(&s).is_err());
assert_eq!(MARK.load(Relaxed),2);
assert_eq!(count,0,"temporary allocations");
f.offsets.push(0);
let (s,mut peer)=pair(17);
assert_eq!(f.write(&s).unwrap_err().kind(),ErrorKind::InvalidInput);
f.offsets.clear(); f.bytes.resize(MAX_PARCEL+1,0);
assert_eq!(f.write(&s).unwrap_err().kind(),ErrorKind::InvalidInput);
drop(s);assert_eq!(peer.read(&mut [0]).unwrap(),0);assert_eq!(MARK.load(Relaxed),2);
""")

    def test_read(self):
        wire(r"""
let bytes=expected();
let mut calls=0;
for limit in [usize::MAX,7]{
    let(s,mut peer)=pair(limit);peer.write_all(&bytes).unwrap();
    let mut second=[0;22]; second[0]=4; peer.write_all(&second).unwrap();drop(peer);
    let f=Frame::read(&s).unwrap();
    if limit==usize::MAX {calls=s.reads.get();}
    assert_eq!((f.kind,f.target,f.code,f.flags),(1,0x01020304,7,3));
    assert!(f.file.is_some());assert_eq!(f.bytes,[85;1536]);
    assert_eq!(f.offsets,(0..64).map(|i|i*24).collect::<Vec<_>>());
    assert_eq!(Frame::read(&s).unwrap().kind,4);
}
for cut in [0,21,22,31,1558,bytes.len()-1]{
    let(s,mut peer)=pair(17);peer.write_all(&bytes[..cut]).unwrap();drop(peer);
    assert_eq!(Frame::read(&s).err().unwrap().kind(),ErrorKind::UnexpectedEof);
}
for (at,b) in [(1,2),(16,5),(18,65)]{
    let(s,mut peer)=pair(100);
    let mut header=bytes[..22].to_vec();header[at]=b;
    peer.write_all(&header).unwrap();drop(peer);
    assert_eq!(Frame::read(&s).err().unwrap().kind(),ErrorKind::InvalidData);
    assert_eq!(s.reads.get(),1);
}
assert_eq!(MARK.load(Relaxed),2);
assert_eq!(calls,3,"read requests");
""")
        # The two headers put the table on opposite sides of the payload.
        # Only the bounded little-endian table codec is shared.
        binder = ROOT / "src/subsystems/android/binder"
        for name in ("bridge/wire.rs", "parcel/codec.rs"):
            source = (binder / name).read_text()
            self.assertIn("read_offsets(stream,", source)
            self.assertIn("encode_offsets(&", source)
    # Keep the real translation and table logic. Observe only at Domain boundaries.
    def test_outgoing(self):
        source, body = fixture(transport=False)
        methods = source[source.index("    fn outgoing("):source.index("    /// Submit here")]
        pilot(body + r"""
const STATUS_CODE:u32=8;
const TYPE_FD:u32=0x66642a85;
struct Domain;
#[derive(Default)]
struct Parcel {
    bytes:Vec<u8>,offsets:Vec<u64>,file:Option<Arc<File>>,clear:bool,
    region:Option<()>,tube:Option<()>,input_channel:bool,shared:bool,
}
impl Bridge {
    fn table(&self)->MutexGuard<'_,Table>{self.table.lock().unwrap()}
    fn pin(&self,table:&mut Table,h:u32)->io::Result<()>{*table.pinned.entry(h).or_default()+=1;Ok(())}
""" + methods + r"""
}
fn main(){
    let b=Bridge{domain:Domain,root:None,streams:vec![],table:Mutex::default(),
                 control:Mutex::default(),ended:AtomicBool::new(false),stop:UnixStream::pair().unwrap()};
    let send=|p:&mut Parcel| b.outgoing(Frame::plain(CALL,0,0),p);
    drop(b.table());
    let mut p=Parcel{bytes:vec![55;1024],..Default::default()};
    FRESH.store(0,Relaxed);
    let frame=send(&mut p).unwrap();let count=FRESH.load(Relaxed);assert_eq!(frame.bytes,[55;1024]);
    let mut h=vec![0;24];h[..4].copy_from_slice(&TYPE_HANDLE.to_le_bytes());h[8]=12;
    let mut p=Parcel{bytes:h.clone(),offsets:vec![0],clear:true,..Default::default()};
    let frame=send(&mut p).unwrap();
    assert_eq!(p.bytes,h,"source retained for Parcel::drop");
    assert_eq!(frame.bytes[..4],TYPE_BINDER.to_le_bytes());assert_eq!(b.table().pinned[&12],1);
    let mut p=Parcel{bytes:frame.bytes,offsets:frame.offsets,..Default::default()};
    let table=p.offsets.as_ptr();
    let frame=send(&mut p).unwrap();assert!(frame.returns());assert_eq!(frame.bytes[8],12);
    for mut p in [Parcel{region:Some(()),..Default::default()},Parcel{tube:Some(()),..Default::default()},
        Parcel{input_channel:true,..Default::default()},Parcel{shared:true,..Default::default()}]{
        assert_eq!(send(&mut p).err().unwrap().kind(),ErrorKind::PermissionDenied);
    }
    assert_eq!(send(&mut Parcel{offsets:vec![u64::MAX],..Default::default()}).err().unwrap().kind(),ErrorKind::InvalidData);
    assert_eq!(count,0,"parcel copies");
    assert_eq!(table,frame.offsets.as_ptr());
    for (node,expected) in [
        (ROOT_NODE,None), (FIRST_NODE-1,None), (FIRST_NODE,Some(0u64)),
        (FIRST_NODE+u64::from(u32::MAX),Some(u64::from(u32::MAX))),
        (FIRST_NODE+(1u64<<32),None), (u64::MAX,None),
    ] {
        let mut bytes=vec![0;24];
        bytes[..4].copy_from_slice(&TYPE_BINDER.to_le_bytes());
        bytes[8..16].copy_from_slice(&node.to_le_bytes());
        let result=send(&mut Parcel{bytes,offsets:vec![0],..Default::default()});
        match expected {
            None=>assert_eq!(result.err().unwrap().kind(),ErrorKind::PermissionDenied),
            Some(handle)=>{
                let frame=result.unwrap();
                assert_eq!(frame.bytes[8..16],handle.to_le_bytes());
                assert_eq!(frame.bytes[16..],[0;8]);
            }
        }
    }
}
""")
        self.assertEqual(source.count("node_handle("), 5)

    def test_shutdown(self):
        for real in [False, True]:
            with self.subTest(real=real):
                self.shutdown(real)

    def shutdown(self, real):
        s, _ = fixture()
        types = s[s.index("use std::{"):s.index("struct Frame")] + s[s.index("#[derive(Default)]"):s.index("/// Read and rewrite")]
        methods = s[s.index("impl Bridge {"):s.index("    fn table(")]
        methods = methods.replace("std::thread::", "injected::").replace("UnixStream::pair()", "stop_pair()")
        launcher = r"""
mod injected{
    use super::*;
    pub struct Scope;
    pub fn scope(f:impl FnOnce(&Scope)){f(&Scope)}
    impl Scope{
        pub fn spawn(&self,_:impl FnOnce()){
            if SPAWN.fetch_add(1,Relaxed)==1 {panic!("spawn failed")}
        }
    }
    pub struct Builder;
    impl Builder {
        pub fn new()->Self{Self}
        pub fn spawn_scoped(&self,_:&Scope,_:impl FnOnce())->io::Result<()>{
            if SPAWN.fetch_add(1,Relaxed)==1 {Err(ErrorKind::Other.into())}else{Ok(())}
        }
    }
}
"""
        worker = """    fn start(&self,_:i64,_:&UnixStream)->io::Result<()>{unreachable!()}
"""
        if real:
            launcher = r"""
mod injected{
    use super::*;
    pub use std::thread::scope;
    static READY:std::sync::Barrier=std::sync::Barrier::new(2);
    pub fn ready(){READY.wait();}
    pub struct Builder;
    impl Builder{
        pub fn new()->Self{Self}
        pub fn spawn_scoped<'a,'b:'a>(&self,s:&'a std::thread::Scope<'a,'b>,f:impl FnOnce()+Send+'a)->io::Result<()>{
            if SPAWN.fetch_add(1,Relaxed)==1 {ready();return Err(ErrorKind::Other.into())}
            s.spawn(f);Ok(())
        }
    }
}
"""
            worker = r"""
    fn start(&self,_:i64,mut s:&UnixStream)->io::Result<()>{
        s.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        injected::ready();
        assert_eq!(s.read(&mut [0]).unwrap(),0);assert_eq!(EXIT.load(Relaxed),0);Ok(())
    }
"""
        pilot(host() + FRESH_COUNTER + types + r"""
static ENTER:AtomicUsize=AtomicUsize::new(0);
static EXIT:AtomicUsize=AtomicUsize::new(0);
static SPAWN:AtomicUsize=AtomicUsize::new(0);
static STOP_FAIL:AtomicBool=AtomicBool::new(true);
fn stop_pair()->io::Result<(UnixStream,UnixStream)>{
    if STOP_FAIL.swap(false,Relaxed){Err(ErrorKind::Other.into())}else{UnixStream::pair()}
}
struct Domain;
impl Domain {
    fn transport_looper_entered(&self)->io::Result<()>{ENTER.fetch_add(1,Relaxed);Ok(())}
    fn disconnect(&self){EXIT.fetch_add(1,Relaxed);}
}
""" + launcher + r"""
macro_rules! eprintln {($($tt:tt)*) => {panic!("broken diagnostic")}}
macro_rules! writeln {($($tt:tt)*) => {Err::<(),_>(io::Error::from(ErrorKind::BrokenPipe))}}
""" + methods + r"""
""" + worker + r"""
    fn answer(&self,_:i64,_:&UnixStream)->io::Result<()>{unreachable!()}
    fn notices(&self)->io::Result<()>{panic!("must abort startup")}
}
fn main(){
    let pairs=|| (0..7).map(|_|UnixStream::pair().unwrap()).unzip::<_,_,Vec<_>,Vec<_>>();
    assert!(Bridge::new(Domain,None,pairs().0,true).is_err());
    let (s,peers)=pairs();let b=Bridge::new(Domain,None,s,true).unwrap();
    let outcome=std::panic::catch_unwind(||b.run());
    assert!(outcome.is_ok());assert_eq!(SPAWN.load(Relaxed),2);
    assert_eq!(ENTER.load(Relaxed),1);assert_eq!(EXIT.load(Relaxed),1);
    assert!(b.ended.load(Relaxed));b.close();
    for mut peer in peers.iter().chain([&b.stop.1]){
        peer.set_nonblocking(true).unwrap();assert_eq!(peer.read(&mut [0]).unwrap(),0);
    }
}
""")
    # Diagnostics are not part of the Binder transaction.
    def test_refusals(self):
        s, body = fixture()
        methods = s[s.index("    fn forward("):s.index("    fn reply(")] + s[s.index("    fn deliver("):s.index("#[cfg(test)]")]
        pilot(body + r"""
const MAX_PARCEL:usize=256*1024;
const MAX_OFFSETS:usize=64;
const STATUS_CODE:u32=8;
const ONE_WAY:u32=1;
const FAILED_TRANSACTION:i32=-99;
mod unix_rights{
    use super::*;
    pub fn send_marked_file(_:std::os::fd::BorrowedFd<'_>,_:&File)->io::Result<()>{unreachable!()}
    pub fn receive_marked_descriptor(_:std::os::fd::BorrowedFd<'_>)->io::Result<File>{unreachable!()}
}
static FREED:AtomicUsize=AtomicUsize::new(0);
static ANSWERS:AtomicUsize=AtomicUsize::new(0);
struct Domain;
impl Domain{
    fn free_buffer(&self,slot:u32)->io::Result<()>{
        assert_eq!(slot,7);FREED.fetch_add(1,Relaxed);Ok(())
    }
    fn uid(&self)->u32{77}
}
fn present(_:&mut[u8],_:u32){}
struct Parcel {bytes:Vec<u8>}
struct ReceivedParcel{binder:u64,code:u32,flags:u32,reply:bool,parcel:Parcel}
fn item(reply:bool)->ReceivedParcel{
    ReceivedParcel{binder:ROOT_NODE,code:5,flags:0,reply,parcel:Parcel{bytes:vec![1,2]}}
}
enum Delivery{Parcel(ReceivedParcel),DeadReply,Other}
macro_rules! eprintln {($($tt:tt)*) => {panic!("broken diagnostic")}}
macro_rules! writeln {($($tt:tt)*) => {Err::<(),_>(io::Error::from(ErrorKind::BrokenPipe))}}
impl Bridge{
    fn next(&self,_:i64,_:u32)->io::Result<Delivery>{Ok(Delivery::Parcel(item(true)))}
    fn outgoing(&self,_:Frame,_:&mut Parcel)->io::Result<Frame>{Err(ErrorKind::PermissionDenied.into())}
    fn submit(&self,_:i64,_:bool,f:Frame)->io::Result<()>{
        if f.flags==ONE_WAY{Err(ErrorKind::PermissionDenied.into())}else{Ok(())}
    }
    fn reply(&self,_:i64,f:Frame)->io::Result<()>{
        assert_eq!(f.bytes,FAILED_TRANSACTION.to_le_bytes());ANSWERS.fetch_add(1,Relaxed);Ok(())
    }
""" + methods + r"""
fn main(){
    let b=Bridge{domain:Domain,root:None,streams:vec![],table:Mutex::default(),
                 control:Mutex::default(),ended:AtomicBool::new(false),stop:UnixStream::pair().unwrap()};
    let (s,peer)=UnixStream::pair().unwrap();peer.set_nonblocking(true).unwrap();
    b.forward(4,&s,5,2,Some(item(false))).unwrap();
    assert_eq!(ANSWERS.load(Relaxed),1);
    let mut call=Frame::plain(CALL,0,0);call.flags=ONE_WAY;
    b.deliver(4,&s,5,2,call).unwrap();assert_eq!(Frame::read(&peer).unwrap().kind,TAKEN);
    b.deliver(4,&s,5,2,Frame::plain(CALL,0,0)).unwrap();
    assert_eq!(Frame::read(&peer).unwrap().bytes,FAILED_TRANSACTION.to_le_bytes());
    assert_eq!(FREED.load(Relaxed),2);
}
""")
