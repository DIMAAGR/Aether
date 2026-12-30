"""Isolate the actual guest poll/select path. No kernel waits or real guest addresses."""
import unittest

from .allocations import FRESH_COUNTER
from .linux_words import WORDS
from .selecao import ROOT, pilot


def check(body):
    src = (ROOT / "src/subsystems/linux/fd_events.rs").read_text()
    constants = src[src.index("const POLLIN:"):src.index("pub(super) fn pipe(")]
    methods = src[src.index("struct Request {"):]
    # Observe iterations in poll only. select has its own fd-set accounting.
    end = methods.index("pub(super) fn select(")
    if "ready.iter()" not in methods[:end]:
        raise AssertionError("review poll traversal probe")
    methods = methods[:end].replace("ready.iter()", "visits(&ready)") + methods[end:]
    if FRESH_COUNTER.count("unsafe { System.realloc(") != 1:
        raise AssertionError("review allocation counter")
    allocator = FRESH_COUNTER.replace("unsafe { System.realloc(",
                                      "GROW.fetch_add(1, Relaxed); unsafe { System.realloc(")
    pilot(allocator + HARNESS + WORDS + "\nmod guest {\nuse super::*;\n" + constants + methods
          + "\n}\nuse guest::{poll,select};\nfn main(){\n" + body + "\n}")


HARNESS = r"""
use std::{io, sync::{Mutex, MutexGuard, atomic::{AtomicBool,AtomicU32}}, time::Duration};
const EFAULT:i64=14;
const EINVAL:i64=22;
const EBADF:i64=9;
#[derive(Debug,Eq,PartialEq)]
struct Pending(&'static str);

static GROW:AtomicUsize=AtomicUsize::new(0);
static VISITS:AtomicUsize=AtomicUsize::new(0);
fn visits(rows:&[u16])->impl Iterator<Item=&u16>{
    rows.iter().inspect(|_| { VISITS.fetch_add(1,Relaxed); })
}

static START:AtomicUsize=AtomicUsize::new(0);
static END:AtomicUsize=AtomicUsize::new(0);
struct Instant;
impl Instant {
    fn now()->Self{ START.fetch_add(1,Relaxed); Self }
    fn elapsed(&self)->Duration{ END.fetch_add(1,Relaxed); Duration::from_nanos(17) }
}
struct Lock<T>(Mutex<T>,AtomicUsize);
impl<T> Lock<T>{
    const fn new(value:T)->Self{Self(Mutex::new(value),AtomicUsize::new(0))}
    fn lock(&self)->std::sync::LockResult<MutexGuard<'_,T>>{
        self.1.fetch_add(1,Relaxed);
        self.0.try_lock().map_err(|_| panic!("unexpected nested lock"))
    }
    fn held(&self)->bool{self.0.try_lock().is_err()}
}
static SPACE:Lock<memory::AddressSpace>=Lock::new(memory::AddressSpace);
static FILES:Lock<Table>=Lock::new(Table);
const A:usize=64;
const T:usize=16;
static RAM:Mutex<[u8;9000]>=Mutex::new([0;9000]);
static DENY:AtomicUsize=AtomicUsize::new(0);
static FAIL:AtomicUsize=AtomicUsize::new(0);
mod memory {
    use super::*;
    pub struct AddressSpace;
    impl AddressSpace{
        pub fn accessible(&self,a:usize,n:usize,w:bool)->Result<bool,Pending>{
            assert!(SPACE.held() && !FILES.held());
            Ok(a>0 && a+n<=9000 && !(w && a==DENY.load(Relaxed)))
        }
    }
}
mod copy {
    use super::*;
    pub fn read(a:usize,data:&mut[u8])->bool{
        assert!(SPACE.held());
        data.copy_from_slice(&RAM.lock().unwrap()[a..a+data.len()]);
        true
    }
    pub unsafe fn write(a:usize,data:&[u8])->bool{
        assert!(SPACE.held() && !FILES.held());
        if a==FAIL.load(Relaxed) {return false}
        RAM.lock().unwrap()[a..a+data.len()].copy_from_slice(data);
        true
    }
}
fn row(i:usize,fd:i32,events:u16) {
    let a=A+8*i;
    let mut mem=RAM.lock().unwrap();
    mem[a..a+4].copy_from_slice(&fd.to_le_bytes());
    mem[a+4..a+6].copy_from_slice(&events.to_le_bytes());
    mem[a+6..a+8].fill(0xff);
}
fn number(a:usize)->u64 {
    u64::from_le_bytes(RAM.lock().unwrap()[a..a+8].try_into().unwrap())
}
fn put(a:usize,v:u64){RAM.lock().unwrap()[a..a+8].copy_from_slice(&v.to_le_bytes());}
fn pp(n:u64,t:usize)->Result<i64,Pending>{ poll([A as u64,n,t as u64,0,0,0]) }

enum PollDescriptor { Pipe(i32), Inet(i32) }
impl PollDescriptor {fn as_fd(&self)->&Self{assert!(!FILES.held());self}}
struct Socket{shutdown:AtomicU32}
impl Socket {
    fn host(&self)->Option<()> {Some(())}
    fn is_stream(&self)->bool{true}
}
struct Table;
impl Table {
    fn uevent(&self,_:i32)->Option<&AtomicBool>{ assert!(FILES.held() && !SPACE.held()); None }
    fn unconnected_unix(&self,_:i32)->Option<Socket>{None}
    fn inet(&self,_:i32)->Option<(Socket,())>{None}
    fn is_file(&self,fd:i32)->bool{fd==4}
    fn character_device(&self,_:i32)->Option<()>{None}
    fn pollable(&self,fd:i32)->Result<Option<PollDescriptor>,Pending>{
        Ok(match fd { 5=>Some(PollDescriptor::Pipe(fd)),6=>Some(PollDescriptor::Inet(fd)),_=>None })
    }
}

static MODE:AtomicUsize=AtomicUsize::new(0);
static DELAY:Mutex<Option<Duration>>=Mutex::new(None);
static CALLS:AtomicUsize=AtomicUsize::new(0);
static GROW_BEFORE_HOST:AtomicUsize=AtomicUsize::new(0);
static NEW_BEFORE_HOST:AtomicUsize=AtomicUsize::new(0);
mod host {
    use super::*;
    pub struct Interest<'a>{pub fd:&'a PollDescriptor,pub read:bool,pub write:bool}
    pub struct Ready{pub read:bool,pub write:bool,pub error:bool,pub hangup:bool,pub invalid:bool}
    pub fn poll(items:&[Interest<'_>],delay:Option<Duration>)->io::Result<Vec<Ready>> {
        assert!(!SPACE.held() && !FILES.held());
        GROW_BEFORE_HOST.store(GROW.load(Relaxed),Relaxed);
        NEW_BEFORE_HOST.store(FRESH.load(Relaxed),Relaxed);
        CALLS.fetch_add(1,Relaxed);
        *DELAY.lock().unwrap()=delay;
        match MODE.load(Relaxed) {
            1=>return Err(io::ErrorKind::Interrupted.into()),
            2=>return Err(io::ErrorKind::Unsupported.into()),
            3=>put(A,0x1234),
            _=>{}
        }
        Ok(items.iter().map(|i|Ready{
            read:i.read,write:i.write,error:false,hangup:matches!(i.fd,PollDescriptor::Inet(_)),
            invalid:false,
        }).collect())
    }
}
"""


class GuestPoll(unittest.TestCase):
    def test_writeback_once(self):
        check(r"""
    let rows=[(-1,1,0),(5,1,1),(6,0x2145,0x2145),(4,5,5),(7,1,32),(5,4,4)];
    for (i,&(fd,events,_)) in rows.iter().enumerate(){row(i,fd,events)}
    put(T,2);
    assert_eq!(pp(6,T),Ok(5));
    assert_eq!(*DELAY.lock().unwrap(),Some(Duration::ZERO));
    assert_eq!((number(T),number(T+8)),(1,999_999_983));
    for (i,&(fd,events,bits)) in rows.iter().enumerate() {
        assert_eq!(number(A+8*i),fd as u32 as u64 | (events as u64)<<32 | (bits as u64)<<48);
    }
    let visits=VISITS.load(Relaxed);
    row(0,5,1); row(1,5,1);
    DENY.store(A+14,Relaxed);
    assert_eq!(pp(2,0),Ok(-EFAULT));
    assert_eq!((number(A)>>48,number(A+8)>>48),(1,65535));
    DENY.store(0,Relaxed);
    FAIL.store(A+6,Relaxed);
    assert_eq!(pp(1,0),Ok(-EFAULT));
    FAIL.store(0,Relaxed);
    MODE.store(3,Relaxed);
    assert_eq!(pp(1,0),Ok(1));
    assert_eq!(number(A),0x1234 | 1<<48);
    assert_eq!(visits,6);
""")

    def test_native_interest_growth(self):
        check(r"""
    fn growth(native:usize)->(usize,usize){
        for i in 0..1024 { row(i,if i<native {5} else {-1},1); }
        GROW.store(0,Relaxed);
        FRESH.store(0,Relaxed);
        assert_eq!(pp(1024,0),Ok(native as i64));
        (NEW_BEFORE_HOST.load(Relaxed),GROW_BEFORE_HOST.load(Relaxed))
    }
    // Initialize process-local state before comparing live allocation calls.
    growth(0);
    let empty=growth(0);
    let sparse=growth(1);
    let dense=growth(1024);
    println!("fresh/growth empty={empty:?} sparse={sparse:?} dense={dense:?}");
    assert_eq!(sparse,(empty.0+1,empty.1));
    assert_eq!(dense,sparse);
    assert_eq!(empty.1,0);
""")

    def test_deadline_and_errno(self):
        check(r"""
    row(0,5,1);
    assert_eq!(pp(1,0),Ok(1));
    assert_eq!(*DELAY.lock().unwrap(),None);
    let infinite=(SPACE.1.load(Relaxed),START.load(Relaxed),END.load(Relaxed));
    assert_eq!(pp(1,T),Ok(1));
    let zero=(START.load(Relaxed),END.load(Relaxed));
    assert_eq!(*DELAY.lock().unwrap(),Some(Duration::ZERO));
    put(T+8,100);
    MODE.store(1,Relaxed);
    assert_eq!(pp(1,T),Ok(-4));
    assert_eq!(*DELAY.lock().unwrap(),Some(Duration::from_nanos(100)));
    assert_eq!(number(T+8),83);
    DENY.store(T,Relaxed);
    assert_eq!(pp(1,T),Ok(-4));
    assert_eq!(number(T+8),83);
    DENY.store(0,Relaxed);
    FAIL.store(T,Relaxed);
    MODE.store(2,Relaxed);
    assert_eq!(pp(1,T),Err(Pending("espera nativa de descritores Unix indisponível")));
    assert_eq!(number(T+8),83);
    FAIL.store(0,Relaxed);
    MODE.store(0,Relaxed);
    put(T+8,1_000_000_000);
    let calls=CALLS.load(Relaxed);
    assert_eq!(pp(1,T),Ok(-EINVAL));
    assert_eq!(pp(1025,0),Ok(-EINVAL));
    assert_eq!(pp(1,8999),Ok(-EFAULT));
    assert_eq!(CALLS.load(Relaxed),calls);
    // Alias: a 5ns timeout occupies the second row. Time is restored
    // before the first row's revents overwrite part of the same timespec.
    put(A,0); put(A+8,5);
    assert_eq!(pp(2,A),Ok(1));
    assert_eq!((number(A),number(A+8)),(32<<48,0));
    // EINTR leaves only the timeout, never the ready bits. A zero
    // timeout is still written back over concurrent guest mutations.
    put(A,0); put(A+8,25);
    MODE.store(1,Relaxed);
    assert_eq!(pp(2,A),Ok(-4));
    assert_eq!((number(A),number(A+8)),(0,8));
    put(A+8,0);
    MODE.store(3,Relaxed);
    assert_eq!(pp(0,A),Ok(0));
    assert_eq!((number(A),number(A+8)),(0,0));
    MODE.store(0,Relaxed);
    put(A,1<<7);
    put(T+8,20);
    assert_eq!(select([8,A as u64,0,0,T as u64,0]),Ok(-EBADF));
    assert_eq!((number(A),number(T+8)),(1<<7,3));
    put(A,1<<5);
    assert_eq!(select([6,A as u64,0,0,0,0]),Ok(1));
    assert_eq!(number(A),1<<5);
    assert!(!SPACE.held() && !FILES.held());
    println!("infinite={infinite:?} zero={zero:?}");
    assert_eq!(infinite,(2,0,0));
    assert_eq!(zero,(0,0));
""")
