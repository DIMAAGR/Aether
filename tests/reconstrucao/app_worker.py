"""Exercise stdin ownership with local Unix channels and no application process."""
import unittest
from textwrap import dedent

from .constant_modules import ACTIVITY_CONTRACT
from .selecao import ROOT, function, pilot
from .cancel import poll_impl

SOURCE = ROOT / "src/core/app/activity/app_worker.rs"

FIXTURE = f"mod core {{ pub mod contracts {{ {ACTIVITY_CONTRACT} }} }}" + r"""
use std::{
    fs::File,
    io::{self, Read, Write, ErrorKind},
    os::{fd::{AsFd, BorrowedFd, OwnedFd}, unix::net::UnixStream},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    time::Duration,
};
static COPIES: AtomicUsize = AtomicUsize::new(0);
static FAIL: AtomicBool = AtomicBool::new(false);
static STOPPED: AtomicUsize = AtomicUsize::new(0);
trait Counted {
    fn counted_copy(self) -> io::Result<OwnedFd>;
}
impl Counted for BorrowedFd<'_> {
    fn counted_copy(self) -> io::Result<OwnedFd> {
        COPIES.fetch_add(1, Relaxed);
        if FAIL.load(Relaxed) {return Err(ErrorKind::Other.into())}
        self.try_clone_to_owned()
    }
}
struct Child {stdin:Option<UnixStream>,dead:bool,probes:usize}
impl Child {
    fn id(&self)->u32 {7}
    fn try_wait(&mut self)->io::Result<Option<i32>> {
        self.probes+=1;
        Ok(self.dead.then_some(1))
    }
}
struct Running(Child);
""" + poll_impl("i32") + r"""
struct Worker {sequence:u64,child:Running}
fn channel()->io::Result<(Worker,UnixStream)> {
    COPIES.store(0,Relaxed);
    let (input,peer)=UnixStream::pair()?;
    peer.set_read_timeout(Some(Duration::from_secs(1)))?;
    Ok((Worker {sequence:2,child:Running(Child{stdin:Some(input),dead:false,probes:0})},peer))
}
struct VisualHost;
const WAIT:Duration=Duration::from_secs(1);
struct AdmittedApp;
struct FinishRequest;
struct Start {
    pid:u32,
    start_seq:i64,
    background:bool,
    wake:Option<Box<dyn FnOnce()->io::Result<()>>>,
}
fn launch(background:bool)->Start {Start{pid:7,start_seq:2,background,wake:None}}
impl Start {
    fn serve_visual(self,connect:impl FnOnce()->io::Result<VisualHost>,_:AdmittedApp,
        _:Duration,_:Duration,ready:impl FnOnce(FinishRequest)->io::Result<()>)->io::Result<()> {
        connect()?;
        ready(FinishRequest)?;
        assert_eq!(self.wake.is_some(),self.background);
        if let Some(wake)=self.wake {wake()?;}
        Ok(())
    }
}
impl Worker {
    fn stop_after_drain(&mut self,_:())->io::Result<()> {
        STOPPED.fetch_add(1,Relaxed);
        Ok(())
    }
    fn explain(&self,error:io::Error)->io::Error {error}
}
fn received(peer:&mut UnixStream)->io::Result<Vec<u8>> {
    let mut data=Vec::new();
    peer.read_to_end(&mut data)?;
    Ok(data)
}
"""


def run(body):
    processes = SOURCE.with_name("processes")
    text = (processes / "mod.rs").read_text().replace("pub(super) fn", "fn")
    start = text.index("impl Worker {")
    first = dedent(text[text.index("    fn require_live(", start):text.index("    /// QuickCore owns", start)])
    second = dedent(text[text.index("    fn serve(", text.index("impl Worker {", start + 1)):
                         text.index("    /// The channels close")])
    methods = (first + second).replace(".try_clone_to_owned()", ".counted_copy()")
    companions = (processes / "companions.rs").read_text()
    call = next(line.strip() for line in companions.splitlines() if "worker.release_activity(|_| Ok(()))" in line)
    flag = next(line for line in SOURCE.read_text().splitlines() if line.startswith("const RUN_ACTIVITY:"))
    pilot(FIXTURE + flag + "impl Worker {" + methods + "}" + body.replace("RELEASE;", call))


class AppWorker(unittest.TestCase):
    def test_applied_limit(self):
        source = (SOURCE.with_name("processes") / "mod.rs").read_text()
        killed = function(source, "killed")
        start = source.index("    pub(super) fn explain(")
        explain = function(dedent(source[start:source.index("\n}", start)]), "explain")
        pilot(r"""
use std::{io, time::Duration};
const KILLED: &str = "killed";
const ENDED: &str = "ended";
struct Worker { child: (u64,), limit_mb: Option<u32> }
fn memory_limit() -> io::Result<u32> { Ok(4096) }
mod process {
    pub enum Ending { Killed(Option<u64>), Exited(i32) }
    pub fn ending(peak: &u64, _: std::time::Duration) -> Option<Ending> {
        Some(Ending::Killed(Some(*peak)))
    }
}
""" + killed.replace("pub(super) fn", "fn") + "impl Worker {" +
              explain.replace("pub(super) fn", "fn") + r"""
}
fn main() {
    for (peak,limit,expected) in [
        (2031, Some(2048), "pico de 2031 MB"),
        (2032, Some(2048), "limite de 2048 MB"),
        (2048, None, "pico de 2048 MB"),
        (u64::MAX, Some(2048), "limite de 2048 MB"),
    ] {
        let worker = Worker { child: (peak,), limit_mb: limit };
        let error = worker.explain(io::ErrorKind::NotConnected.into());
        assert_eq!(error.kind(), io::ErrorKind::NotConnected);
        assert!(error.to_string().contains(expected), "{error}");
    }
}
""")

    def test_companion_release(self):
        run(r"""
fn main()->io::Result<()> {
    let (mut dead,_)=channel()?;
    dead.child.0.dead=true;
    assert_eq!(dead.release_activity(|_|panic!("unexpected delivery")).unwrap_err().kind(),ErrorKind::NotConnected);
    assert!(dead.child.0.stdin.is_some());
    let (mut worker,mut peer)=channel()?;
    RELEASE;
    assert_eq!(worker.child.0.probes,1);
    assert_eq!(received(&mut peer)?,b"R");
    assert_eq!(worker.release_activity(|_|panic!("replay")).unwrap_err().kind(),ErrorKind::BrokenPipe);
    assert_eq!(COPIES.load(Relaxed),0,"unused companion writer");
    Ok(())
}
""")

    def test_visual_handoff(self):
        run(r"""
fn main()->io::Result<()> {
    for (wire, signed) in [(0,0), (u64::MAX,-1), (3,2)] {
        let (mut worker,mut peer)=channel()?;
        worker.sequence=wire;
        let mut start=launch(false);
        start.start_seq=signed;
        let error=worker.serve(start,AdmittedApp,|| panic!("unexpected host"),WAIT,
            WAIT,|_,_,_|panic!("unexpected handoff")).unwrap_err();
        assert_eq!(error.kind(),ErrorKind::PermissionDenied);
        assert!(received(&mut peer)?.is_empty());
    }
    for background in [false,true] {
        let (worker,mut peer)=channel()?;
        let mut writer=None;
        worker.serve(launch(background),AdmittedApp,|| Ok(VisualHost),WAIT,
            WAIT,|pid,_,file| {
                assert_eq!(pid,7);
                peer.set_nonblocking(true)?;
                assert_eq!(peer.read(&mut [0]).unwrap_err().kind(),ErrorKind::WouldBlock);
                peer.set_nonblocking(false)?;
                writer=Some(file);
                Ok(())
            })?;
        let mut file=writer.unwrap();
        file.write_all(b"x")?;
        drop(file);
        assert_eq!(received(&mut peer)?,b"Rx");
        assert_eq!(COPIES.load(Relaxed),1);
    }
    let (worker,mut peer)=channel()?;
    let err=worker.serve(launch(false),AdmittedApp,|| Ok(VisualHost),WAIT,
        WAIT,|_,_,_|Err(ErrorKind::PermissionDenied.into())).unwrap_err();
    assert_eq!(err.kind(),ErrorKind::PermissionDenied);
    assert!(received(&mut peer)?.is_empty());
    FAIL.store(true,Relaxed);
    let (worker,mut peer)=channel()?;
    let err=worker.serve(launch(false),AdmittedApp,|| Ok(VisualHost),WAIT,
        WAIT,|_,_,_|panic!("missing transfer")).unwrap_err();
    assert_eq!(err.kind(),ErrorKind::Other);
    assert!(received(&mut peer)?.is_empty());
    assert_eq!(STOPPED.load(Relaxed),2);
    let (mut worker,mut peer)=channel()?;
    let err=worker.release_activity(|_|Err(ErrorKind::PermissionDenied.into())).unwrap_err();
    assert!(received(&mut peer)?.is_empty());
    assert_eq!(err.kind(),ErrorKind::PermissionDenied,"unnecessary copy masked callback refusal");
    assert_eq!(COPIES.load(Relaxed),0);
    Ok(())
}
""")
