"""Probe private intervals of activity::session without launching the Android adapter."""
import unittest

from .observed_child import services_source
from .selecao import ROOT, function, pilot

SOURCE = ROOT / "src/core/app/activity/session"

COLLECTION = r"""
use std::{cell::RefCell,io::{self,ErrorKind},path::Path};
thread_local! {static EVENTS:RefCell<Vec<&'static str>>=RefCell::new(vec![]);}
fn event(name:&'static str){EVENTS.with(|v|v.borrow_mut().push(name));}
#[derive(PartialEq)] enum LaunchLogs{Full,Off}
struct Launch{entry:Entry}
struct Entry{app:u8}
enum Phase {Install,Preview((),Option<Launch>)}
struct Regime;
impl Regime {
    fn visual_manifest(&self,app:u8)->String {assert_eq!(app,7);"visual".into()}
    fn manifest(&self)->String {"default".into()}
}
mod fs {
    use super::*;
    pub fn write(file:impl AsRef<Path>,data:impl AsRef<[u8]>)->io::Result<()> {
        event("write");std::fs::write(file,data)
    }
}
struct Worker(bool);
type Child=Worker;
impl Worker {
    fn try_wait(&mut self)->io::Result<Option<Status>>{Ok(Some(Status))}
    fn kill(&mut self)->io::Result<()>{panic!("already exited")}
}
struct Status;
impl Status {fn success(&self)->bool{true}}
impl Worker {
    fn wait(&mut self)->io::Result<Status>{
        event("wait");
        if self.0 {Err(ErrorKind::InvalidInput.into())} else {Ok(Status)}
    }
}
mod binder_domain {
    pub mod child_sample {
        use super::super::*;
        pub fn mark(dir:&Path,label:&str)->io::Result<()> {
            assert_eq!(label,"session.core.collected");
            event("mark");
            if dir.join("deny").exists(){return Err(ErrorKind::PermissionDenied.into())}
            Ok(())
        }
    }
}
fn collect(hosted:bool,logging:LaunchLogs,phase:Phase,wait_error:bool,
           refused:bool,bad_monitor:bool)->io::Result<()>{
    let regime=Regime;
    let session_logs=Path::new(".");
    let authorized:io::Result<()>=if refused {Err(ErrorKind::InvalidData.into())}else{Ok(())};
    let mut running=core::services::concurrency::ObservedChild::<3>::new(Worker(wait_error));
    for index in 0..3 {
        running.observe(move || match (bad_monitor,index) {
            (true,0)=>Err(ErrorKind::BrokenPipe.into()),
            (true,1)=>panic!("declared monitor failure"),
            _=>Ok(())
        })?;
    }
    BODY
    observed?;
    authorized
}
fn main()->io::Result<()> {
    use LaunchLogs::*;
    let events=|expected:&[&str]|EVENTS.with(|v|assert_eq!(v.take(),expected,"collection order"));
    let visual=||Phase::Preview((),Some(Launch{entry:Entry{app:7}}));
    let regular=["write","wait","join","join","join"];
    let marked=["write","wait","join","join","join","mark"];
    std::fs::write("activation.jsonl",b"")?;
    collect(true,Full,visual(),false,false,false)?;
    events(&regular);
    assert_eq!(std::fs::read("regime.json")?,b"visual");
    assert_eq!(collect(true,Full,Phase::Install,false,true,false).unwrap_err().kind(),ErrorKind::InvalidData);
    events(&marked);
    assert_eq!(std::fs::read("regime.json")?,b"default");
    assert_eq!(collect(true,Full,visual(),false,false,true).unwrap_err().kind(),ErrorKind::BrokenPipe);
    events(&marked);
    collect(false,Off,Phase::Install,false,false,false)?;
    events(&["wait","join","join","join"]);
    assert_eq!(collect(true,Full,visual(),true,false,false).unwrap_err().kind(),ErrorKind::InvalidInput);
    events(&regular);
    std::fs::write("deny",b"x")?;
    assert_eq!(collect(true,Full,visual(),false,true,false).unwrap_err().kind(),ErrorKind::PermissionDenied);
    events(&marked);
    std::fs::remove_file("regime.json")?;
    std::fs::create_dir("regime.json")?;
    let cause=std::fs::write("regime.json",b"x").unwrap_err().raw_os_error().unwrap();
    let preserved=|out:io::Result<()>|assert_eq!(out.unwrap_err().raw_os_error(),Some(cause));
    preserved(collect(true,Full,visual(),false,false,false));
    events(&marked);
    preserved(collect(true,Full,visual(),false,true,true));
    events(&marked);
    preserved(collect(true,Full,visual(),true,true,true));
    events(&regular);
    preserved(collect(true,Off,visual(),false,false,false));
    events(&regular);
    std::fs::remove_file("activation.jsonl")?;
    preserved(collect(true,Full,visual(),false,false,false));
    events(&regular);
    Ok(())
}
"""


AUTHORITY = r"""
use std::{fs::File,io::{self,ErrorKind},os::unix::net::UnixStream,path::Path,
    process::{Command,Stdio},sync::{Arc,atomic::{AtomicUsize,Ordering::Relaxed}},time::Duration};
static CREATED:AtomicUsize=AtomicUsize::new(0);
static RELEASED:AtomicUsize=AtomicUsize::new(0);
static BOUND:AtomicUsize=AtomicUsize::new(0);
struct Token;
impl Drop for Token {fn drop(&mut self){RELEASED.fetch_add(1,Relaxed);}}
#[derive(PartialEq,Clone,Copy)] enum LaunchLogs {Off,Full}
#[derive(PartialEq,Clone,Copy)] enum Phase {Install,Prepare,Open,Preview(Option<()>,Option<Launch>)}
#[derive(PartialEq,Clone,Copy)] struct Launch{entry:Entry}
#[derive(PartialEq,Clone,Copy)] struct Entry{owner:u8,app:App}
#[derive(PartialEq,Clone,Copy)] struct App;
impl App {fn digest(self)->&'static str{"hash"}}
fn identity(_:&File)->io::Result<u8>{Ok(7)}
struct Lease{binding:u8}
mod visual_request {
    use super::*;
    #[derive(Clone)]
    pub struct Decisions{pub setup:Option<Arc<u8>>,pub trace:bool,pub token:Arc<Token>}
    impl Default for Decisions{
        fn default()->Self {
            CREATED.fetch_add(1,Relaxed);
            Self{setup:None,trace:false,token:Arc::new(Token)}
        }
    }
    impl Decisions{
        pub fn bind_packages(&self,_:package_cache::Pending)->io::Result<()>{
            BOUND.fetch_add(1,Relaxed);Ok(())
        }
    }
    pub struct Hosted<'a>{
        pub projection:&'a u8,pub record:Option<()>,pub logs:&'a Path,
        pub decisions:&'a Decisions,pub counter_text:bool,
    }
    pub struct VisualRequest;
    impl VisualRequest{
        pub fn acquire(_:&File,_:&str,_:bool,_:u8)->io::Result<Self>{Ok(Self)}
    }
}
mod catalog{
    use super::*;
    pub struct Entry;
    impl Entry {
        pub fn installation(client:&Path,_:&str)->io::Result<File>{File::open(client)}
        pub fn preparation(volume:&File,_:&str)->io::Result<(File,u8)>{Ok((volume.try_clone()?,9))}
    }
}
mod private_files {use super::*;
    pub fn open_directory_nofollow(path:&Path)->io::Result<File>{File::open(path)}
}
mod package_cache {
    use super::*;
    pub struct Pending;
    impl Pending{
        pub fn new(_:&Path,defer:bool,_:())->io::Result<Self>{assert!(defer);Ok(Self)}
    }
}
mod snapshot {
    use super::*;
    pub enum Role {System}
    pub fn create(_:&Path,_:Role)->io::Result<()>{Ok(())}
}
mod reuse {
    use super::*;
    pub fn measure<T>(_:bool,_:&Path,_:&str,f:impl FnOnce()->io::Result<T>)->io::Result<T>{f()}
}
mod system_profile {
    use super::*;
    pub fn stage(_:&Path,defer:bool)->io::Result<bool>{Ok(defer)}
}
mod role_apex {
    use super::*;
    pub fn stage(_:&Path)->io::Result<u8>{Ok(42)}
}
mod boot_files {
    use super::*;
    pub fn stage(_:&Path,_:&Phase)->io::Result<()> {Ok(())}
}
mod binder_policy {
    use super::*;
    pub struct Evaluator;
    impl Evaluator {
        pub fn prepare(phase:&Phase,_:Option<&()>,_:&Command,_:&Path,_:&str,
                       decisions:visual_request::Decisions)->io::Result<visual_request::Decisions>{
            assert_eq!(decisions.setup.as_deref().copied(),(*phase==Phase::Prepare).then_some(9));
            Ok(decisions)
        }
    }
}
fn compose(phase:Phase,hosted:bool,logging:LaunchLogs)->io::Result<()>{
    let store=if phase==Phase::Install {Path::new("absent")}else{Path::new(".")};
    let client=Path::new("pilot.rs");
    let lease=hosted.then_some(Lease{binding:5});
    let digest="hash";
    let generation=1;
    let mut command=Command::new("unused");
    let session_logs=Path::new(".");
    let scratch=None;
    let audit=false;
    let record=None;
    let phase = &phase;
    ADMISSION
    let phase = *phase;
    STAGING
    let projection=projection.as_ref();
    let host=HOSTED;
    assert_eq!(host.is_some(),hosted);
    assert_eq!(evaluator.is_some(),hosted);
    if let (Some(host),Some((binding,evaluated)))=(host,evaluator){
        assert_eq!(binding,5);
        assert_eq!(*host.projection,42);
        assert!(Arc::ptr_eq(&evaluated.token,&host.decisions.token));
        assert_eq!(evaluated.trace,logging==LaunchLogs::Full);
        assert_eq!(host.decisions.trace,evaluated.trace);
    }
    assert_eq!(admission.is_some(),matches!(phase,Phase::Open|Phase::Preview(..)));
    Ok(())
}
fn main()->io::Result<()>{
    let entry=Entry{owner:7,app:App};
    for (hosted,phase) in [(true,Phase::Install),(true,Phase::Prepare),
        (true,Phase::Preview(Some(()),Some(Launch{entry}))),
        (false,Phase::Install),(false,Phase::Prepare),(false,Phase::Open),(false,Phase::Preview(None,None))]{
        for logging in [LaunchLogs::Full,LaunchLogs::Off]{
            compose(phase,hosted,logging)?;
            assert_eq!(CREATED.swap(0,Relaxed),usize::from(hosted),"unneeded authority");
            assert_eq!(RELEASED.swap(0,Relaxed),usize::from(hosted));
            assert_eq!(BOUND.swap(0,Relaxed),usize::from(hosted && phase!=Phase::Install));
        }
    }
    let foreign=Entry{owner:8,app:App};
    let denied=compose(Phase::Preview(None,Some(Launch{entry:foreign})),true,LaunchLogs::Full);
    assert_eq!(denied.unwrap_err().kind(),ErrorKind::PermissionDenied);
    assert_eq!(CREATED.load(Relaxed),0);
    Ok(())
}
"""


class ActivityRoot(unittest.TestCase):
    def test_manifest_collection(self):
        source = function((SOURCE / "collection.rs").read_text(), "collect")
        start = source.index("    let published =")
        end = source.index("    // The Core's own proof", start)
        services = services_source().replace("pub(in crate::core)", "pub(crate)")
        services = services.replace("let outcome = monitor", 'crate::event("join"); let outcome = monitor')
        constants = ROOT / "src/core/constants"
        modules = (
            f'#[path="{constants}/units/bytes.rs"] mod units;\n'
            f'#[path="{constants}/logs.rs"] mod log_files;\n'
            f'#[path="{constants}/session.rs"] mod session_files;\n'
        )
        pilot(services + "}\n" + modules + COLLECTION.replace("BODY", source[start:end]),
              features=("keystore",))

    def test_hosted_decisions(self):
        adapter = (SOURCE / "adapter.rs").read_text()
        source = function(adapter, "prepare")
        start = source.index("\n    }\n", source.index('command.arg("--visual-window")')) + 7
        admission = source[start:source.index("    if *phase != Phase::Install", start)]
        source = function((SOURCE / "mod.rs").read_text(), "session")
        start = source.index("    let mut projection =")
        staging = source[start:source.index("    let running =", start)]
        source = function(adapter, "authorize")
        start = source.index("projection", source.index("request.authorize("))
        host = source[start:source.index("}),", start) + 2]
        pilot(AUTHORITY.replace("ADMISSION", admission).replace("STAGING", staging).replace("HOSTED", host))
