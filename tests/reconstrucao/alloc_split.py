"""AET-244. No global hook, live recording or symbolication."""
import unittest

from .darwin_alloc import check
from .selecao import ROOT, pilot


MODULE = ROOT / "src/platforms/macos/alloc_profile"
OLD = MODULE.with_suffix(".rs")


def report():
    return (OLD if OLD.exists() else MODULE / "report.rs").read_text()


class AllocSplit(unittest.TestCase):
    def test_owners(self):
        self.assertFalse(OLD.exists())
        owners = {"mod": ["impl GlobalAlloc", "static mut TABLES:", "pub fn init(", "pub fn finish("],
                  "records": ["fn tracked(", "fn record_alloc(", "fn record_free(", "fn intern_stack("],
                  "report": ["fn write_raw(", "struct Buf<", "fn push_u64("]}
        for name, anchors in owners.items():
            source = (MODULE / (name + ".rs")).read_text()
            self.assertNotIn("crate::core", source)
            for anchor in anchors:
                self.assertEqual(source.count(anchor), 1, anchor)
        # Type check the real module tree. The shim must never be called.
        pilot(r"""
#![allow(non_camel_case_types)]
extern crate self as libc;
pub type c_int=i32;
pub type clockid_t=u32;
pub const CLOCK_UPTIME_RAW:u32=0;
pub const O_WRONLY:i32=0;
pub const O_CREAT:i32=0;
pub const O_TRUNC:i32=0;
pub const O_CLOEXEC:i32=0;
pub const O_NOFOLLOW:i32=0;
pub unsafe fn pthread_self()->usize{unreachable!()}
pub unsafe fn getpid()->i32{unreachable!()}
pub unsafe fn open(_: *const i8,_:i32,_:i32)->i32{unreachable!()}
pub unsafe fn close(_:i32)->i32{unreachable!()}
pub unsafe fn write(_:i32,_:*const std::ffi::c_void,_:usize)->isize{unreachable!()}
pub unsafe fn calloc(_:usize,_:usize)->*mut std::ffi::c_void{unreachable!()}
#[path="@PATH@"] mod alloc_profile;
fn allocator<T: std::alloc::GlobalAlloc>(_: T){}
fn main(){
    allocator(alloc_profile::TrackingAlloc);
    let _:fn()=alloc_profile::init;
    let _:fn()=alloc_profile::finish;
}
""".replace("@PATH@", str(MODULE / "mod.rs")))

    def test_transitions(self):
        check(r'''
        start();
        let big=layout(LARGE_EVENT_BYTES);
        let p=a.alloc(big);
        assert!(!p.is_null());
        a.dealloc(p,big);
        let q=a.alloc(l);
        assert!(!q.is_null());
        finish();
        finish();
        a.dealloc(q,l);
        let json=output();
        let lines:Vec<_>=json.lines().collect();
        assert_eq!(lines.len(),8);
        assert_eq!(lines[0],r#"{"ev":"stack","id":1,"frames":[]}"#);
        assert_eq!(lines[1],r#"{"ev":"alloc","id":1,"sz":262144,"t_ns":77,"tid":42,"sid":1}"#);
        assert_eq!(lines[2],r#"{"ev":"sample","t_ns":77,"live":262144,"peak":262144,"alloc":262144,"free":0,"count":1}"#);
        assert_eq!(lines[3],r#"{"ev":"free","id":1,"sz":262144,"t_ns":77,"tid":42,"sid":1}"#);
        assert_eq!(lines[4],r#"{"ev":"sample","t_ns":77,"live":0,"peak":262144,"alloc":262144,"free":262144,"count":0}"#);
        assert_eq!(lines[5],r#"{"ev":"alloc","id":2,"sz":32,"t_ns":77,"tid":42,"sid":1}"#);
        assert_eq!(lines[6],r#"{"ev":"survivor","id":2,"sz":32,"t_ns":77,"sid":1}"#);
        assert!(lines[7].starts_with(r#"{"ev":"exit","t_ns":77,"total_alloc_bytes":262176,"total_alloc_count":2,"total_free_bytes":262144,"total_free_count":1,"live_bytes":32,"live_count":1,"#));
        assert!(json.ends_with("]}\n"));
''')
        self.assertEqual(report().count(r'push_str(",\"tid\":"'), 1)

    def test_numbers(self):
        source = report()
        start = source.index("struct Buf<")
        buf = source[start:source.index("\n}", source.index("impl<const N:", start)) + 2]
        marker = "fn push_bytes(&mut self, s: &[u8]) {"
        self.assertEqual(buf.count(marker), 1)
        pilot(buf.replace(marker, marker + " COPIES.fetch_add(1, Relaxed);") + r'''
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static COPIES:AtomicUsize=AtomicUsize::new(0);
fn main(){
    for v in [0,1,9,10,15,16,255,256,1<<63,u64::MAX] {
        let mut full=Buf::<64>::new();
        let mut short=Buf::<4>::new();
        let expected=format!("{v}\"0x{v:x}\"");
        full.push_u64(v);
        full.push_hex(v as usize);
        assert_eq!(full.as_bytes(),expected.as_bytes());
        short.push_u64(v);
        short.push_hex(v as usize);
        assert_eq!(short.as_bytes(),&expected.as_bytes()[..4]);
    }
    let mut b=Buf::<64>::new();
    COPIES.store(0,Relaxed);
    b.push_u64(u64::MAX);
    let decimal=COPIES.swap(0,Relaxed);
    b.push_hex(usize::MAX);
    assert_eq!((decimal,COPIES.load(Relaxed)),(1,3));
}
''')
