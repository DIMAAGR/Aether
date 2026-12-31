"""AET-244. The stages of an opening say whether they failed, also from its own threads."""
import re
import unittest

from .selecao import ROOT, function, pilot
from .worker_commands import production
from .path_open import path_reader

ACTIVITY = ROOT / "src/core/app/activity"
DIRECT = ACTIVITY / "binder_domain/direct"

# The value of this one is a comparison with a pin, never an error.
OPAQUE = {"bind.hash"}


def cut(text, start, end):
    at = text.index(start)
    return text[at:text.index(end, at) + len(end)]


STAGES = r"""
mod stages {
    use std::cell::{Cell,RefCell};
    thread_local!{pub static OPEN:Cell<u32>=const{Cell::new(0)};
                  pub static ROWS:RefCell<Vec<(&'static str,Option<bool>)>>=const{RefCell::new(Vec::new())};}
    pub static CAPTURED:std::sync::Mutex<Vec<u32>>=std::sync::Mutex::new(Vec::new());
    pub fn timed<T>(name:&'static str,work:impl FnOnce()->T)->T{
        let value=work();ROWS.with_borrow_mut(|r|r.push((name,None)));value}
    pub fn timed_result<T,E>(name:&'static str,_:u64,work:impl FnOnce()->Result<T,E>)->Result<T,E>{
        let value=work();ROWS.with_borrow_mut(|r|r.push((name,Some(value.is_err()))));value}
    /// The stage that was open where the thread was started.
    #[must_use] pub struct Link(u32);
    pub fn link()->Link{Link(OPEN.get())}
    impl Link{pub fn run<T>(self,work:impl FnOnce()->T)->T{
        CAPTURED.lock().unwrap().push(self.0);
        let old=OPEN.replace(self.0);let value=work();OPEN.set(old);value}}
}
"""


class OpeningVerdicts(unittest.TestCase):
    def test_labels(self):
        """No stage of the opening hides the error that its own type tells."""
        found = {}
        for name, text in production():
            for kind, label in re.findall(r"\b(timed\w*)\(\s*\"([\w.]+)\"", text):
                found.setdefault(label, (kind, name))
        hidden = {label: at for label, at in found.items() if at[0] != "timed_result"}
        self.assertEqual(set(hidden), OPAQUE, hidden)
        self.assertIn("companion.binder", found)
        self.assertEqual(len(found), 30)

    def test_failure(self):
        """A stage that fails is recorded as failed and stops the ones after it."""
        source = (DIRECT / "mod.rs").read_text()
        pilot(STAGES + r"""
use std::{cell::Cell,io,path::Path};use stages::*;
thread_local!{static FAIL:Cell<&'static str>=const{Cell::new("")};}
fn step(name:&str)->io::Result<()>{if FAIL.get()==name{Err(io::ErrorKind::StorageFull.into())}else{Ok(())}}
mod snapshot{pub enum Role{System}pub fn create(_:&std::path::Path,_:Role)->std::io::Result<()>{crate::step("snapshot")}}
mod app_snapshot{pub struct Projection;}
mod role_apex{pub fn stage(_:&std::path::Path)->std::io::Result<super::app_snapshot::Projection>{
    crate::step("apex").map(|()|super::app_snapshot::Projection)}}
mod reuse{pub fn measure<T>(_:bool,_:&std::path::Path,_:&str,work:impl FnOnce()->std::io::Result<T>)->std::io::Result<T>{work()}}
mod boot_files{pub fn direct(_:&std::path::Path)->std::io::Result<()>{crate::step("boot")}}
""" + function(source, "stage") + r"""
fn main(){
    let run=|fail|{FAIL.set(fail);let r=stage(Path::new("."),false).map(drop).map_err(|e|e.kind());(r,ROWS.take())};
    let (ok,bad)=(Some(false),Some(true));
    assert_eq!(run(""),(Ok(()),vec![("session.snapshot",ok),("session.apex",ok),("session.boot_files",ok)]));
    let full=Err(io::ErrorKind::StorageFull);
    assert_eq!(run("snapshot"),(full,vec![("session.snapshot",bad)]));
    assert_eq!(run("apex"),(full,vec![("session.snapshot",ok),("session.apex",bad)]));
    assert_eq!(run("boot"),(full,vec![("session.snapshot",ok),("session.apex",ok),("session.boot_files",bad)]));
}""")

    def test_threads(self):
        """Each thread joined inside the opening continues the stage that started it."""
        angle = (DIRECT / "angle.rs").read_text()
        checks = cut(angle, "    std::thread::scope(|scope| {", "    })?;")
        pilot(path_reader() + STAGES + r"""
use std::{fs::{self,File},io::{self,Read},os::unix::fs::OpenOptionsExt};
mod libc{pub const O_NOFOLLOW:i32=0x100;pub const O_NONBLOCK:i32=4;}
mod private_files{pub fn same_version(_:&std::fs::Metadata,_:&std::fs::Metadata)->std::io::Result<()>{Ok(())}}
const LIBRARIES:[(&str,&str);2]=[("one","1"),("two","2")];
fn sha256_matches(mut file:File,_:std::ops::RangeInclusive<u64>,hash:&str)->io::Result<bool>{
    assert_eq!(stages::OPEN.get(),7,"the check lost its stage");
    let mut text=String::new();file.read_to_string(&mut text)?;Ok(text==hash)
}
fn check(angle:std::path::PathBuf)->io::Result<()>{
""" + checks + r"""
    Ok(())
}
fn main(){
    fs::write("one","1").unwrap();fs::write("two","2").unwrap();
    stages::OPEN.set(7);
    check(".".into()).unwrap();
    assert_eq!(*stages::CAPTURED.lock().unwrap(),[7,7],"one link for each thread");
    fs::write("two","x").unwrap();
    assert_eq!(check(".".into()).unwrap_err().to_string(),"ANGLE: two");
    assert_eq!(stages::OPEN.get(),7);
}""")
        # The other scopes need a session. Every spawn of theirs hands its link over.
        for path, threads in [("mod.rs", 2), ("angle.rs", 1), ("participants.rs", 1), ("presenter/mod.rs", 2)]:
            text = (DIRECT / path).read_text().split("\n#[cfg(test)]\nmod ")[0]
            spawn = r"(?:scope\.spawn\(|\.spawn_scoped\(scope,\s*)"
            spawns = len(re.findall(spawn, text))
            links = len(re.findall(spawn + r"move \|\|(?: -> [\w:<>() ]+)?\s*\{?\s*link\.run\(", text))
            self.assertEqual((spawns, links, text.count("stages::link()")), (threads,) * 3, path)

    def test_direct_broker_start_failure(self):
        source = (DIRECT / "participants.rs").read_text()
        body = cut(source, "let result = std::thread::scope(move |scope| {",
                   "result.and(evaluator.finish(Duration::from_secs(3)))")
        body = body.replace("std::thread::Builder::new()", "Builder(deny)")
        services = ROOT / "src/core/services"
        pilot(f'''mod core {{
            pub mod contracts {{
                #[path="{services.parent}/contracts/completion.rs"] pub mod completion;
            }}
            pub mod services {{
                #[path="{services}/supervision.rs"] pub mod supervision;
                #[path="{services}/concurrency/mod.rs"] pub mod concurrency;
            }}
        ''' + DIRECT_SCOPE.replace("BODY", body) + "\n}\nfn main(){core::run()}")


DIRECT_SCOPE = r"""
use std::{io,time::Duration,thread,sync::atomic::{AtomicUsize,Ordering}};
static EVENTS:AtomicUsize=AtomicUsize::new(0);
fn event(bit:usize){assert_eq!(EVENTS.fetch_or(bit,Ordering::SeqCst)&bit,0)}
struct Builder(bool);
impl Builder{
    fn spawn_scoped<'s,'e:'s>(self,s:&'s thread::Scope<'s,'e>,
        f:impl FnOnce()->io::Result<()>+Send+'s)->io::Result<thread::ScopedJoinHandle<'s,io::Result<()>>>{
        if self.0 {Err(io::ErrorKind::WouldBlock.into())}
        else {thread::Builder::new().spawn_scoped(s,f)}
    }
}
struct Endpoint;
impl Drop for Endpoint{fn drop(&mut self){event(1)}}
struct Evaluator;
impl Evaluator{
    fn finish(self,t:Duration)->io::Result<()>{
        assert_eq!(t,Duration::from_secs(3));assert_eq!(EVENTS.load(Ordering::SeqCst)&1,1);
        event(2); Ok(())
    }
}
mod stages{
    pub struct Link;
    pub fn link()->Link{Link}
    impl Link{pub fn run(self,f:impl FnOnce()->super::io::Result<()>)->super::io::Result<()>{
        super::event(4); f()
    }}
}
enum Principal{ServiceManager}
mod binder{
    use super::*;
    pub fn supervise(_:(),_:(),_:Option<((),())>,_:Vec<((),Principal)>,_:Option<()>,
                     _:Option<()>,fail:bool)->io::Result<()>{
        event(8);
        if fail {Err(io::ErrorKind::BrokenPipe.into())}else{Ok(())}
    }
}
struct Direct{manager:(),participants:(),properties:(),display:()}
impl Direct{
    fn exercise(self,deny:bool,control:bool,refused:bool)->io::Result<()>{
        let policy=();let readiness=();let evaluator=Evaluator;let end=Endpoint;
        let consume=move || {
            event(16);drop(end);
            if refused {Err(io::ErrorKind::PermissionDenied.into())}else{Ok(())}
        };
        BODY
    }
}
pub fn run(){
    for (deny,fail,refused,error) in [
        (true,false,false,Some(io::ErrorKind::WouldBlock)),
        (false,true,true,Some(io::ErrorKind::PermissionDenied)),
        (false,true,false,Some(io::ErrorKind::BrokenPipe)),(false,false,false,None)] {
        EVENTS.store(0,Ordering::SeqCst);
        let direct=Direct{manager:(),participants:(),properties:(),display:()};
        assert_eq!(direct.exercise(deny,fail,refused).err().map(|e|e.kind()),error);
        assert_eq!(EVENTS.load(Ordering::SeqCst),if deny {3}else{31});
    }
}
"""
