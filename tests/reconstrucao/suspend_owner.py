"""AET-165. Per-endpoint name lookups, failure ownership and isolated IOKit proof."""
import json
import re
import select
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

from .selecao import ROOT, pilot

OWNER = ROOT / "src/subsystems/android/suspend_blocker.rs"


def synthetic(body):
    source = OWNER.read_text()
    using = "collections::BTreeSet"
    assert source.count(using) == 1
    source = source.replace(using, "collections::BTreeSet as Tree")
    pilot(r"""
mod platforms {pub mod idle_sleep {
    use std::io;
    use std::sync::atomic::{AtomicBool,AtomicUsize,Ordering::Relaxed};
    pub static FAIL:AtomicBool=AtomicBool::new(false);
    pub static LIVE:AtomicUsize=AtomicUsize::new(0);
    pub static OPEN:AtomicUsize=AtomicUsize::new(0);
    pub static CLOSE:AtomicUsize=AtomicUsize::new(0);
    pub struct IdleSleepAssertion(bool);
    impl IdleSleepAssertion {
        pub fn acquire()->io::Result<Self>{
            OPEN.fetch_add(1,Relaxed);
            if FAIL.load(Relaxed) {return Err(io::ErrorKind::PermissionDenied.into())}
            assert_eq!(LIVE.fetch_add(1,Relaxed),0);
            Ok(Self(true))
        }
        pub fn release(&mut self)->io::Result<()>{
            assert!(self.0);
            CLOSE.fetch_add(1,Relaxed);
            if FAIL.load(Relaxed) {return Err(io::ErrorKind::Interrupted.into())}
            assert_eq!(LIVE.fetch_sub(1,Relaxed),1);
            self.0=false;
            Ok(())
        }
    }
    impl Drop for IdleSleepAssertion {
        fn drop(&mut self){if self.0 {self.release().unwrap()}}
    }
}}
mod owner {
""" + source + r"""
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static SEARCH:AtomicUsize=AtomicUsize::new(0);
static FIRST:AtomicUsize=AtomicUsize::new(0);
static POP:AtomicUsize=AtomicUsize::new(0);
fn counts()->[usize;3]{[SEARCH.swap(0,Relaxed),FIRST.swap(0,Relaxed),POP.swap(0,Relaxed)]}
#[derive(Default)]
struct BTreeSet<T>(Tree<T>);
impl BTreeSet<Vec<u8>>{
    fn len(&self)->usize{self.0.len()}
    fn is_empty(&self)->bool{self.0.is_empty()}
    fn insert(&mut self,v:Vec<u8>)->bool{self.0.insert(v)}
    fn contains(&self,n:&[u8])->bool{SEARCH.fetch_add(1,Relaxed);self.0.contains(n)}
    fn remove(&mut self,n:&[u8])->bool{SEARCH.fetch_add(1,Relaxed);self.0.remove(n)}
    fn first(&self)->Option<&Vec<u8>>{FIRST.fetch_add(1,Relaxed);self.0.first()}
    fn pop_first(&mut self)->Option<Vec<u8>>{POP.fetch_add(1,Relaxed);self.0.pop_first()}
}
pub fn run(){
    use crate::platforms::idle_sleep::{FAIL,LIVE,OPEN,CLOSE};
    use io::ErrorKind::*;
    let mut s=SuspendBlockers::default();
""" + body + r"""
}}
fn main(){owner::run()}
""")


def observe(pid, expected):
    deadline = time.monotonic() + 3
    while True:
        data = subprocess.check_output(["/usr/bin/pmset", "-g", "assertions"], timeout=2, text=True)
        owned = []
        for line in data.splitlines():
            if f"pid {pid}(" not in line or "Aether SystemServer partial wake lock" not in line:
                continue
            match = re.search(r"\[(0x[0-9a-fA-F]+)\].*\bPreventUserIdleSystemSleep\b", line)
            if not match:
                raise AssertionError("unexpected fixture assertion shape")
            owned.append(match[1])
        if len(owned) == expected:
            return owned
        if time.monotonic() >= deadline:
            raise AssertionError(f"expected {expected}, observed {len(owned)} assertions")
        time.sleep(0.025)


class SuspendOwner(unittest.TestCase):
    def test_release_cost(self):
        synthetic(r"""
    let mut visits=vec![];
    for (first,last) in [(&b"A"[..],&b""[..]),(b"",b"B")] {
        s.change(true,first).unwrap();
        s.change(true,last).unwrap();
        counts();
        s.change(false,first).unwrap();
        visits.push(counts());
        assert_eq!(s.names.len(),1);
        assert_eq!(s.change(false,b"absent").unwrap_err().kind(),InvalidInput);
        visits.push(counts());
        assert_eq!(LIVE.load(Relaxed),1);
        s.change(false,last).unwrap();
        visits.push(counts());
        assert_eq!(LIVE.load(Relaxed),0);
    }
    eprintln!("keyed, first, pop {visits:?}");
    for [keyed,first,pop] in visits {
        assert_eq!(keyed+first,1);
        assert!(pop<=first);
    }
""")

    def test_failure_ownership(self):
        synthetic(r"""
    assert_eq!(LIVE.load(Relaxed),0);
    s.change(false,b"").unwrap();
    for bad in [&[0u8][..],&[1;256]] {
        assert_eq!(s.change(true,bad).unwrap_err().kind(),InvalidInput);
    }
    assert_eq!(OPEN.load(Relaxed),0);
    for name in [&b""[..],&[1;255]] {
        FAIL.store(true,Relaxed);
        assert_eq!(s.change(true,name).unwrap_err().kind(),PermissionDenied);
        assert!(s.assertion.is_none() && s.names.len()==0);
        FAIL.store(false,Relaxed);
        s.change(true,name).unwrap();
        s.change(true,name).unwrap();
        if !name.is_empty(){s.change(false,b"").unwrap()}
        FAIL.store(true,Relaxed);
        assert_eq!(s.change(false,name).unwrap_err().kind(),Interrupted);
        assert!(s.names.contains(name) && s.assertion.is_some());
        assert_eq!(LIVE.load(Relaxed),1);
        FAIL.store(false,Relaxed);
        s.change(false,name).unwrap();
        assert!(s.assertion.is_none() && s.names.len()==0);
    }
    assert_eq!(OPEN.load(Relaxed),4);
    assert_eq!(CLOSE.load(Relaxed),4);
    for i in 1..=64 {s.change(true,&[i]).unwrap()}
    s.change(true,&[1]).unwrap();
    assert_eq!(s.change(true,b"").unwrap_err().kind(),WouldBlock);
    assert_eq!(OPEN.load(Relaxed),5);
    for i in 1..=63 {s.change(false,&[i]).unwrap()}
    assert_eq!(CLOSE.load(Relaxed),4);
    drop(s);
    assert_eq!(LIVE.load(Relaxed),0);
    assert_eq!(CLOSE.load(Relaxed),5);
""")

    @unittest.skipUnless(sys.platform == "darwin", "native IOKit proof requires Darwin")
    def test_native_lifetime(self):
        mac = ROOT / "src/platforms/macos"
        native = "mod platforms {\n" + "".join(
            f'#[path={json.dumps(str(mac / (name + ".rs")))}] pub mod {name};\n'
            for name in ("core_foundation", "idle_sleep")
        ) + "}\n" + f'#[path={json.dumps(str(OWNER))}] mod owner;\n'
        native += r"""
fn checkpoint(){
    use std::io::Write;
    println!("ready");
    std::io::stdout().flush().unwrap();
    let mut line=String::new();
    assert!(std::io::stdin().read_line(&mut line).unwrap()>0);
}
fn main(){
    let mut s=owner::SuspendBlockers::default();
    checkpoint();
    for (acquire,name) in [(true,&b"a"[..]),(true,b"a"),(true,b"b"),(true,b""),
                           (false,b"a"),(false,b"b"),(false,b""),(true,b"new")]{
        s.change(acquire,name).unwrap();
        checkpoint();
    }
    drop(s);
    checkpoint();
}
"""
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "owner.rs").write_text(native)
            subprocess.run(["rustc", "--edition", "2024", "-A", "dead-code", "owner.rs"],
                           cwd=tmp, check=True)
            with subprocess.Popen(["./owner"], cwd=tmp, stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, text=True) as child:
                observed = []
                try:
                    previous = []
                    for expected in [0, 1, 1, 1, 1, 1, 1, 0, 1, 0]:
                        self.assertTrue(select.select([child.stdout], [], [], 5)[0])
                        self.assertEqual(child.stdout.readline(), "ready\n")
                        owned = observe(child.pid, expected)
                        if previous and owned:
                            self.assertEqual(previous, owned)
                        previous = owned
                        observed.append(len(owned))
                        child.stdin.write("next\n")
                        child.stdin.flush()
                    self.assertEqual(child.wait(timeout=3), 0)
                finally:
                    if child.poll() is None:
                        child.kill()
                print("native assertions", observed)
