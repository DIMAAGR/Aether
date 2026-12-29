"""Mach region traversal with a bounded reply queue and no actual VM access."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


MEMORY = ROOT / "src/platforms/macos/memory"


def inspect_regions(body, jit):
    protection = (MEMORY / "protection.rs").read_text()
    region = (MEMORY / "regions.rs").read_text().split('unsafe extern "C" {', 1)[0]
    # Exercise both branches without enabling a process-wide JIT capability.
    if jit:
        region = region.replace('#[cfg(feature = "jit-publication")]', '#[cfg(all())]')
        region = region.replace('#[cfg(not(feature = "jit-publication"))]', '#[cfg(any())]')
    shared = f'mod shared {{ #[path="{ROOT / "src/shared/protection_display.rs"}"] pub mod protection_display; }}'
    pilot(FRESH_COUNTER + SHIM + shared + "\nmod protection {\nuse super::libc;\n" + protection +
          "\n}\nuse protection::*;\nmod regions {\n" + region + MACH + "\n}\n" + body)


SHIM = r"""
const PAGE: usize = 16384;
mod jit { pub const TAG:u32 = 17; }
#[allow(non_camel_case_types)]
mod libc {
    pub type c_int=i32;
    pub type c_uint=u32;
    pub type c_ushort=u16;
    pub type c_uchar=u8;
    pub type mach_port_t=u32;
    pub const PROT_NONE:i32=0;
    pub const PROT_READ:i32=1;
    pub const PROT_WRITE:i32=2;
    pub const PROT_EXEC:i32=4;
    pub const _SC_PAGESIZE:i32=29;
    pub unsafe fn sysconf(key:i32)->i64{
        assert_eq!(key,_SC_PAGESIZE);
        super::PAGE as i64
    }
}
"""

MACH = r"""
use super::libc;
use std::{collections::VecDeque,sync::Mutex};
#[allow(non_upper_case_globals)]
const mach_task_self_:u32=7;

// expected address, flavor, status, returned start, length, protection, tag
pub(super) type Reply = (u64,i32,i32,u64,u64,i32,u32);
static PLAN: Mutex<VecDeque<Reply>> = Mutex::new(VecDeque::new());
pub(super) fn plan(sequence:&[Reply]){
    let mut replies=PLAN.lock().unwrap();
    assert!(replies.is_empty());
    replies.extend(sequence.iter().copied());
}
pub(super) fn pending()->usize { PLAN.lock().unwrap().len() }
pub(super) fn discard_sentinel(){
    let mut replies=PLAN.lock().unwrap();
    if let Some(reply)=replies.pop_front(){assert_eq!(reply.2,1);}
    assert!(replies.is_empty());
}
unsafe fn mach_vm_region(task:u32,address:&mut u64,size:&mut u64,flavor:i32,
                         info:*mut i32,count:&mut u32,port:&mut u32)->i32{
    let (next,kind,status,base,bytes,bits,tag) = PLAN.lock().unwrap().pop_front()
        .expect("unexpected extra query");
    assert_eq!((task,*address,flavor,*count),(7,next,kind,9));
    if status==0 {
        *address=base;
        *size=bytes;
        *port=0;
        // Both real packed layouts start with protection. The extended
        // layout has the publication tag as its second 32-bit word.
        unsafe {
            info.write_unaligned(bits);
            if kind==13 { info.add(1).cast::<u32>().write_unaligned(tag); }
        }
    }
    status
}
"""


class MemoryDetails(unittest.TestCase):
    def test_point_without_vector(self):
        inspect_regions(r"""
use regions::{query,plan,pending};
fn main(){
    let p=PAGE as u64;
    let base=PAGE+123;
    plan(&[(p,9,0,0,2*p,3,0)]);
    let start=FRESH.load(Relaxed);
    let access=protection_at(base).unwrap().unwrap();
    let allocations=FRESH.load(Relaxed)-start;
    assert_eq!((access.read,access.write,access.execute),(true,true,false));
    plan(&[(p,9,1,0,0,0,0)]);
    assert_eq!(protection_at(base).unwrap(),None);
    plan(&[(p,9,0,p+16,p,1,0)]);
    assert_eq!(protection_at(base).unwrap(),None);
    plan(&[(p,9,0,p,16,3,0),(p+16,9,5,0,0,0,0)]);
    assert!(protection_at(base).is_err());
    let basic=(p,9,0,p,p,7,0);
    let extended=(p,13,0,p,p,7,jit::TAG);
    plan(&[basic,extended]);
    let rx=protection_at(base).unwrap().unwrap();
    assert_eq!((rx.read,rx.write,rx.execute),(true,false,true));
    plan(&[basic,(p,13,0,p,p,7,0)]);
    assert!(protection_at(base).unwrap().unwrap().violates_wx());
    plan(&[basic,(p,13,0,p+4,p,7,jit::TAG)]);
    assert!(protection_at(base).unwrap().unwrap().violates_wx());
    plan(&[basic,(p,13,5,0,0,0,0)]);
    assert!(protection_at(base).is_err());
    plan(&[basic,extended,(2*p,9,0,3*p,2*p,1,0)]);
    let all=protections(PAGE..4*PAGE).unwrap();
    assert_eq!(all.len(),2);
    assert_eq!(all[0].range,0..PAGE);
    assert!(all[0].jit && all[0].protection.violates_wx());
    assert_eq!(all[0].effective_protection(),rx);
    assert_eq!(all[1].range,2*PAGE..3*PAGE);
    assert!(all[1].protection.read && !all[1].jit);
    assert_eq!(pending(),0);
    println!("temporary allocations {allocations}");
    assert_eq!(allocations,0);
}
""", True)

    def test_progress_and_bounds(self):
        inspect_regions(r"""
use regions::{query,plan,pending};
use std::io::ErrorKind::{InvalidData,InvalidInput};
fn main(){
    assert!(query(usize::MAX,0).unwrap().is_empty());
    plan(&[(1,9,0,10,9,1,0)]);
    assert!(query(1,9).unwrap().is_empty());
    plan(&[(u64::MAX-1,9,0,u64::MAX-1,1,1,0)]);
    assert_eq!(query(usize::MAX-1,1).unwrap()[0].range,0..1);
    plan(&[(0,9,0,0,PAGE as u64,7,0)]);
    let raw=protection_at(0).unwrap();
    assert!(raw.unwrap().violates_wx());
    // A finite sentinel ends a stale loop on the original implementation.
    let mut bad=Vec::new();
    for (base,len) in [(8,0),(4,4),(10,0)] {
        plan(&[(8,9,0,base,len,1,0),(base+len,9,1,0,0,0,0)]);
        let result=query(8,8);
        bad.push((result.err().map(|e|e.kind()),pending()));
        regions::discard_sentinel();
    }
    assert_eq!(bad,[(Some(InvalidData),1);3]);
    assert_eq!(query(usize::MAX,1).unwrap_err().kind(),InvalidInput);
    assert_eq!(protection_at(usize::MAX).unwrap_err().kind(),InvalidInput);
    plan(&[(8,9,0,8,u64::MAX,1,0)]);
    assert_eq!(query(8,8).unwrap_err().kind(),InvalidData);
    assert_eq!(pending(),0);
}
""", False)
