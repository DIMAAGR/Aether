"""AET-165. Observable ownership with deterministic host failures."""
import json
import unittest

from .selecao import ROOT, pilot


def inspect_owner(body):
    path = ROOT / "src/subsystems/android/suspend_blocker.rs"
    pilot(r"""
mod platforms {pub mod idle_sleep {
    use std::{io, sync::atomic::{AtomicBool,AtomicUsize,Ordering::Relaxed}};
    pub static FAIL:AtomicBool=AtomicBool::new(false);
    pub static LIVE:AtomicUsize=AtomicUsize::new(0);
    pub static CALLS:AtomicUsize=AtomicUsize::new(0);
    pub struct IdleSleepAssertion(bool);
    impl IdleSleepAssertion {
        pub fn acquire()->io::Result<Self>{
            CALLS.fetch_add(1,Relaxed);
            if FAIL.load(Relaxed) {return Err(io::ErrorKind::PermissionDenied.into())}
            LIVE.fetch_add(1,Relaxed);
            Ok(Self(true))
        }
        pub fn release(&mut self)->io::Result<()>{
            assert!(self.0);
            CALLS.fetch_add(1,Relaxed);
            if FAIL.load(Relaxed) {return Err(io::ErrorKind::Interrupted.into())}
            assert!(LIVE.fetch_sub(1,Relaxed)>0);
            self.0=false;
            Ok(())
        }
    }
    impl Drop for IdleSleepAssertion {
        fn drop(&mut self){if self.0 {self.release().unwrap()}}
    }
}}
""" + f"#[path={json.dumps(str(path))}] mod owner;" + r"""
use owner::{ObservedBlockers,Observation};
use platforms::idle_sleep::*;
use std::{cell::RefCell,io::ErrorKind::*,sync::atomic::Ordering::Relaxed};
type Row=(u64,usize,usize,bool,usize);
fn observe(rows:&RefCell<Vec<Row>>)->impl FnMut(Observation) + '_ {
    move |o| rows.borrow_mut().push((o.generation,o.consumers,o.resources,o.closed,LIVE.load(Relaxed)))
}
fn main(){
    let rows=RefCell::new(Vec::new());
    let mut a=ObservedBlockers::new(observe(&rows));
""" + body + r"""
    assert_eq!(LIVE.load(Relaxed),0);
}
""")


class SuspendInspection(unittest.TestCase):
    def test_lifecycle(self):
        inspect_owner(r"""
    for _ in 0..100 { assert_eq!(*rows.borrow(),[(0,0,0,false,0)]); }
    assert_eq!(CALLS.load(Relaxed),0);
    for (on,key) in [(true,"A"),(true,"A"),(true,"B"),(false,"A"),(false,"B"),
                     (true,"B"),(false,"B")] { a.change(on,key.as_bytes()).unwrap(); }
    drop(a);
    assert_eq!(CALLS.load(Relaxed),4);
    assert_eq!(*rows.borrow(),[(0,0,0,false,0),(1,1,1,false,1),(1,2,1,false,1),
                (1,1,1,false,1),(1,0,0,false,0),(2,1,1,false,1),(2,0,0,false,0),(2,0,0,true,0)]);
""")

    def test_failures(self):
        inspect_owner(r"""
    a.change(false,b"").unwrap();
    assert_eq!(a.change(true,&[0]).unwrap_err().kind(),InvalidInput);
    FAIL.store(true,Relaxed);
    assert_eq!(a.change(true,b"").unwrap_err().kind(),PermissionDenied);
    FAIL.store(false,Relaxed);
    a.change(true,b"").unwrap();
    FAIL.store(true,Relaxed);
    assert_eq!(a.change(false,b"").unwrap_err().kind(),Interrupted);
    assert_eq!(LIVE.load(Relaxed),1);
    assert_eq!(*rows.borrow(),[(0,0,0,false,0),(1,1,1,false,1)]);
    FAIL.store(false,Relaxed);
    a.change(false,b"").unwrap();
    for n in 1..=64 { a.change(true,&[n]).unwrap(); }
    a.change(true,&[64]).unwrap();
    assert_eq!(a.change(true,b"").unwrap_err().kind(),WouldBlock);
    assert_eq!(rows.borrow().len(),67);
    assert_eq!(rows.borrow()[66],(2,64,1,false,1));
    drop(a);
    assert_eq!(rows.borrow()[67],(2,0,0,true,0));
    assert_eq!(CALLS.load(Relaxed),6);
""")

    def test_endpoint_drop(self):
        inspect_owner(r"""
    let other=RefCell::new(Vec::new());
    let endpoint=||->std::io::Result<()> {
        let mut b=ObservedBlockers::new(observe(&other));
        a.change(true,b"x")?;
        b.change(true,b"x")?;
        b.change(false,b"unknown")
    };
    let mut run=endpoint;
    assert_eq!(run().unwrap_err().kind(),InvalidInput);
    assert_eq!(*other.borrow(),[(0,0,0,false,0),(1,1,1,false,2),(1,0,0,true,1)]);
    assert_eq!(*rows.borrow(),[(0,0,0,false,0),(1,1,1,false,1)]);
    drop(a);
    assert_eq!(rows.borrow()[2],(1,0,0,true,0));
    assert_eq!(CALLS.load(Relaxed),4);
    let failed=RefCell::new(Vec::new());
    let mut c=ObservedBlockers::new(observe(&failed));
    c.change(true,b"active").unwrap();
    FAIL.store(true,Relaxed);
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||drop(c))).is_err());
    assert_eq!(*failed.borrow(),[(0,0,0,false,0),(1,1,1,false,1)]);
    // Synthetic destructor failed. It intentionally leaves one outstanding resource.
    assert_eq!(LIVE.swap(0,Relaxed),1);
""")
