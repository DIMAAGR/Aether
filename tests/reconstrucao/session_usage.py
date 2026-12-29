"""AET-244. Isolate the Darwin process-list contract and VM reduction."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot


SOURCE = ROOT / "src/platforms/macos/process/session_usage.rs"


class SessionUsage(unittest.TestCase):
    def test_children_errno(self):
        code = SOURCE.read_text()
        children = code[code.index("const PPID_ONLY:"):code.index("const MAX_FD_TABLE_SLOTS")]
        pilot(r"""
use std::{io, sync::atomic::{AtomicUsize,Ordering::Relaxed}};
mod libc {
    use super::*;
    pub const ESRCH:i32=3;
    unsafe extern "C" {
        #[cfg_attr(target_os="linux",link_name="__errno_location")]
        pub fn __error()->*mut i32;
    }
    pub unsafe fn proc_listpids(kind:u32,_pid:u32,output:*mut std::ffi::c_void,size:i32)->i32 {
        assert_eq!(kind,6);
        let call=CALLS.fetch_add(1,Relaxed);
        assert_eq!(size,if call==0 {128}else{256});
        match CASE.load(Relaxed) {
            0 => 0,
            1 => { errno(13); 0 },
            2 => { errno(5); -1 },
            3 => 3,
            4 => size+4,
            5 | 6 if call==0 => {errno(13);size},
            5 => 0,
            6 => {errno(5);0},
            7 if call==0 => {
                // SAFETY: output has 32 writable pid slots on this first call.
                unsafe {output.cast::<i32>().write(77);}
                4
            }
            _ => unreachable!()
        }
    }
}
static CASE: AtomicUsize=AtomicUsize::new(0);
static CALLS: AtomicUsize=AtomicUsize::new(0);
fn errno(value:i32) {
    // SAFETY: Darwin gives this thread its own errno slot.
    unsafe { *libc::__error()=value; }
}
struct Process {pid:u32,threads:u32}
fn process(pid:i32,parent:Option<u32>,_:&mut Vec<i32>)->io::Result<Process> {
    if let Some(ppid)=parent {
        assert_eq!((pid,ppid),(77,std::process::id()));
        return Err(io::Error::from_raw_os_error(libc::ESRCH));
    }
    Ok(Process{pid:pid as u32,threads:1})
}
""" + children + function(code, "snapshot") + r"""
fn main() {
    for case in [1,0,2,3,4,5,6] {
        CASE.store(case,Relaxed);
        CALLS.store(0,Relaxed);
        let mut buf=vec![0;32];
        errno(22);
        let result=children(91,&mut buf);
        // SAFETY: read the current thread's live slot before diagnostics.
        let after=unsafe { *libc::__error() };
        match case {
            0 | 5 => assert!(result.unwrap().is_empty()),
            1 => assert_eq!(result.unwrap_err().raw_os_error(),Some(13)),
            2 | 6 => assert_eq!(result.unwrap_err().raw_os_error(),Some(5)),
            3 | 4 => assert_eq!(result.unwrap_err().kind(),io::ErrorKind::InvalidData),
            _ => unreachable!(),
        }
        assert_eq!(after,22,"lost prior errno, case={case}");
        assert_eq!(CALLS.load(Relaxed),if case>=5 {2}else{1});
    }
    CASE.store(7,Relaxed);
    CALLS.store(0,Relaxed);
    let tree=snapshot().unwrap();
    assert_eq!(tree.len(),1);
    assert_eq!(tree[0].pid,std::process::id());
    CASE.store(1,Relaxed);
    CALLS.store(0,Relaxed);
    assert_eq!(snapshot().err().unwrap().raw_os_error(),Some(13));
}
""")

    def test_shared_pages(self):
        pilot(FRESH_COUNTER + "\nuse std::collections::BTreeMap;\n"
              + function(SOURCE.read_text(), "shared_pages") + r"""
fn main() {
    for count in [0u32,1,2,251] {
        let mut objects=BTreeMap::new();
        let mut expected=0u64;
        for j in (0..count).rev() {
            let key=if j==count-1 {u32::MAX} else {j+1};
            let values=[(0,65536,3),(16384,32768,2),(0,16384,3),
                        (65536,16384,if j%2==0 {u32::MAX} else {0})];
            for (offset,size,pages) in values {
                objects.insert((key,offset,size),(u32::MAX,pages));
            }
            expected+=u64::from(values.iter().map(|v|v.2).max().unwrap());
        }
        objects.insert((0,0,1),(5,0));
        FRESH.store(0,Relaxed);
        let observed=shared_pages(objects);
        let allocated=FRESH.load(Relaxed);
        assert_eq!(observed,expected);
        println!("objects={} fresh={allocated}",count+1);
        assert_eq!(allocated,0,"redundant grouping");
    }
    assert_eq!(shared_pages(BTreeMap::new()),0);
}
""")
