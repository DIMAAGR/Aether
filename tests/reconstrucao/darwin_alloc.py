"""AET-244. Exercise the actual wrappers with a deterministic, private allocator."""
import unittest

from .selecao import ROOT, pilot


DRIVER = r"""
use std::alloc::System as Real;
use std::sync::Mutex;
use std::sync::atomic::Ordering::Relaxed;
static TIDS: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static OUTPUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static ACTION: AtomicUsize = AtomicUsize::new(0);
const FAIL: usize = 1;
const REUSE: usize = 2;
const STOP: usize = 3;
const SAME: usize = 4;
static POOL: std::sync::atomic::AtomicPtr<u8> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static NEW_OWNER: std::sync::atomic::AtomicPtr<u8> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
struct System;
impl System {
    unsafe fn alloc(&self,l: Layout) -> *mut u8 {
        let p = POOL.swap(std::ptr::null_mut(),Relaxed);
        // SAFETY: only REUSE returns a cached block, always with this exact layout.
        if p.is_null() {unsafe {Real.alloc(l)}} else {p}
    }
    unsafe fn alloc_zeroed(&self,l: Layout) -> *mut u8 {
        // SAFETY: caller supplies a valid nonempty layout.
        unsafe { Real.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout) {
        // SAFETY: all owned blocks originate at Real with matching layouts.
        unsafe { Real.dealloc(p,l) }
    }
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize) -> *mut u8 {
        CALLS.fetch_add(1,Relaxed);
        assert!(!LOCK.load(Relaxed),"System called under spinlock");
        match ACTION.swap(0,Relaxed) {
            FAIL => return std::ptr::null_mut(),
            STOP => finish(),
            SAME => {assert_eq!(n,l.size());return p;}
            REUSE => {
                // SAFETY: keep the old storage as a one-entry free list,
                // copy into a distinct live block and give its former slot
                // to another request before the outer wrapper can commit.
                let next=Layout::from_size_align(n,l.align()).unwrap();
                unsafe {
                    let q=Real.alloc(next);
                    assert!(!q.is_null());
                    std::ptr::copy_nonoverlapping(p,q,n.min(l.size()));
                    POOL.store(p,Relaxed);
                    NEW_OWNER.store(TrackingAlloc.alloc(l),Relaxed);
                    return q;
                }
            }
            _ => {}
        }
        // SAFETY: the wrapper passes the original layout and a valid new size.
        unsafe { Real.realloc(p,l,n) }
    }
}
fn uptime_ns()->u64 { 77 }
mod libc {
    pub type CInt = i32;
    #[allow(non_camel_case_types)] pub type c_int = CInt;
    pub fn pthread_self() -> usize {super::TIDS.fetch_add(1, super::Relaxed);42}
    pub fn close(_:i32)->i32 {0}
}
fn backtrace(_: *mut *mut std::ffi::c_void,_:i32)->i32 {0}
fn write_raw(_:i32,data:&[u8]) { OUTPUT.lock().unwrap().extend_from_slice(data); }
fn output()->String { String::from_utf8(OUTPUT.lock().unwrap().clone()).unwrap() }
fn count()->usize { TIDS.swap(0,Relaxed) }
fn layout(size:usize)->Layout { Layout::from_size_align(size,8).unwrap() }
fn start() {
    // SAFETY: single-thread pilot, initialized before TrackingAlloc is used.
    // Boxes live through process exit. Integer fields accept all-zero bits.
    unsafe {
        TABLES.allocs=Box::leak(vec![std::mem::zeroed::<AllocEntry>();ALLOC_SLOTS].into_boxed_slice()).as_mut_ptr();
        TABLES.stacks=Box::leak(vec![std::mem::zeroed::<StackEntry>();STACK_SLOTS].into_boxed_slice()).as_mut_ptr();
    }
    BT_MIN.store(16,Relaxed);
    STATE.store(STATE_ON,Relaxed);
}
fn id(p:*mut u8)->Option<u64> {
    // SAFETY: no concurrent readers or writers. The fixed table is live.
    unsafe {std::slice::from_raw_parts(TABLES.allocs,ALLOC_SLOTS)}
        .iter().find(|e| e.ptr==p as usize).map(|e|e.id)
}
"""


def check(body):
    folder = ROOT / "src/platforms/macos/alloc_profile"
    src = (folder / "mod.rs").read_text()
    records = (folder / "records.rs").read_text()
    report = (folder / "report.rs").read_text()
    src = src.replace("mod records;", "mod records {\n" + records[records.index("use super::*;"):] + "}\n")
    src = src.replace("mod report;", "mod report {\nuse super::*;\n" + report[report.index("struct Buf<"):] + "}\n")
    src = src[src.index("use std::alloc"):].replace("Layout, System", "Layout")
    src = src[:src.index('unsafe extern "C"')] + src[src.index("fn current_tid()"):]
    src = src[:src.index('extern "C" fn atexit_finish')] + src[src.index("pub fn finish()"):]
    src = src.replace("ALLOC_SLOTS: usize = 65_536", "ALLOC_SLOTS: usize = 4")
    # No global hook. Only the explicit TrackingAlloc calls enter the profiler.
    pilot("#![allow(unused_unsafe)]\n" + src + DRIVER + r"""
fn main() {
    let a=TrackingAlloc;
    let l=layout(32);
    // SAFETY: each successful allocation has one owner with the matching
    // layout. A failed resize leaves ownership with its original caller.
    unsafe {
""" + body + "\n}}\n")


class DarwinAlloc(unittest.TestCase):
    def test_thread_token(self):
        check(r"""
        let p=a.alloc(l);a.dealloc(p,l);
        assert_eq!(count(),0);
        start();
        let p=a.alloc(l);
        assert_eq!(count(),1,"alloc");
        let z=a.alloc_zeroed(layout(8));
        assert_eq!(count(),1,"zeroed");
        assert_eq!(*z,0);
        assert_eq!(id(z),None);
        a.dealloc(z,layout(8));
        assert_eq!(count(),1,"dealloc");
        ACTION.store(SAME,Relaxed);
        let q=a.realloc(p,l,32);
        assert_eq!(count(),1,"realloc");
        assert_eq!(id(q),Some(2));
        OWNER_TID.store(42,Relaxed);
        LOCK.store(true,Relaxed);
        let r=a.alloc(l);
        a.dealloc(r,l);
        LOCK.store(false,Relaxed);
        OWNER_TID.store(0,Relaxed);
        assert_eq!(count(),2,"reentrant");
        assert_eq!(LIVE_COUNT.load(Relaxed),1);
        a.dealloc(q,l);
        assert_eq!(LIVE_BYTES.load(Relaxed),0);
        assert_eq!(output().matches("\"tid\":42").count(),4);
""")

    def test_failed_realloc(self):
        check(r"""
        start();
        let mut pointers=Vec::new();
        for _ in 0..ALLOC_SLOTS+1 { pointers.push(a.alloc(l)); }
        assert_eq!(ALLOC_SLOTS,4);
        for (i,expected) in [(0,Some(1)),(ALLOC_SLOTS,None)] {
            let p=pointers[i];
            *p=83;
            let before=output();
            ACTION.store(FAIL,Relaxed);
            assert!(a.realloc(p,l,64).is_null());
            assert_eq!(*p,83);
            assert_eq!(id(p),expected,"identity changed on failure");
            assert_eq!(output(),before);
            assert_eq!(TOTAL_ALLOC_COUNT.load(Relaxed),5);
            assert_eq!(TOTAL_FREE_COUNT.load(Relaxed),0);
            assert_eq!(NEXT_ID.load(Relaxed),6);
            let drops=TABLES.dropped_allocs;
            assert_eq!(drops,1);
        }
        for p in pointers { a.dealloc(p,l); }
        assert_eq!(CALLS.load(Relaxed),2);
        assert_eq!(LIVE_COUNT.load(Relaxed),0);
        assert_eq!(output().matches("\"ev\":\"free\"").count(),4);
""")

    def test_reuse_and_finish(self):
        check(r"""
        start();
        let p=a.alloc(l);
        *p=28;
        ACTION.store(REUSE,Relaxed);
        let q=a.realloc(p,l,64);
        assert_eq!(*q,28);
        let r=NEW_OWNER.swap(std::ptr::null_mut(),Relaxed);
        let text=output();
        assert!(text.find("\"ev\":\"alloc\",\"id\":2").unwrap()
            < text.find("\"ev\":\"free\",\"id\":1").unwrap(),"published before success");
        assert_eq!(id(r),Some(2));
        assert_eq!(id(q),Some(3));
        a.dealloc(r,l);
        a.dealloc(q,layout(64));
        let small=a.alloc(layout(8));
        ACTION.store(REUSE,Relaxed);
        let large=a.realloc(small,layout(8),32);
        let another=NEW_OWNER.swap(std::ptr::null_mut(),Relaxed);
        assert_eq!(id(another),None);
        assert_eq!(id(large),Some(4));
        a.dealloc(another,layout(8));
        a.dealloc(large,l);
        let old=a.alloc(l);
        ACTION.store(STOP,Relaxed);
        let new=a.realloc(old,l,64);
        assert!(!new.is_null());
        assert!(output().contains("\"ev\":\"survivor\",\"id\":5"));
        assert!(output().contains("\"live_bytes\":32,\"live_count\":1"));
        finish();
        assert_eq!(output().matches("\"ev\":\"exit\"").count(),1);
        a.dealloc(new,layout(64));
""")
