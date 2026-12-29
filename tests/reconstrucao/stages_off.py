"""AET-244. Instrument the actual dispatchers without opening a session or log."""
import subprocess
import tempfile
import unittest
from pathlib import Path

from .allocations import FRESH_COUNTER
from .selecao import ROOT


def probe(body, telemetry):
    source = (ROOT / "src/platforms/macos/stages.rs").read_text().split("#[cfg(test)]")[0]
    # Count calls at their actual use, not at the entry of the event wrapper.
    for needle, counter in [
        ("ON.load(Ordering::Relaxed)", "LOADS"),
        ("DESTINATION\n            .try_with", "TLS"),
        ("OUTPUT.lock()", "LOCKS"),
    ]:
        assert needle in source, needle
        if counter == "TLS":
            source = source.replace(needle, "crate::TLS.fetch_add(1,crate::Relaxed); " + needle)
        else:
            source = source.replace(needle, "{crate::"+counter+".fetch_add(1, crate::Relaxed); "+needle+"}")
    code = FRESH_COUNTER + r"""
static TLS:AtomicUsize=AtomicUsize::new(0);
static LOADS:AtomicUsize=AtomicUsize::new(0);
static LOCKS:AtomicUsize=AtomicUsize::new(0);
static CLOCKS:AtomicUsize=AtomicUsize::new(0);
mod process {
    pub enum Clock { Monotonic, Realtime, ThreadCpuTime }
    pub fn clock_ns(_:Clock)->std::io::Result<i64>{
        Ok(crate::CLOCKS.fetch_add(1,crate::Relaxed) as i64)
    }
}
mod stages {
""" + source + r"""
    pub fn records()->usize { OUTPUT.lock().unwrap().records }
}
use stages::*;
use std::{cell::Cell, rc::Rc, panic::Location};
#[derive(Default)]
struct Seen(Cell<usize>);
#[cfg(feature="telemetry")]
impl stages::routing::Sink for Seen {
    fn timed(&self,_:&'static str,_:&'static Location<'static>,bytes:u64,work:&mut dyn FnMut()){
        self.0.set(self.0.get()+1);
        if bytes==9 { work(); work(); }
    }
    fn mark(&self,_:&'static str,_:&'static Location<'static>){self.0.set(self.0.get()+1);}
}
""" + body
    with tempfile.TemporaryDirectory() as directory:
        Path(directory,"pilot.rs").write_text("#![allow(dead_code, unused_imports)]\n"+code)
        flags = ["--cfg", 'feature="telemetry"'] if telemetry else []
        subprocess.run(["rustc","--edition=2024",*flags,"pilot.rs"],cwd=directory,check=True)
        subprocess.run(["./pilot"],cwd=directory,check=True,timeout=10)


class StagesOff(unittest.TestCase):
    def test_disabled(self):
        for telemetry in (False, True):
            probe(r"""
fn main(){
    let text=String::from("borrow");
    let mut calls=0;
    FRESH.store(0,Relaxed);
    for _ in 0..128 {
        assert_eq!(timed("borrow",||{calls+=1;text.as_str()}),"borrow");
        let value:Result<(),u8>=timed_bytes("error",9,||{calls+=1;Err(3)});
        assert_eq!(value,Err(3));
        mark("point");
    }
    let counts=(TLS.load(Relaxed),LOADS.load(Relaxed),CLOCKS.load(Relaxed),LOCKS.load(Relaxed),FRESH.load(Relaxed));
    assert_eq!((calls,records()),(256,0));
    #[cfg(feature="telemetry")] {
        let seen=Rc::new(Seen::default());
        let before=TLS.load(Relaxed);
        stages::routing::scoped(seen.clone(),||{
            assert_eq!(timed("fallback",||{calls+=1;text.as_str()}),"borrow");
            assert_eq!(timed_bytes("twice",9,||{calls+=1;42}),42);
            mark("visible");
        });
        assert_eq!((calls,seen.0.get(),TLS.load(Relaxed)-before),(258,3,3));
        assert!(!enabled());
    }
    println!("telemetry={} tls/loads/clocks/locks/fresh={counts:?}",cfg!(feature="telemetry"));
    assert_eq!(counts,(0,384,0,0,0));
}
""",telemetry)

    def test_concurrent(self):
        probe(r"""
fn main(){
    use stages::routing::scoped;
    use std::panic::{catch_unwind,AssertUnwindSafe};
    let parent=Rc::new(Seen::default());
    let nested=Rc::new(Seen::default());
    let barrier=std::sync::Barrier::new(2);
    std::thread::scope(|pool|{
        let other=pool.spawn(|| {
            let local=Rc::new(Seen::default());
            scoped(local.clone(),||{
                barrier.wait();
                barrier.wait();
                mark("last thread");
            });
            assert_eq!(local.0.get(),1);
        });
        scoped(parent.clone(),||{
            barrier.wait();
            assert!(!enabled());
            assert!(catch_unwind(AssertUnwindSafe(||scoped(nested.clone(),||{
                mark("nested");
                panic!("intentional unwind");
            }))).is_err());
            mark("restored");
        });
        mark("no inheritance");
        barrier.wait();
        other.join().unwrap();
    });
    assert_eq!((parent.0.get(),nested.0.get(),records()),(1,1,0));
    let last=TLS.load(Relaxed);
    mark("no observers");
    let quiet=TLS.load(Relaxed)-last;
    scoped(parent.clone(),||{
        enable();
        enable();
        assert!(enabled());
        mark("local before v1");
    });
    assert!(enabled());
    assert_eq!((parent.0.get(),records()),(2,1));
    let only=TLS.load(Relaxed);
    mark("v1 after v2");
    assert_eq!((records(),CLOCKS.load(Relaxed)),(2,3));
    assert_eq!((quiet,TLS.load(Relaxed)-only),(0,0));
}
""",True)
