"""Exercise the Linux socket consumers without opening any endpoint."""
import unittest
from textwrap import dedent

from .constant_modules import UNIT_CONTRACT
from .linux_words import WORDS, socket_reader
from .selecao import ROOT, function, pilot

DIR = ROOT / "src/subsystems/linux/sockets"


def instrument():
    from .iovec import abi
    sockets = (DIR / "mod.rs").read_text()
    inet = (DIR / "inet/mod.rs").read_text()
    msg = (DIR / "inet/messages.rs").read_text()
    opts = (DIR / "inet/options.rs").read_text()
    # Keep the ABI and Linux netlink queue, replace just guest/host boundaries.
    constants = sockets[sockets.index("const SOCK_RAW"):sockets.index("/// What a call on a socket acts on")]
    queue = dedent(inet[inet.index("    fn netlink("):inet.index("\n}\n\n/// Whether")])
    setter = opts[opts.index("pub(in crate::subsystems::linux::sockets) fn set_option"):].replace(
        "pub(in crate::subsystems::linux::sockets) fn set_option(", "fn set_option_on(") + """
fn set_option(args: [u64; 6]) -> Option<Result<i64, Pending>> {
    let (socket, _) = find(args[0])?;
    Some(set_option_on(&socket, args))
}
"""
    if "const ADDRESS_SIZE:" in inet:
        constants += next(line for line in inet.splitlines() if line.startswith("const ADDRESS_SIZE:"))
    constants += abi() + "\nuse iovec::{IOVEC_SIZE, MAX_IOVECS};\n"
    return ("mod core {" + UNIT_CONTRACT + "}\n" + constants + msg[msg.index("const MSG_MORE"):msg.index("/// `read`")]
            + WORDS + socket_reader(sockets) + "\n" + function(inet, "address_bytes")
            + opts[opts.index("const ENOPROTOOPT"):opts.index("/// The host side")]
            + function(opts, "known") + setter
            + "".join(function(msg, n) for n in ("allowed", "destination", "buffer_of", "message_of"))
            + STUB + "impl Socket {\n" + queue + "\n}\n")


STUB = r"""
use std::{collections::{VecDeque,BTreeMap}, time::Duration, sync::{Mutex,Arc,
    atomic::{AtomicUsize,Ordering::Relaxed}}, alloc::{System,GlobalAlloc,Layout}};
const EINVAL:i64=22; const EFAULT:i64=14; const EISCONN:i64=106; const ENETDOWN:i64=100;
const EAGAIN:i64=11; const EOPNOTSUPP:i64=95; const EPERM:i64=1;
const IPPROTO_TCP:u64=6;
type Pending=();
static ALLOC:AtomicUsize=AtomicUsize::new(0);
struct Meter;
// SAFETY: forward each layout and its unchanged pointer to System.
// Only an atomic increment before allocation. No reentrant logging.
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {
        ALLOC.fetch_add(1,Relaxed);
        unsafe {System.alloc(l)}
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout) {unsafe {System.dealloc(p,l)}}
}
#[global_allocator] static M:Meter=Meter;
struct Space;
static SPACE:Mutex<Space>=Mutex::new(Space);
static DATA:Mutex<[u8;4096]>=Mutex::new([0;4096]);
static TABLE:AtomicUsize=AtomicUsize::new(0);
static SENT:AtomicUsize=AtomicUsize::new(0);
static SHORT:AtomicUsize=AtomicUsize::new(usize::MAX);
static FAULT:AtomicUsize=AtomicUsize::new(usize::MAX);
const BASE:usize=8192;
impl Space {
    fn accessible(&self,at:usize,n:usize,write:bool)->Result<bool,()> {
        assert!(write);
        Ok(at.saturating_add(n)<=4096)
    }
}
fn read_guest(_: &Space,at:usize,out:&mut [u8])->Result<bool,()> {
    if out.is_empty() { return Ok(true); }
    if at==5000 {return Err(());}
    if at==FAULT.load(Relaxed){return Ok(false);}
    if at==128 {TABLE.fetch_add(1,Relaxed);}
    if at>=BASE {out.fill(((at-BASE)/PART+1) as u8);return Ok(true);}
    let data=DATA.lock().unwrap();
    let Some(bytes)=data.get(at..at.saturating_add(out.len())) else{return Ok(false)};
    out.copy_from_slice(bytes);Ok(true)
}
fn write_guest(_: &Space,at:usize,src:&[u8])->Result<bool,()> {
    if src.is_empty(){return Ok(true);}
    let mut data=DATA.lock().unwrap();
    let Some(bytes)=data.get_mut(at..at.saturating_add(src.len())) else{return Ok(false)};
    bytes.copy_from_slice(src);Ok(true)
}
fn write_sized(_:u64,_:u64,_:&[u8])->Result<i64,()>{unreachable!()}
fn source(_: &Socket)->Vec<u8>{unreachable!()}
mod netlink {
    pub const FAMILY:u64=16;
    pub fn answer(_: &[u8],_:impl FnOnce()->Vec<()>)->Result<Vec<Vec<u8>>,i64>{unreachable!()}
}
struct Network;
impl Network {fn addresses(&self)->Vec<()>{unreachable!()}}
fn network()->Option<Network>{None}
struct Host;
impl Host {fn as_fd(&self){}}
fn setting(_:(u64,u64))->Option<()> {None}
mod inet {pub fn set_option(_:(),_:(),_:i32){}}
#[derive(Default)]
struct State {
    answers:VecDeque<Vec<u8>>,host:Option<Host>,peer:Option<u8>,connected:bool,
    options:BTreeMap<(u64,u64),i32>,send_timeout:Option<Duration>,receive_timeout:Option<Duration>
}
struct Socket { family:u64, stream:bool, inner:Mutex<State> }
type Found=(Arc<Socket>,bool);
fn socket(family:u64,stream:bool)->Found {
    (Arc::new(Socket{family,stream,inner:Mutex::default()}),true)
}
static CURRENT:Mutex<Option<Found>>=Mutex::new(None);
fn find(_:u64)->Option<Found>{CURRENT.lock().unwrap().clone()}
impl Socket {
    fn state(&self)->std::sync::MutexGuard<'_,State>{self.inner.lock().unwrap()}
    fn parse(&self,b:&[u8])->Result<Option<u8>,i64>{
        assert!(SPACE.try_lock().is_ok());
        Ok(b.first().copied())
    }
    fn open(&self,_:&Network,_:u8)->Result<Host,i64>{unreachable!()}
    fn adopt(&self,_:&mut State,_:Host,_:u8){unreachable!()}
    fn transfer(&self,b:&mut [u8],flags:u64,_:bool,write:bool)->i64 {
        assert!(SPACE.try_lock().is_ok());
        if self.family==netlink::FAMILY {return self.netlink(b,flags,write);}
        if write {
            let pos=SENT.load(Relaxed);
            assert!(b.iter().all(|&x|x==(pos/PART+1) as u8));
            let n=b.len().min(SHORT.load(Relaxed));
            SENT.fetch_add(n,Relaxed);n as i64
        } else {
            for (i,x) in b.iter_mut().enumerate(){*x=(i+1) as u8;}
            b.len() as i64
        }
    }
}
fn header(count:usize) {
    let mut data=DATA.lock().unwrap();
    data.fill(0);
    data[16..24].copy_from_slice(&128u64.to_le_bytes());
    data[24..32].copy_from_slice(&count.to_le_bytes());
    TABLE.store(0,Relaxed);
}
fn entry(i:usize,base:usize,len:usize) {
    let mut data=DATA.lock().unwrap();
    let at=128+16*i;
    data[at..at+8].copy_from_slice(&base.to_le_bytes());
    data[at+8..at+16].copy_from_slice(&len.to_le_bytes());
}
"""


class LinuxInet(unittest.TestCase):
    def test_netlink_prefix(self):
        pilot(instrument() + r"""
fn main() {
    let s=socket(netlink::FAMILY,false);
    s.0.state().answers.push_back(vec![1,2,3,4]);
    assert_eq!(buffer_of(&s,[0,0,MSG_TRUNC|MSG_PEEK,0,0],false),Ok(4));
    assert_eq!(buffer_of(&s,[0,0,MSG_TRUNC,0,0],false),Ok(4));
    for cap in [0usize,2,4,6] {
        for flags in [0,MSG_TRUNC] {
            s.0.state().answers.push_back(vec![1,2,3,4]);
            let n=cap.min(4);
            let report=if flags==0 {n as i64} else {4};
            header(2);entry(0,600,cap/2);entry(1,600+cap/2,cap-cap/2);
            DATA.lock().unwrap()[600..608].fill(77);
            assert_eq!(message_of(&s,0,flags|MSG_PEEK,true),Ok(report));
            {
                let data=DATA.lock().unwrap();
                assert_eq!(data[600..600+n],[1,2,3,4][..n]);
                assert!(data[600+n..608].iter().all(|&v|v==77));
                assert_eq!(&data[48..52],&(if cap<4 {32u32} else {0}).to_le_bytes());
            }
            DATA.lock().unwrap()[600..608].fill(77);
            let args=[600,cap as u64,flags,0,0];
            assert_eq!(buffer_of(&s,args,false),Ok(report));
            let data=DATA.lock().unwrap();
            assert_eq!(data[600..600+n],[1,2,3,4][..n]);
            assert!(data[600+n..608].iter().all(|&v|v==77));
            drop(data);
            assert_eq!(buffer_of(&s,args,false),Ok(-EAGAIN));
        }
    }
    let ip=socket(2,false);
    header(1);entry(0,600,3);
    assert_eq!(message_of(&ip,0,MSG_TRUNC,true),Ok(3));
    assert_eq!(&DATA.lock().unwrap()[48..52],&[0;4]);
}
""")

    def test_stream_parts(self):
        pilot(instrument() + r"""
fn main() {
    let d=socket(2,false);
    let s=socket(2,true);
    let len=2*PART as u64+7;
    let mut args=[BASE as u64,len,0,0,0];
    assert_eq!(buffer_of(&s,[BASE as u64,1,0,0,0],true),Ok(1));
    SENT.store(0,Relaxed);
    ALLOC.store(0,Relaxed);
    assert_eq!(buffer_of(&s,args,true),Ok(len as i64));
    assert_eq!(SENT.swap(0,Relaxed),len as usize);
    let stream=ALLOC.swap(0,Relaxed);
    assert_eq!(buffer_of(&d,args,true),Ok(-90));
    let oversized=ALLOC.swap(0,Relaxed);
    SHORT.store(9,Relaxed);
    assert_eq!(buffer_of(&s,args,true),Ok(9));
    assert_eq!(SENT.swap(0,Relaxed),9);
    SHORT.store(usize::MAX,Relaxed);FAULT.store(BASE+PART,Relaxed);
    assert_eq!(buffer_of(&s,args,true),Ok(PART as i64));
    assert_eq!(SENT.swap(0,Relaxed),PART);
    FAULT.store(BASE,Relaxed);
    assert_eq!(buffer_of(&s,args,true),Ok(-EFAULT));
    args[3]=5000;args[4]=4;
    assert_eq!(buffer_of(&d,args,true),Err(()));
    args[2]=MSG_PEEK;
    assert_eq!(buffer_of(&d,args,true),Ok(-EOPNOTSUPP));
    assert_eq!((stream,oversized),(1,0));
}
""")

    def test_address_scratch(self):
        pilot(instrument() + r"""
fn main(){
    let d=socket(2,false);
    *CURRENT.lock().unwrap()=Some(d.clone());
    DATA.lock().unwrap()[850]=240;
    // Initialize the same mutexes before counting, including SPACE and State.
    assert_eq!(buffer_of(&d,[0,0,0,850,1],true),Ok(-ENETDOWN));
    ALLOC.store(0,Relaxed);
    for (len,err) in [(0,-EAFNOSUPPORT),(128,-ENETDOWN),(129,-EINVAL)] {
        assert_eq!(buffer_of(&d,[0,0,0,850,len],true),Ok(err));
    }
    assert_eq!(buffer_of(&d,[0,0,0,4999,2],true),Ok(-EFAULT));
    assert_eq!(buffer_of(&d,[0,0,0,5000,2],true),Err(()));
    let address=ALLOC.swap(0,Relaxed);
    let s=socket(2,true);
    assert_eq!(buffer_of(&s,[0,0,0,4999,2],true),Ok(0));
    assert_eq!(buffer_of(&s,[0,0,0,5000,2],true),Err(()));
    assert_eq!(set_option([0,0,1,850,1,0]),Some(Ok(0)));
    assert_eq!(d.0.state().options[&(0,1)],240);
    ALLOC.store(0,Relaxed);
    assert_eq!(set_option([0,0,1,850,1,0]),Some(Ok(0)));
    let byte=ALLOC.swap(0,Relaxed);
    assert_eq!(set_option([0,SOL_SOCKET,25,5000,4,0]),Some(Ok(-EPERM)));
    DATA.lock().unwrap()[888..896].copy_from_slice(&1000000u64.to_le_bytes());
    assert_eq!(set_option([0,SOL_SOCKET,20,880,16,0]),Some(Ok(-33)));
    assert_eq!((address,byte),(0,0));
}
""")

    def test_iovec_snapshot(self):
        pilot(instrument() + r"""
fn main() {
    let s=socket(2,true);
    header(0);
    assert_eq!(message_of(&s,0,0,true),Ok(0));
    header(2);entry(0,144,8);entry(1,650,2);
    ALLOC.store(0,Relaxed);
    assert_eq!(message_of(&s,0,0,true),Ok(10));
    let small=ALLOC.swap(0,Relaxed);
    assert_eq!(TABLE.load(Relaxed),1);
    assert_eq!(DATA.lock().unwrap()[650..652],[9,10]);
    header(17);
    for i in 0..17 {entry(i,BASE,1);}
    ALLOC.store(0,Relaxed);
    assert_eq!(message_of(&s,0,0,false),Ok(17));
    let large=ALLOC.swap(0,Relaxed);
    assert_eq!(TABLE.load(Relaxed),1);
    assert_eq!(SENT.swap(0,Relaxed),17);
    header(2);entry(0,BASE,usize::MAX);entry(1,5000,5);
    assert_eq!(message_of(&s,0,0,false),Ok(MAX_PAYLOAD as i64));
    header(MAX_IOVECS+1);
    assert_eq!(message_of(&s,0,0,false),Ok(-90));
    assert_eq!(TABLE.load(Relaxed),0);
    header(1);entry(0,4999,1);
    assert_eq!(message_of(&s,0,0,false),Ok(-EFAULT));
    assert_eq!(message_of(&s,4999,0,true),Ok(-EFAULT));
    assert_eq!(small,1);
    assert!(large<=3,"{large}");
}
""")
