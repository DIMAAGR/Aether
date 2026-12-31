"""AET-241. Isolated operation counts, fake addresses, no guest execution."""
import unittest

from .allocations import FRESH_COUNTER
from .linux_memory import LINUX, method
from .selecao import function, pilot


def src(name):
    return (LINUX / (name + ".rs")).read_text().replace("pub(in crate::subsystems::linux) ", "").replace("pub(super) ", "")


BASE = FRESH_COUNTER + r"""
use std::sync::Mutex;
#[derive(Debug,PartialEq)]
struct Pending(&'static str);
const EINVAL:i64=22;
const EFAULT:i64=14;
const EBADF:i64=9;
static SPACE:Mutex<Space>=Mutex::new(Space);
static MEMORY:Mutex<[u8;128]>=Mutex::new([0;128]);
static FAIL:AtomicUsize=AtomicUsize::new(0);
struct Space;
impl Space{
    fn accessible(&self,a:usize,n:usize,_:bool)->Result<bool,Pending>{
        assert!(SPACE.try_lock().is_err());
        Ok(a!=0 && a.checked_add(n).is_some_and(|b|b<=128))
    }
}
mod copy{
    use super::*;
    pub fn read(a:usize,b:&mut [u8])->bool{
        assert!(SPACE.try_lock().is_err());
        if FAIL.load(Relaxed)==a{return false}
        b.copy_from_slice(&MEMORY.lock().unwrap()[a..a+b.len()]);true
    }
    pub unsafe fn write(a:usize,b:&[u8])->bool{
        assert!(SPACE.try_lock().is_err());
        if FAIL.load(Relaxed)==a{return false}
        MEMORY.lock().unwrap()[a..a+b.len()].copy_from_slice(b);true
    }
}
"""


class LinuxCalls(unittest.TestCase):
    def test_time(self):
        pilot(BASE + function(src("clock"),"gettimeofday") + r"""
static CLOCK:AtomicUsize=AtomicUsize::new(0);
mod process{
    use super::*;
    pub enum Clock{Realtime}
    pub fn clock_time(_:Clock)->Result<(i64,i64),()>{
        assert!(SPACE.try_lock().is_ok());
        CLOCK.fetch_add(1,Relaxed);
        if FAIL.load(Relaxed)==99{Err(())}else{Ok((17,123456789))}
    }
}
fn main(){
    let run=|a,z|gettimeofday([a,z,0,0,0,0]);
    assert_eq!(run(0,0),Ok(0));
    assert_eq!(run(0,8),Ok(0));assert_eq!(CLOCK.load(Relaxed),0);
    FRESH.store(0,Relaxed);assert_eq!(run(8,8),Ok(0));let cost=FRESH.load(Relaxed);
    assert_eq!(&MEMORY.lock().unwrap()[8..16],&[0;8]);
    assert_eq!(&MEMORY.lock().unwrap()[16..24],&123456i64.to_le_bytes());
    FAIL.store(32,Relaxed);assert_eq!(run(8,32),Ok(-14));
    assert_eq!(&MEMORY.lock().unwrap()[8..16],&17i64.to_le_bytes());
    assert_eq!(run(120,8),Ok(-14));
    assert_eq!(&MEMORY.lock().unwrap()[8..16],&17i64.to_le_bytes());
    FAIL.store(99,Relaxed);assert!(run(120,8).is_err());assert_eq!(CLOCK.load(Relaxed),4);
    assert_eq!(cost,0);
}
""")

    def test_stream(self):
        from .constant_modules import UNIT_CONTRACT
        from .iovec import abi
        from .linux_words import WORDS
        s=src("streams")
        body=s[s.index("const MAX_IOVECS:"):s.index("/// `readv`")].replace("fn write(", "pub(super) fn write(")
        pilot(BASE + "mod core {" + UNIT_CONTRACT + "}\n" + WORDS + abi() + r"""
use std::io::{self,IoSlice,Write};
mod descriptors{#[derive(PartialEq)] pub enum CharacterDevice{Null}}
static FILES:Mutex<Table>=Mutex::new(Table);
struct Table;
struct Sink;
fn unlocked(){
    assert!(SPACE.try_lock().is_ok()&&FILES.try_lock().is_ok());
}
impl Table{
    fn unix_stream(&self,fd:i32)->Option<Sink>{(fd==3).then_some(Sink)}
    fn log_socket(&self,fd:i32)->Option<Sink>{(fd==4).then_some(Sink)}
    fn character_device(&self,fd:i32)->Option<descriptors::CharacterDevice>{(fd==5).then_some(descriptors::CharacterDevice::Null)}
    fn fcntl(&self,_:i32,_:i32)->Result<i64,Pending>{Ok(1)}
    fn is_stream(&self,fd:i32)->bool{fd==1}
    fn resolve_io(&self,fd:i32)->Option<&'static Sink>{(fd==1).then_some(&Sink)}
}
mod scan_io{pub fn sample(_:i32,_:&[u8]){super::unlocked()}}
impl Sink{
    fn is_property_service(&self)->bool{true}
    fn send_property(&self,b:&[u8])->io::Result<usize>{unlocked();assert_eq!(b,b"abc");Ok(b.len())}
    fn send(&self,b:&[u8]){unlocked();assert_eq!(b,b"abc")}
}
impl Write for &Sink{
    fn flush(&mut self)->io::Result<()>{Ok(())}
    fn write(&mut self,b:&[u8])->io::Result<usize>{
        unlocked();assert_eq!(b,b"abc");
        if FAIL.load(Relaxed)==99{Err(io::ErrorKind::Interrupted.into())}else{Ok(b.len())}
    }
    fn write_vectored(&mut self,parts:&[IoSlice])->io::Result<usize>{
        unlocked();
        assert_eq!(parts.len(),3);assert_eq!(&*parts[0],b"a");assert!(parts[1].is_empty());assert_eq!(&*parts[2],b"bc");
        Ok(2)
    }
}
mod streams{
    use super::*;
""" + body + r"""
}
fn main(){
    let run=|fd,a,n,v|streams::write([fd,a,n,0,0,0],v);
    {
        let mut m=MEMORY.lock().unwrap();
        m[8..11].copy_from_slice(b"abc");
        for (i,value) in [8u64,1,900,0,9,2].into_iter().enumerate(){
            m[32+8*i..40+8*i].copy_from_slice(&value.to_le_bytes());
        }
    }
    assert_eq!(run(0,8,1,false),Ok(-9));assert_eq!(run(0,8,1025,true),Ok(-22));
    assert_eq!(run(1,128,1,true),Ok(-14));assert_eq!(run(5,32,3,true),Ok(3));
    assert_eq!(run(3,8,513,false),Ok(-22));assert!(run(1,8,1048577,false).is_err());
    FAIL.store(9,Relaxed);assert_eq!(run(1,32,3,true),Ok(-14));
    FAIL.store(99,Relaxed);assert_eq!(run(1,8,3,false),Ok(-4));FAIL.store(0,Relaxed);
    let mut costs=[0;5];
    for (i,(fd,a,v,n)) in [(1,8,false,3),(3,8,false,3),(4,32,true,3),(3,32,true,3),(1,32,true,2)].into_iter().enumerate(){
        FRESH.store(0,Relaxed);assert_eq!(run(fd,a,3,v),Ok(n));costs[i]=FRESH.load(Relaxed);
    }
    assert_eq!(costs,[1,1,3,3,3]);
}
""")

    def test_requeue(self):
        s=src("threads/futex")
        body=s[s.index("struct Waiter {"):s.index("fn futex(")]
        body=body.replace("queues.retain(|(key, waiter)| {","queues.retain(|(key, waiter)| {visit();")
        body=body.replace("queue.retain(|(at, waiter)| {","queue.retain(|(at, waiter)| {visit();")
        pilot(BASE + body + r"""
use std::{collections::VecDeque,sync::{Arc,Condvar}};
type Queue=VecDeque<(usize,Arc<Waiter>)>;
static Q:Mutex<Queue>=Mutex::new(VecDeque::new());
static WAITERS:Monitor=Monitor;
static LOCKS:AtomicUsize=AtomicUsize::new(0);
static VISITS:AtomicUsize=AtomicUsize::new(0);
static CHECKS:AtomicUsize=AtomicUsize::new(0);
struct Monitor;
impl Monitor{
    fn lock(&self)->std::sync::LockResult<std::sync::MutexGuard<'_,Queue>>{
        assert!(SPACE.try_lock().is_err());LOCKS.fetch_add(1,Relaxed);Q.lock()
    }
}
impl Space{
    fn atomic_word(&self,k:usize,_:bool)->Result<bool,Pending>{
        assert!(Q.try_lock().is_ok());CHECKS.fetch_add(1,Relaxed);Ok(k<64)
    }
    fn private_file_word(&self,_:usize)->Result<bool,Pending>{Ok(false)}
}
fn visit(){assert!(SPACE.try_lock().is_err()&&Q.try_lock().is_err());VISITS.fetch_add(1,Relaxed);}
fn main(){
    assert_eq!(requeue(1,8,0,0),Ok(-22));assert_eq!(requeue(4,8,0,-1),Ok(-22));
    assert_eq!(requeue(4,64,0,0),Ok(-14));assert_eq!(LOCKS.load(Relaxed),0);
    let mut visits=[0;4];
    for dest in [4,8]{
        for (i,(wake,moves)) in [(0,0),(0,1),(1,0),(1,1)].into_iter().enumerate(){
            let owners:[Arc<Waiter>;4]=std::array::from_fn(|_|Arc::new(Waiter{ready:Mutex::new(false),signal:Condvar::new()}));
            *Q.lock().unwrap()=[4,8,4,4].into_iter().zip(owners.iter().cloned()).collect();
            VISITS.store(0,Relaxed);CHECKS.store(0,Relaxed);LOCKS.store(0,Relaxed);
            assert_eq!(requeue(4,dest,wake,moves),Ok((wake+moves) as i64));
            assert_eq!((CHECKS.load(Relaxed),LOCKS.load(Relaxed)),(2,1));
            visits[i]=VISITS.load(Relaxed);
            let q=Q.lock().unwrap();
            let order:Vec<_>=q.iter().map(|(k,w)|(*k,owners.iter().position(|o|Arc::ptr_eq(o,w)).unwrap())).collect();
            let expected=match i{
                0=>vec![(4,0),(8,1),(4,2),(4,3)],
                1=>vec![(8,1),(4,2),(4,3),(dest,0)],
                2=>vec![(8,1),(4,2),(4,3)],
                _=>vec![(8,1),(4,3),(dest,2)]
            };
            assert_eq!(order,expected);
            for (j,w) in owners.iter().enumerate(){assert_eq!(*w.ready.lock().unwrap(),j==0&&wake==1);}
        }
    }
    assert_eq!(visits,[0,4,4,7]);
}
""")

    def test_owner(self):
        s=src("descriptors/package_state")
        body=s[s.index("const PACKAGE_INFO_GID:"):s.index("impl Descriptors {")]
        body+="impl Descriptors{"+method(s,"chown_private")+"}"
        pilot(BASE + body + r"""
use std::collections::BTreeMap;
const O_PATH:u32=8;const SYSTEM_UID:u32=1000;
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
struct Resource{observed_inode:u64,owner:Option<(u32,u32)>}
impl Resource{fn private_regular(&self)->bool{true}}
struct Exports(Option<Resource>);
impl Exports{
    fn get(&self,key:&[u8])->Option<&Resource>{assert_eq!(key,LIST);LOOKUPS.fetch_add(1,Relaxed);self.0.as_ref()}
    fn get_mut(&mut self,key:&[u8])->Option<&mut Resource>{assert_eq!(key,LIST);LOOKUPS.fetch_add(1,Relaxed);self.0.as_mut()}
}
enum Content{File(Resource),Other}
struct D{name:Vec<u8>,status_flags:u32,content:Content}
struct Descriptors{exports:Exports,opened:BTreeMap<i32,D>,volume:Option<i64>}
impl Descriptors{fn volume_set_open_owner(&self,_:i32,_:u32,_:u32)->Option<i64>{self.volume}}
fn main(){
    let file=|key|Resource{observed_inode:key,owner:None};
    let mut t=Descriptors{exports:Exports(Some(file(1))),opened:BTreeMap::new(),volume:Some(-7)};
    for i in 1..=3{t.opened.insert(i,D{name:LIST.to_vec(),status_flags:0,content:Content::File(file(if i==3{2}else{1}))});}
    assert_eq!(t.chown_private(0,1000,1032),Ok(-9));
    t.opened.get_mut(&1).unwrap().status_flags=8;
    assert_eq!(t.chown_private(1,1000,1032),Ok(-9));
    t.opened.get_mut(&1).unwrap().status_flags=0;
    assert_eq!(t.chown_private(1,1000,1032),Ok(-7));t.volume=None;
    assert_eq!(LOOKUPS.load(Relaxed),0);
    for (fd,u,g) in [(3,1000,1032),(1,0,1000),(1,1000,2)]{
        assert_eq!(t.chown_private(fd,u,g),Ok(-1));
    }
    assert_eq!(t.chown_private(1,UNCHANGED,UNCHANGED),Ok(0));
    assert!(t.exports.0.as_ref().unwrap().owner.is_none());
    LOOKUPS.store(0,Relaxed);FRESH.store(0,Relaxed);
    assert_eq!(t.chown_private(1,1000,1032),Ok(0));
    let work=(LOOKUPS.load(Relaxed),FRESH.load(Relaxed));
    assert_eq!(t.exports.0.as_ref().unwrap().owner,Some((1000,1032)));
    for (fd,d) in &t.opened{
        let Content::File(f)=&d.content else{panic!()};
        assert_eq!(f.owner,(*fd!=3).then_some((1000,1032)));
    }
    t.exports.0=None;assert_eq!(t.chown_private(1,1000,1032),Ok(-1));
    assert_eq!(work,(1,0));
}
""")

    def test_line(self):
        s=src("logger")
        body=s[s.index("const HEADER:"):s.index("#[derive(Clone)]")]+function(s,"format")+function(s,"month_and_day")
        counter=FRESH_COUNTER.replace("unsafe { System.realloc", "GROW.fetch_add(1,Relaxed); unsafe { System.realloc")
        pilot(counter + "use std::io::Write;\n" + body + r"""
static GROW:AtomicUsize=AtomicUsize::new(0);
fn main(){
    let mut v=vec![0;HEADER];v[1]=4;
    v.extend_from_slice(b"\x04ok\0\xffx\n\0ignored");
    assert_eq!(format(&v,7,-1).unwrap(),b"12-31 23:59:59.000     7     4 I ok      : \xffx\n");
    v[HEADER+1]=255;
    assert!(String::from_utf8_lossy(&format(&v,7,0).unwrap()).contains("�k      : "));
    v[0]=2;assert!(format(&v,7,0).is_none());v[0]=0;
    v.truncate(HEADER+2);assert!(format(&v,7,0).is_none());assert!(format(&v[..2],7,0).is_none());
    v[1..3].fill(255);v[7..11].fill(255);v.truncate(HEADER);
    v.extend_from_slice(b"\xffabcdefgh\0");v.resize(HEADER+MAX_PAYLOAD,b'z');
    GROW.store(0,Relaxed);FRESH.store(0,Relaxed);
    let line=format(&v,i32::MIN,0).unwrap();let costs=(FRESH.load(Relaxed),GROW.load(Relaxed));
    let mut want=b"01-01 00:00:00.4294 -2147483648 65535 F abcdefgh: ".to_vec();
    want.extend_from_slice(&v[HEADER+10..]);want.push(10);assert_eq!(line,want);
    v.push(0);assert!(format(&v,7,0).is_none());assert_eq!(costs,(1,0));
}
""")

    def test_peer(self):
        body=function(src("sockets/options"),"get_option")
        default=next(line for line in src("sockets/mod").splitlines() if line.startswith("const DEFAULT_SOCKET_BUFFER:"))
        pilot(BASE + default + "\n" + body + r"""
const SOL_SOCKET:u64=1;const SO_DOMAIN:u64=39;const SO_TYPE:u64=3;const SO_ERROR:u64=4;
const SO_LINGER:u64=13;const SO_SNDBUF:u64=7;const SO_RCVBUF:u64=8;const SOCK_STREAM:u64=1;const AF_UNIX:u64=1;
static FILES:Mutex<Table>=Mutex::new(Table);
struct Table;
impl Table{fn guest_uid(&self)->u32{10009}}
enum Route{Inet((inet::Socket,bool)),Packets((packets::Socket,())),Stream((),bool)}
fn route(_:&Table,fd:i32)->Result<Route,i64>{match fd{3=>Ok(Route::Inet((inet::Socket,true))),7=>Ok(Route::Stream((),true)),_=>Err(-9)}}
fn app_network_of(_:&Table)->Option<()>{(FAIL.load(Relaxed)!=98).then_some(())}
mod process{pub fn pid()->i32{456}}
mod packets{
    pub const SOCK_SEQPACKET:u64=5;
    pub struct Socket;
    impl Socket{pub fn buffer(&self,_:bool)->Option<i32>{None}}
}
fn read_guest(s:&Space,a:usize,b:&mut [u8])->Result<bool,Pending>{Ok(s.accessible(a,b.len(),false)?&&copy::read(a,b))}
fn write_guest(s:&Space,a:usize,b:&[u8])->Result<bool,Pending>{
    assert!(FILES.try_lock().is_ok());
    Ok(s.accessible(a,b.len(),true)?&&unsafe{copy::write(a,b)})
}
mod inet{
    use super::*;
    pub struct Socket;
    pub fn get_option(_:&Socket,_:[u64;6])->Result<i64,Pending>{Ok(19)}
""" + "pub(super) " + function(src("sockets/inet/mod"),"write_sized") + r"""
}
fn main(){
    let run=|fd,a,n:i32|{
        MEMORY.lock().unwrap()[16..20].copy_from_slice(&n.to_le_bytes());
        get_option([fd,1,17,a,16,0])
    };
    assert_eq!(run(3,20,4),Ok(19));assert_eq!(run(4,20,4),Ok(-92));
    FAIL.store(98,Relaxed);assert!(run(7,20,4).is_err());FAIL.store(0,Relaxed);
    assert_eq!(run(7,20,-1),Ok(-22));assert_eq!(run(7,127,3),Ok(-14));
    assert_eq!(&MEMORY.lock().unwrap()[16..20],&3i32.to_le_bytes());
    assert_eq!(run(7,16,3),Ok(0));
    assert_eq!(&MEMORY.lock().unwrap()[16..20],&12i32.to_le_bytes());
    FRESH.store(0,Relaxed);assert_eq!(run(7,20,16),Ok(0));let cost=FRESH.load(Relaxed);
    let expected=[456i32,10009,10009].map(i32::to_le_bytes).concat();
    assert_eq!(&MEMORY.lock().unwrap()[20..32],&expected);
    assert_eq!(cost,0);
}
""")
