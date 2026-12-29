"""AET-165. Count outstanding requested bytes with a live endpoint and no host I/O."""
import unittest

from .selecao import pilot
from .suspend_owner import OWNER


def measure(body):
    source = OWNER.read_text()
    # Make the controlled calls inside the module, without making trim public.
    pilot(r"""
use std::{alloc::{GlobalAlloc, Layout, System}, sync::atomic::{AtomicIsize,Ordering::Relaxed}};
struct Balance;
#[global_allocator]
static ALLOC:Balance=Balance;
static BYTES:AtomicIsize=AtomicIsize::new(0);
fn balance()->isize { BYTES.load(Relaxed) }

// SAFETY: forward the complete allocation and its matching layout to System.
// Count only non-null results. Atomic accounting does not allocate or inspect data.
unsafe impl GlobalAlloc for Balance {
    unsafe fn alloc(&self,layout:Layout)->*mut u8 {
        let p=unsafe{System.alloc(layout)};
        if !p.is_null(){BYTES.fetch_add(layout.size() as isize,Relaxed);}
        p
    }
    unsafe fn dealloc(&self,p:*mut u8,layout:Layout){
        BYTES.fetch_sub(layout.size() as isize,Relaxed);
        unsafe{System.dealloc(p,layout)}
    }
}
mod platforms {pub mod idle_sleep {
    use std::{io,sync::atomic::{AtomicBool,AtomicUsize,Ordering::Relaxed}};
    pub static CALLS:AtomicUsize=AtomicUsize::new(0);
    pub static FAIL:AtomicBool=AtomicBool::new(false);
    pub struct IdleSleepAssertion;
    impl IdleSleepAssertion {
        pub fn acquire()->io::Result<Self>{CALLS.fetch_add(1,Relaxed);Ok(Self)}
        pub fn release(&mut self)->io::Result<()>{
            CALLS.fetch_add(1,Relaxed);
            if FAIL.load(Relaxed){Err(io::ErrorKind::Interrupted.into())}else{Ok(())}
        }
    }
}}
mod owner {
""" + source + r"""
pub fn check(){
    use crate::{balance,Relaxed,platforms::idle_sleep::{CALLS,FAIL}};
    use std::cell::Cell;
    let start=balance();
""" + body + r"""
}}
fn main(){owner::check()}
""")


class SuspendTrim(unittest.TestCase):
    def test_capacity(self):
        measure(r"""
let mut owner=SuspendBlockers::default();
let mut residue=[0;3];
for (index,n) in [1u8,64,1].into_iter().enumerate() {
    for key in 1..=n {owner.change(true,&[key]).unwrap();}
    assert!(balance()>start);
    for key in 1..=n {owner.change(false,&[key]).unwrap();}
    residue[index]=balance()-start;
    assert_eq!(CALLS.load(Relaxed),2*(index+1));
}
std::hint::black_box(&owner);
eprintln!("bytes before closing endpoint={residue:?}");
assert_eq!(residue,[0,0,0]);
""")

    def test_observed(self):
        measure(r"""
let last=Cell::new(None);
let rows=Cell::new(0);
let mut endpoint=ObservedBlockers::new(|r|{last.set(Some(r));rows.set(rows.get()+1)});
assert_eq!(last.get().unwrap().generation,0);
assert_eq!(balance(),start);
endpoint.change(true,b"").unwrap();
endpoint.change(true,b"other").unwrap();
endpoint.change(false,b"other").unwrap();
let active=last.get().unwrap();
assert_eq!((active.consumers,active.resources,active.generation),(1,1,1));
FAIL.store(true,Relaxed);
assert_eq!(endpoint.change(false,b"").unwrap_err().kind(),io::ErrorKind::Interrupted);
assert_eq!(last.get(),Some(active));
assert_eq!(rows.get(),4);
FAIL.store(false,Relaxed);
endpoint.change(false,b"").unwrap();
let residual=balance()-start;
endpoint.change(true,b"new").unwrap();
assert_eq!(last.get().unwrap().generation,2);
endpoint.change(false,b"new").unwrap();
let idle=last.get().unwrap();
assert_eq!((idle.consumers,idle.resources,idle.closed),(0,0,false));
assert_eq!(rows.get(),7);
assert_eq!(CALLS.load(Relaxed),5);
let second=balance()-start;
std::hint::black_box(&endpoint);
eprintln!("after retry={residual} after reactivation={second}");
assert_eq!((residual,second),(0,0));
""")

    def test_decision(self):
        measure(r"""
let mut owner=SuspendBlockers::default();
assert!(owner.trim());
assert_eq!(CALLS.load(Relaxed),0);
owner.change(true,b"A").unwrap();
owner.change(true,b"B").unwrap();
assert!(!owner.trim());
owner.change(false,b"A").unwrap();
assert!(!owner.trim());
assert_eq!(CALLS.load(Relaxed),1);
FAIL.store(true,Relaxed);
assert!(owner.change(false,b"B").is_err());
assert!(!owner.trim());
assert_eq!(CALLS.load(Relaxed),2);
FAIL.store(false,Relaxed);
owner.change(false,b"B").unwrap();
assert!(owner.trim() && owner.trim());
assert_eq!(CALLS.load(Relaxed),3);
assert_eq!(balance(),start);
""")
