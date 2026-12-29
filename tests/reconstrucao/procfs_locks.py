"""Only in-memory reservations and a fake CPU sample. No guest, Mach or VM calls."""
import subprocess
import tempfile
import unittest
from pathlib import Path


LINUX = Path(__file__).resolve().parents[2] / "src/subsystems/linux"


def probe(case):
    threads = (LINUX / "threads/mod.rs").read_text()
    proc = (LINUX / "procfs.rs").read_text()
    io = (LINUX / "descriptors/io.rs").read_text()
    futex = (LINUX / "threads/futex.rs").read_text()
    body = (
        PRELUDE
        + "\nmod futex { use std::{collections::VecDeque,sync::{Arc,Condvar,Mutex}};\n"
        + futex[futex.index("static WAITERS:"):futex.index("fn requeue(")]
        + QUEUE
        + threads[threads.index("thread_local! {"):threads.index("pub(super) fn signal(")]
        + threads[threads.index("pub(super) fn set_tid_address("):threads.index("/// Anexa a thread")]
        + CONTROLS
        + proc[proc.index("fn task_stat("):proc.index("fn maps(")]
        + DESCRIPTORS
        + io[io.index("    pub(in super::super) fn materialize("):io.index("    pub(in super::super) fn character_device(")]
        + "\n} } }\n"
        + f"fn main() {{ threads::{case}; }}\n"
    )
    with tempfile.TemporaryDirectory() as tmp:
        (Path(tmp) / "probe.rs").write_text("#![allow(dead_code)]\n" + body)
        subprocess.run(["rustc", "--edition", "2024", "probe.rs"], cwd=tmp, check=True)
        # Bounded even if a future change blocks before reaching our rendezvous.
        subprocess.run(["./probe"], cwd=tmp, timeout=12, check=True)


class ProcfsLocks(unittest.TestCase):
    def test_exit_snapshot(self):
        probe("interleave(false)")

    def test_inherit_rollback(self):
        probe("interleave(true)")

    def test_clear_order(self):
        probe("clear_order()")

    def test_idle_cost(self):
        probe("idle_cost()")

    def test_futex_queue(self):
        probe("futex_queue()")


QUEUE = r"""
pub(super) fn watcher() -> impl FnOnce() {
    let new=||Arc::new(Waiter{ready:Mutex::new(false),signal:Condvar::new()});
    let (a,b,c)=(new(),new(),new());
    let at=crate::address();
    WAITERS.lock().unwrap().extend([(at+4,c.clone()),(at,a.clone()),(at,b.clone())]);
    move || {
        let queue=WAITERS.try_lock().unwrap();
        assert_eq!(queue.len(),2);
        assert!(Arc::ptr_eq(&queue[0].1,&c));
        assert!(Arc::ptr_eq(&queue[1].1,&b));
        assert!(*a.ready.try_lock().unwrap());
        assert!(!*b.ready.try_lock().unwrap());
        assert!(!*c.ready.try_lock().unwrap());
    }
}
pub(super) fn free() { assert!(WAITERS.try_lock().is_ok()) }
}
"""


PRELUDE = r"""
use std::{cell::Cell, collections::BTreeMap, ops::Range, sync::{Arc, Mutex,
    atomic::{AtomicU32, AtomicUsize, Ordering}, mpsc}, time::Duration};
#[derive(Debug,PartialEq)] struct Pending(&'static str);
fn trace_enabled() -> bool { false }
mod signals { pub fn detach() { super::threads::detaching("signals") } }
mod binder { pub fn detach(_:i64) { super::threads::detaching("binder") } }
static WORD:AtomicU32=AtomicU32::new(77);
fn address()->usize { (&WORD as *const AtomicU32) as usize }
static EVENTS:Mutex<Vec<&'static str>>=Mutex::new(Vec::new());
fn record(s:&'static str) { EVENTS.lock().unwrap().push(s) }
fn events()->Vec<&'static str> { std::mem::take(&mut *EVENTS.lock().unwrap()) }
static SAMPLES:AtomicUsize=AtomicUsize::new(0);
struct Space;
struct Gate(Mutex<Space>);
static SPACE:Gate=Gate(Mutex::new(Space));
thread_local! {
    static SIGNAL:Cell<Option<mpsc::Sender<()>>>=const {Cell::new(None)};
}
impl Gate {
    fn lock(&self)->std::sync::LockResult<std::sync::MutexGuard<'_,Space>> {
        record("space");
        if let Some(tx)=SIGNAL.take() { tx.send(()).unwrap(); }
        self.0.lock()
    }
}
impl Space {
    fn unpin_thread_mapping(&mut self, pin:&Range<usize>) {
        assert_eq!(pin,&(16..32));
        record("unpin");
    }
    fn munmap(&mut self, args:[u64;6])->Result<i64, Pending>{
        assert_eq!(args,[16,16,0,0,0,0]);
        record("unmap");
        Ok(0)
    }
    fn atomic_word(&self,at:usize,write:bool)->Result<bool,Pending>{
        assert!(write);
        record("validate");
        Ok(at==address())
    }
}
mod threads {
use super::*;
struct DiskRequest;
impl DiskRequest { fn cancel(&self) {} }
struct OwnQos;
mod scheduling {
    use super::*;
    #[derive(Copy,Clone)] pub(super) struct Scheduling(pub bool);
    pub(super) fn inherit(s:Scheduling,_:bool)->Result<(),i64>{
        if s.0 {Err(-95)} else {Ok(())}
    }
    pub(super) fn retire(_: &mut Attached) { record("retire") }
    pub(super) fn disk_request()->Arc<DiskRequest>{ Arc::new(DiskRequest) }
}
mod process {
    use super::*;
    pub fn pid()->i32{11}
    pub fn thread_key()->usize{91}
    pub fn exit_worker(_:i32)->!{ panic!("unexpected fatal cleanup") }
    pub unsafe fn thread_cpu(key:usize)->std::io::Result<(Duration,Duration,bool)>{
        assert_eq!(key,91);
        assert!(matches!(THREADS.try_lock(),Err(std::sync::TryLockError::WouldBlock)));
        SAMPLES.fetch_add(1,Ordering::Relaxed);
        Ok((Duration::from_millis(23),Duration::from_millis(38),true))
    }
}
mod clone {
    thread_local! { pub static TEARDOWN:std::cell::Cell<Option<(usize,usize)>>=const {std::cell::Cell::new(None)}; }
}
thread_local! { static CHECK:Cell<bool>=const {Cell::new(false)}; }
pub fn detaching(name:&'static str) {
    if CHECK.get() {
        assert!(SPACE.0.try_lock().is_ok());
        assert!(THREADS.try_lock().is_ok());
        futex::free();
        record(name);
    }
}
fn wake(at:usize,n:usize)->i64 {
    assert_eq!((at,n),(address(),1));
    assert_eq!(WORD.load(Ordering::Acquire),0);
    assert_eq!(attached_count(),2);
    assert!(SPACE.0.try_lock().is_err());
    record("wake");
    if CHECK.get() { return futex::wake(at,n); }
    1
}
"""

CONTROLS = r"""
fn join(tid:i32, at:usize,stack:bool)->Attachment {
    attach(tid,at,stack.then_some(16..32),scheduling::Scheduling(false),false).unwrap()
}
pub fn interleave(fail:bool) {
    let reader=join(11,0,false);
    let _=events();
    let space=SPACE.0.lock().unwrap();
    let (tx,rx)=mpsc::channel();
    let child=std::thread::spawn(move || {
        SIGNAL.set(Some(tx));
        let child=attach(77,0,Some(16..32),scheduling::Scheduling(fail),false);
        if fail { assert_eq!(child.err(),Some(-95)); }
        else { drop(child.unwrap()); }
    });
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    // Never wait for THREADS while the pre-fix owner is stuck on SPACE.
    let available=THREADS.try_lock().is_ok();
    let count=attached_count();
    let mut files=descriptors::files(if fail {11} else {77});
    if available {
        files.materialize(9,procfs::sample).unwrap();
        files.materialize(9,|_|panic!("snapshot sampled twice")).unwrap();
    }
    drop(space);
    child.join().unwrap();
    assert!(available,"exit or rollback waits on SPACE while retaining THREADS");
    assert_eq!(count,if fail {1} else {2});
    assert_eq!(attached_count(),1);
    assert_eq!(events().iter().filter(|e| **e=="unpin").count(),1);
    assert_eq!(SAMPLES.load(Ordering::Relaxed),1);
    assert_eq!(cpu_ticks(77),None);
    files.materialize(9,|_|panic!("existing bytes lost on exit")).unwrap();
    let mut fresh=descriptors::files(77);
    assert_eq!(fresh.materialize(9,procfs::sample),Err(Pending("procfs: thread encerrada")));
    drop(reader);
    assert_eq!(attached_count(),0);
}
pub fn clear_order() {
    let reader=join(11,0,false);
    for valid in [true,false] {
        WORD.store(77,Ordering::Release);
        std::thread::spawn(move || {
            let child=join(77,if valid {address()} else {1},true);
            clone::TEARDOWN.set(Some((16,16)));
            let _=events();
            drop(child);
        }).join().unwrap();
        let mut expected=vec!["space","retire","unpin","unmap","validate"];
        if valid {expected.push("wake")}
        assert_eq!(events(),expected);
        assert_eq!(WORD.load(Ordering::Acquire),if valid {0} else {77});
        assert_eq!(attached_count(),1);
    }
    drop(reader);
}
pub fn idle_cost() {
    let reader=join(11,address(),false);
    let _=events();
    std::thread::spawn(||drop(join(77,0,false))).join().unwrap();
    assert_eq!(events(),["retire"],"no stack and no clear address");
    drop(reader);
    assert_eq!(WORD.load(Ordering::Acquire),77);
    assert_eq!(attached_count(),0);
    assert!(!events().contains(&"validate"));
}
pub fn futex_queue() {
    let reader=join(11,0,false);
    let verify=futex::watcher();
    std::thread::spawn(|| {
        let child=join(77,address(),false);
        let _=events();
        CHECK.set(true);
        drop(child);
    }).join().unwrap();
    verify();
    assert_eq!(events(),["signals","binder","space","retire","validate","wake"]);
    assert_eq!(attached_count(),1);
    drop(reader);
}
}
mod procfs {
use super::*;
use std::io::Write;
#[derive(Copy,Clone)] pub enum Node {TaskStat(i32)}
mod runtime {pub fn process_name()->[u8;4]{*b"test"}}
pub fn sample(Node::TaskStat(tid):Node)->Result<Vec<u8>,Pending>{
    let bytes=task(tid)?;
    assert!(bytes.starts_with(format!("{tid} (test) R ").as_bytes()));
    Ok(bytes)
}
"""

DESCRIPTORS = r"""
}
mod descriptors {
use super::*;
enum Content { Proc(procfs::Node,Option<Vec<u8>>), Other }
struct Entry {content:Content}
pub struct Files {opened:BTreeMap<i32,Entry>}
pub fn files(tid:i32)->Files {
    Files{opened:BTreeMap::from([(9,Entry{content:Content::Proc(procfs::Node::TaskStat(tid),None)})])}
}
mod io {
use super::*;
impl Files {
"""
