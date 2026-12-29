"""Count local Darwin boundary calls without publishing or executing guest code."""
import unittest

from .selecao import ROOT, pilot


MEMORY = ROOT / "src/platforms/macos/memory"
SHIM = r"""
use std::{io, ops::Range, ptr::NonNull, sync::{Mutex, atomic::{AtomicUsize, Ordering::SeqCst}}};
const PAGE: usize = 16384;
static QUERIES: AtomicUsize = AtomicUsize::new(0);
fn page_size() -> usize { QUERIES.fetch_add(1,SeqCst); PAGE }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Protection { None, Read, ReadWrite, ReadExecute }
use Protection::{Read,ReadWrite,ReadExecute};
impl Protection {
    fn to_native(self) -> i32 {
        match self { Self::None=>0, Read=>1, ReadWrite=>3, ReadExecute=>5 }
    }
}
"""


class MemoryMaps(unittest.TestCase):
    def test_rw_once(self):
        source = (MEMORY / "reservation.rs").read_text()
        reservation = source[source.index("#[derive(Debug)]"):source.index("    pub fn new(")]
        loading = source[source.index("    pub fn base("):source.index("    pub fn make_read_only(")]
        protection = source[source.index("    fn protect("):source.index("    /// Consulta ao kernel")]
        invalid = source[source.index("fn invalid("):source.index("#[cfg(test)]")]
        pilot(SHIM + reservation + loading + "\n" + protection + "\n}\n" + invalid + r"""
static FAIL: AtomicUsize = AtomicUsize::new(0);
static TRACE: Mutex<Vec<i32>> = Mutex::new(Vec::new());
static BASE: AtomicUsize = AtomicUsize::new(0);
mod libc {
    use super::*;
    pub type Void = std::ffi::c_void;
    pub unsafe fn mprotect(ptr:*mut Void, len:usize, access:i32) -> i32 {
        assert_eq!((ptr as usize,len),(BASE.load(SeqCst),PAGE));
        assert_ne!(access & 6,6);
        let mut trace = TRACE.lock().unwrap();
        trace.push(access);
        if trace.len() == FAIL.load(SeqCst) { -1 } else { 0 }
    }
}
unsafe fn sys_icache_invalidate(ptr:*mut std::ffi::c_void,len:usize) {
    assert_eq!((ptr as usize,len),(BASE.load(SeqCst),PAGE));
    TRACE.lock().unwrap().push(99);
}
fn attempt(access: Protection, payload: &[u8], fail:usize) -> Vec<i32> {
    // Synthetic writable storage belongs to this scope. No OS mapping or Drop.
    let mut data = vec![0u8;PAGE];
    let mut image = Reservation {base:NonNull::new(data.as_mut_ptr()).unwrap(),
        len:PAGE,loaded:Vec::new(),mapped:true};
    BASE.store(image.base(),SeqCst);
    FAIL.store(fail,SeqCst);
    assert!(image.load(1..PAGE,2,&[],access).is_err());
    assert!(image.load(0..PAGE,PAGE,&[1],access).is_err());
    assert!(image.load(0..PAGE,usize::MAX,&[1],access).is_err());
    assert!(TRACE.lock().unwrap().is_empty());
    let result = image.load(0..PAGE,3,payload,access);
    if fail != 0 {
        assert!(result.is_err() && image.loaded.is_empty());
        assert!(image.write(0,&[1]).is_err());
        if fail == 1 { assert!(data.iter().all(|&v| v==0)); }
    } else {
        result.unwrap();
        assert_eq!(image.loaded,[(0..PAGE,access)]);
        assert_eq!(&data[3..3+payload.len()],payload);
        assert_eq!((data[2],data[3+payload.len()]),(0,0));
        assert!(image.load(0..PAGE,0,&[],ReadWrite).is_err());
        assert_eq!(image.write(1,&[7]).is_ok(),access==ReadWrite);
    }
    std::mem::take(&mut *TRACE.lock().unwrap())
}
fn main() {
    assert_eq!(attempt(Read,b"x",0),[3,1]);
    assert_eq!(attempt(Protection::None,b"",0),[3,0]);
    assert_eq!(attempt(ReadExecute,b"x",0),[3,5,99]);
    assert_eq!(attempt(ReadWrite,b"x",1),[3]);
    assert_eq!(attempt(ReadExecute,b"x",2),[3,5]);
    assert_eq!((attempt(ReadWrite,b"xyz",0),attempt(ReadWrite,b"",0)),(vec![3],vec![3]));
}
""")

    def test_placement_page_once(self):
        source = (MEMORY / "anonymous.rs").read_text()
        mapping = source[source.index("fn native("):source.index("/// Procura estender")]
        pilot(SHIM + mapping + r"""
static RESULT: AtomicUsize = AtomicUsize::new(0);
static CALLS: Mutex<Vec<(usize,usize,i32,i32)>> = Mutex::new(Vec::new());
#[allow(non_camel_case_types)]
mod libc {
    use super::*;
    pub type c_void = std::ffi::c_void;
    pub type c_int = i32;
    pub const MAP_FAILED:*mut c_void = usize::MAX as *mut c_void;
    pub const MAP_PRIVATE:i32 = 2;
    pub const MAP_ANON:i32 = 4096;
    pub const MAP_FIXED:i32 = 16;
    pub unsafe fn mmap(at:*mut c_void,len:usize,access:i32,flags:i32,fd:i32,offset:i64)
        -> *mut c_void {
        assert_eq!((fd,offset),(-1,0));
        CALLS.lock().unwrap().push((at as usize,len,access,flags));
        RESULT.load(SeqCst) as *mut c_void
    }
}
fn main() {
    // The stub records addresses as integers only. Nothing is mapped or dereferenced.
    let mut counts = Vec::new();
    let mut measure = || counts.push(QUERIES.swap(0,SeqCst));
    for (address,length) in [(1,PAGE),(0,0),(0,PAGE-1),(usize::MAX-PAGE+1,PAGE)] {
        assert_eq!(hint(address,length,Read).unwrap_err().kind(),io::ErrorKind::InvalidInput);
        measure();
    }
    assert_eq!(hint(PAGE,PAGE,ReadExecute).unwrap_err().kind(),io::ErrorKind::PermissionDenied);
    measure();
    assert!(CALLS.lock().unwrap().is_empty());
    RESULT.store(2*PAGE,SeqCst);
    assert_eq!(hint(PAGE,PAGE,Read).unwrap(),2*PAGE);
    measure();
    assert_eq!(unsafe{map(None,PAGE,ReadWrite)}.unwrap(),2*PAGE);
    measure();
    assert!(unsafe{map(Some(PAGE),PAGE,Read)}.is_err());
    measure();
    assert_eq!(unsafe{map(Some(2*PAGE),PAGE,Read)}.unwrap(),2*PAGE);
    measure();
    RESULT.store(PAGE+1,SeqCst);
    assert!(hint(0,PAGE,Read).is_err());
    measure();
    RESULT.store(usize::MAX,SeqCst);
    assert!(hint(0,PAGE,Read).unwrap_err().raw_os_error().is_some());
    measure();
    let flags = libc::MAP_ANON|libc::MAP_PRIVATE;
    assert_eq!(*CALLS.lock().unwrap(),[
        (PAGE,PAGE,1,flags),(0,PAGE,3,flags),(PAGE,PAGE,1,flags|libc::MAP_FIXED),
        (2*PAGE,PAGE,1,flags|libc::MAP_FIXED),(0,PAGE,1,flags),(0,PAGE,1,flags)]);
    assert_eq!(counts,[1;11]);
}
""")
