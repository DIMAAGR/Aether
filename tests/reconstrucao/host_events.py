"""Check the real TreeChanges paths with no dynamic library or host watcher."""
import unittest

from .selecao import ROOT, pilot


def fixture():
    text = (ROOT / "src/platforms/macos/tree_changes.rs").read_text()
    # Keep std imports, use fake dispatch symbols with their actual signatures.
    body = text[text.index("use std::"):text.index("#[cfg(test)]")]
    dispatch = body.index('unsafe extern "C" {')
    body = body[:dispatch] + body[body.index("\n}", dispatch) + 2:]
    return body + r"""
use std::sync::{Barrier,atomic::{AtomicUsize,Ordering::SeqCst}};
static OPEN: AtomicUsize = AtomicUsize::new(0);
static CLOSE: AtomicUsize = AtomicUsize::new(0);
static LOOKUPS: AtomicUsize = AtomicUsize::new(0);
static CREATED: AtomicUsize = AtomicUsize::new(0);
static FAIL: AtomicUsize = AtomicUsize::new(0);
static RACE: std::sync::LazyLock<Barrier> = std::sync::LazyLock::new(|| Barrier::new(2));
thread_local! {
    static LOG: std::cell::RefCell<String> = Default::default();
}
fn mark(c:char) { LOG.with(|log|log.borrow_mut().push(c)) }
fn trace() -> String { LOG.with(|log|log.take()) }
fn dummy() -> *mut c_void { ptr::NonNull::<u8>::dangling().as_ptr().cast() }
mod libc {
    use super::*;
    pub const RTLD_LAZY:i32=1;
    pub const RTLD_LOCAL:i32=4;
    pub unsafe fn dlopen(_: *const c_char,_:i32)->Stream {
        if FAIL.load(SeqCst)==7 { return ptr::null_mut() }
        OPEN.fetch_add(1,SeqCst);
        if FAIL.load(SeqCst)==10 { RACE.wait(); }
        dummy()
    }
    pub unsafe fn dlclose(handle:Stream)->i32 {
        assert_eq!(handle,dummy());
        CLOSE.fetch_add(1,SeqCst);
        mark('D');
        0
    }
    pub unsafe fn dlsym(_: Stream,name:*const c_char)->Stream {
        LOOKUPS.fetch_add(1,SeqCst);
        let (id,p) = match unsafe {CStr::from_ptr(name)}.to_bytes() {
            b"FSEventStreamCreate" => (1,create as *mut c_void),
            b"FSEventStreamSetDispatchQueue" => (2,set as *mut c_void),
            b"FSEventStreamStart" => (3,start as *mut c_void),
            b"FSEventStreamStop" => (4,stop as *mut c_void),
            b"FSEventStreamInvalidate" => (5,invalidate as *mut c_void),
            b"FSEventStreamRelease" => (6,release as *mut c_void),
            _ => panic!("unexpected symbol"),
        };
        if FAIL.load(SeqCst)==id {ptr::null_mut()} else {p}
    }
}
unsafe extern "C" fn create(_: *const c_void,_:Callback,_:*const Context,_:*const c_void,
                           _:u64,_:f64,_:u32)->Stream {
    CREATED.fetch_add(1,SeqCst);
    if FAIL.load(SeqCst)==8 {ptr::null_mut()} else {dummy()}
}
unsafe extern "C" fn set(_:Stream,_:Queue){}
unsafe extern "C" fn start(_:Stream)->u8 {u8::from(FAIL.load(SeqCst)!=9)}
unsafe extern "C" fn stop(_:Stream){mark('S')}
unsafe extern "C" fn invalidate(_:Stream){mark('I')}
unsafe extern "C" fn release(_:Stream){mark('R')}
unsafe fn dispatch_queue_create(_:*const c_char,_:*const c_void)->Queue {dummy()}
unsafe fn dispatch_sync_f(_:Queue,p:*mut c_void,f:extern "C" fn(*mut c_void)){mark('B');f(p)}
unsafe fn dispatch_release(_:Queue){mark('Q')}
struct Text;
struct List;
impl Text { fn new(_: &CStr)->io::Result<Self>{Ok(Self)} }
impl List {
    fn of(_: &Text)->io::Result<Self>{Ok(Self)}
    fn as_ptr(&self)->*const c_void{dummy()}
}
fn path_of(_: &File)->io::Result<Vec<u8>>{Ok(b"test".to_vec())}
fn file()->File{File::open("pilot.rs").unwrap()}
fn pipe(nonblocking:bool)->io::Result<[OwnedFd;2]>{
    assert!(nonblocking);
    Ok([file().into(),file().into()])
}
static LEFT: AtomicUsize = AtomicUsize::new(0);
static READS: AtomicUsize = AtomicUsize::new(0);
static WRITES: AtomicUsize = AtomicUsize::new(0);
static INTERRUPTS: AtomicUsize = AtomicUsize::new(0);
static TERMINAL: AtomicUsize = AtomicUsize::new(0);
fn interrupt()->io::Result<()> {
    if INTERRUPTS.swap(0,SeqCst)>0 { Err(io::ErrorKind::Interrupted.into()) } else { Ok(()) }
}
fn write_marker(_:BorrowedFd<'_>)->io::Result<()>{
    WRITES.fetch_add(1,SeqCst);
    interrupt()?;
    if TERMINAL.load(SeqCst)!=0 { return Err(io::ErrorKind::WouldBlock.into()) }
    LEFT.fetch_add(1,SeqCst);
    Ok(())
}
fn read_pipe(_:BorrowedFd<'_>,bytes:&mut [u8])->io::Result<usize>{
    READS.fetch_add(1,SeqCst);
    interrupt()?;
    let n=LEFT.load(SeqCst).min(bytes.len());
    if n==0 {
        return match TERMINAL.load(SeqCst) {
            1=>Ok(0),
            2=>Err(io::ErrorKind::BrokenPipe.into()),
            _=>Err(io::ErrorKind::WouldBlock.into()),
        }
    }
    LEFT.fetch_sub(n,SeqCst);
    bytes[..n].fill(1);
    Ok(n)
}
fn read_marker(fd:BorrowedFd<'_>)->io::Result<()> {
    if read_pipe(fd,&mut [0])?==1 { Ok(()) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
}
"""


class HostEvents(unittest.TestCase):
    def test_loading_lifetime(self):
        pilot(fixture() + r"""
fn main(){
    let start = || TreeChanges::new(&file()).unwrap();
    assert_eq!(OPEN.load(SeqCst),0);
    FAIL.store(7,SeqCst);
    assert!(TreeChanges::new(&file()).is_err());
    assert_eq!(CLOSE.load(SeqCst),0);
    for failure in [1,2,3,4,5,6,8,9] {
        FAIL.store(failure,SeqCst);
        assert_eq!(TreeChanges::new(&file()).err().unwrap().kind(),io::ErrorKind::Unsupported);
        assert_eq!(trace(),match failure {8=>"QD",9=>"SIBRQD",_=>"D"},"failure {failure}");
        assert_eq!(OPEN.load(SeqCst),CLOSE.load(SeqCst));
    }
    FAIL.store(0,SeqCst);
    let before = OPEN.load(SeqCst);
    let symbols = LOOKUPS.load(SeqCst);
    let streams = CREATED.load(SeqCst);
    let a=start();
    let b=start();
    assert_eq!(CREATED.load(SeqCst)-streams,2);
    assert_eq!(OPEN.load(SeqCst)-before,1);
    assert_eq!(LOOKUPS.load(SeqCst)-symbols,6);
    drop(a);
    assert_eq!(trace(),"SIBRQ");
    let c=start();
    assert_eq!(OPEN.load(SeqCst)-before,1);
    drop((b,c));
    assert_eq!(trace(),"SIBRQSIBRQD");
    drop(start());
    assert_eq!(trace(),"SIBRQD");
    assert_eq!(OPEN.load(SeqCst)-before,2);
    // No worker shares a stream. Two first loads race before publication.
    FAIL.store(10,SeqCst);
    let ready=Barrier::new(3);
    std::thread::scope(|scope|{
        for _ in 0..2 {
            scope.spawn(||{
                let worker=start();
                ready.wait();
                ready.wait();
                drop(worker);
            });
        }
        ready.wait();
        let active=(OPEN.load(SeqCst),CLOSE.load(SeqCst),CREATED.load(SeqCst));
        ready.wait();
        assert_eq!(active.0-before,4);
        assert_eq!(active.0-active.1,1);
        assert_eq!(active.2-streams,6);
    });
    assert_eq!(OPEN.load(SeqCst),CLOSE.load(SeqCst));
}
""")

    def test_coalesced_markers(self):
        pilot(fixture() + r"""
fn main(){
    let changes = TreeChanges::new(&file()).unwrap();
    let notify = || changed(ptr::null(),ptr::from_ref(&*changes._writer).cast_mut().cast(),
                           1,ptr::null_mut(),ptr::null(),ptr::null());
    assert!(!changes.take());
    for size in [1usize,256,257,513] {
        LEFT.store(size,SeqCst);
        READS.store(0,SeqCst);
        assert!(changes.take());
        assert_eq!(LEFT.load(SeqCst),0);
        assert_eq!(READS.load(SeqCst),size.div_ceil(256)+1);
        assert!(!changes.take());
    }
    INTERRUPTS.store(1,SeqCst);
    notify();
    assert_eq!(WRITES.load(SeqCst),2);
    INTERRUPTS.store(1,SeqCst);
    assert!(changes.take());
    assert!(!changes.take());
    TERMINAL.store(1,SeqCst);
    LEFT.store(1,SeqCst);
    notify();
    assert_eq!(WRITES.load(SeqCst),3);
    assert!(changes.take());
    assert!(!changes.take());
    TERMINAL.store(2,SeqCst);
    LEFT.store(2,SeqCst);
    assert!(changes.take());
    assert!(!changes.take());
}
""")
