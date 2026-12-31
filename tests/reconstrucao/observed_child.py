"""AET-248. Run the Core guards against deterministic child and thread failures."""
import unittest

from .selecao import ROOT, pilot


def services_source():
    services = ROOT / "src/core/services"
    guard = (services / "supervision.rs").read_text().replace(
        "use std::{io, process::Child};", "use std::io; use crate::Child;")
    observed = (services / "concurrency/observation.rs").read_text()
    guard = guard.replace("std::process::ExitStatus", "crate::Status")
    observed = observed.replace("std::process::ExitStatus", "crate::Status")
    observed = observed.replace("std::process::Child", "crate::Child")
    return ("mod core {pub mod services {pub mod supervision {\n" + guard
            + "\n} pub mod concurrency {\n" + observed + "\n}}\n")


class ObservedChild(unittest.TestCase):
    def test_adapter_ownership(self):
        source = (ROOT / "src/core/app/activity/session/collection.rs").read_text()
        self.assertNotIn("std::process::Child", source)
        self.assertNotIn("std::thread::spawn", source)
        self.assertIn("ObservedChild<3>", source)
        self.assertLess(source.index("ObservedChild::new"), source.index("drop(command)"))

    def test_partial_and_wait_failure(self):
        core = services_source().replace("std::thread::Builder::new()", "crate::Builder")
        pilot(PEERS + core + CASES + "\n}\nfn main(){core::check()}")

    def test_native_eof_and_explicit_exit(self):
        self.native(NATIVE)

    def test_scoped_failures(self):
        self.native(SCOPED)

    def native(self, case):
        services = ROOT / "src/core/services"
        pilot(f'''mod core {{
            pub mod contracts {{
                #[path="{services.parent}/contracts/completion.rs"] pub mod completion;
            }}
            pub mod services {{
                #[path="{services}/supervision.rs"] pub mod supervision;
                #[path="{services}/concurrency/mod.rs"] pub mod concurrency;
            }}
        ''' + case + "\n}\nfn main(){core::check().unwrap()}")


SCOPED = r"""
use services::concurrency::collect_scoped;
use std::{io,thread,sync::atomic::{AtomicUsize,Ordering}};
pub fn check()->io::Result<()> {
    let completed=AtomicUsize::new(0);
    for panic in [false,true] {
        let error=thread::scope(|scope| {
            let launch=||thread::Builder::new().spawn_scoped(scope,|| {
                completed.fetch_add(1,Ordering::Relaxed);
                if panic {panic!("declared scoped supervisor failure")}
                Err(io::ErrorKind::UnexpectedEof.into())
            }).unwrap();
            collect_scoped(Err(io::ErrorKind::BrokenPipe.into()),
                [("first",launch()),("second",launch())])
        }).unwrap_err();
        if panic {assert_eq!(error.to_string(),"first")}
        else {assert_eq!(error.kind(),io::ErrorKind::BrokenPipe)}
    }
    assert_eq!(completed.load(Ordering::Relaxed),4);
    Ok(())
}
"""


NATIVE = r"""
use services::concurrency::ObservedChild;
use std::{io::{self,Read},process::{Command,Stdio},sync::mpsc};
pub fn check()->io::Result<()> {
    let mut child=Command::new("/bin/sleep").env_clear().arg("8")
        .stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
    let mut output=child.stdout.take().unwrap();
    let (send,receive)=mpsc::channel();
    let mut scope=ObservedChild::<1>::new(child);
    scope.observe(move || {
        assert_eq!(output.read(&mut [0])?,0);
        send.send(()).unwrap();
        Ok(())
    })?;
    assert_eq!(scope.observe(||panic!("over capacity")).unwrap_err().kind(),
               io::ErrorKind::InvalidInput);
    let start=std::time::Instant::now();
    drop(scope);
    assert!(start.elapsed()<std::time::Duration::from_secs(6));
    receive.try_recv().unwrap();
    let child=Command::new("/bin/sh").env_clear().args(["-c","exit 17"]).spawn()?;
    let (status,readers)=ObservedChild::<3>::new(child).collect()?;
    assert_eq!(status.code(),Some(17));
    readers
}
"""


PEERS = r"""
use std::{io, sync::{Arc, Mutex, Condvar}, thread};
type State=Arc<(Mutex<Vec<&'static str>>,Condvar)>;
struct Child { state: State, alive: bool, fail: bool }
struct Status;
impl Child {
    fn kill(&mut self)->io::Result<()> {
        assert!(self.alive);
        self.state.0.lock().unwrap().push("kill"); Ok(())
    }
    fn wait(&mut self)->io::Result<Status> {
        if std::mem::take(&mut self.fail) {return Err(io::ErrorKind::Interrupted.into())}
        self.alive=false;
        self.state.0.lock().unwrap().push("wait");
        self.state.1.notify_all(); Ok(Status)
    }
    fn try_wait(&mut self)->io::Result<Option<Status>> {Ok((!self.alive).then_some(Status))}
}
thread_local!{static LEFT:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}
struct Builder;
impl Builder {
    fn spawn(self, f:impl FnOnce()->io::Result<()>+Send+'static)->io::Result<thread::JoinHandle<io::Result<()>>> {
        if LEFT.get()==0 {return Err(io::ErrorKind::WouldBlock.into())}
        LEFT.set(LEFT.get()-1);
        std::thread::Builder::new().spawn(f)
    }
}
"""

CASES = r"""
use super::*;
use services::concurrency::ObservedChild;
pub fn check(){
    for (slots,fail,abandon) in [(0,false,false),(1,false,false),(2,false,false),
                                (3,true,false),(3,false,true),(3,false,false)] {
        let state:State=Default::default();
        LEFT.set(slots);
        let start=||->io::Result<()>{
            let mut child=ObservedChild::<3>::new(Child{state:state.clone(),alive:true,fail});
            for index in 0..3 {
                let s=state.clone();
                child.observe(move || {
                    let (mut events,limit)=s.1.wait_timeout_while(s.0.lock().unwrap(),
                        std::time::Duration::from_secs(2),|e|!e.contains(&"wait")).unwrap();
                    assert!(!limit.timed_out());
                    events.push("done");
                    drop(events);
                    if slots==3 && !fail && !abandon {
                        if index==0 {return Err(io::ErrorKind::BrokenPipe.into())}
                        if index==1 {panic!("declared observer failure")}
                    }
                    Ok(())
                })?;
            }
            if abandon {return Ok(())}
            let (_,observed)=child.collect()?;
            observed
        };
        let result=start().err().map(|e|e.kind());
        assert_eq!(result,if slots<3 {Some(io::ErrorKind::WouldBlock)}
            else if fail {Some(io::ErrorKind::Interrupted)}
            else if abandon {None} else {Some(io::ErrorKind::BrokenPipe)});
        let mut expected=vec!["wait"];
        if slots<3||fail||abandon {expected.insert(0,"kill")}
        expected.extend(std::iter::repeat_n("done",slots));
        assert_eq!(*state.0.lock().unwrap(),expected);
    }
}
"""
