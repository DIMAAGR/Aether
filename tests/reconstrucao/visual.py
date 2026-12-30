"""Observe the lifetime of the launch source and the legacy lookup boundary."""
import unittest

from .selecao import ROOT, function, pilot


SOURCE = ROOT / "src/core/app/activity/visual"

CREATION = r"""
use std::{io::{self, ErrorKind}, path::{Path,PathBuf}, rc::Rc,
          sync::atomic::{AtomicUsize, Ordering::Relaxed}};
static DROPS: AtomicUsize = AtomicUsize::new(0);
static WORKSPACES: AtomicUsize = AtomicUsize::new(0);
static FAIL: AtomicUsize = AtomicUsize::new(0);
static PROOFS: AtomicUsize = AtomicUsize::new(0);
static OPENS: AtomicUsize = AtomicUsize::new(0);
static ORDER: AtomicUsize = AtomicUsize::new(0);
fn step(n:usize) { assert_eq!(ORDER.fetch_add(1,Relaxed),n); }
struct Source(Vec<u8>);
impl std::ops::Deref for Source {
    type Target=[u8];
    fn deref(&self)->&[u8] { &self.0 }
}
impl Drop for Source {
    fn drop(&mut self){ DROPS.fetch_add(1,Relaxed); }
}
#[derive(Clone,Copy)] struct AdmittedApp;
impl AdmittedApp {
    fn stem(self)->&'static str{"sample"}
    fn package(self)->&'static str{"example.sample"}
    fn digest(self)->&'static str{"digest"}
}
#[derive(Clone,Copy)] struct Regime(bool);
impl Regime { fn uses_system_server(self)->bool {self.0} }
#[derive(Clone,Copy,PartialEq)] enum LaunchLogs{Off,Full}
struct Opening<'a>{logs:LaunchLogs,regime:Regime,label:&'a str}
struct Reservation(u8);
struct Room{separate_parent:Option<()>,lease:volume::Lease,store:PathBuf,dir:PathBuf,reservation:Rc<Reservation>}
fn workspace()->io::Result<PathBuf>{WORKSPACES.fetch_add(1,Relaxed);Ok("workspace".into())}
fn check_root(root:&Path) {
    let expected=if WORKSPACES.load(Relaxed)==0 {"temporary-root"} else {"workspace"};
    assert_eq!(root,Path::new(expected));
}
mod private_files {
    use super::*;
    pub fn publish(dir:&u8,name:&[u8],bytes:&[u8],replace:bool)->io::Result<()> {
        assert_eq!(*dir,1);
        assert!(!replace);
        match name {
            b"sample.apk"=>{step(0);assert_eq!(bytes,b"apk")},
            b"identity"=>{step(6);assert_eq!(bytes,b"owner")},
            _=>panic!("foreign publication")
        }
        Ok(())
    }
}
mod volume {
    use super::*;
    pub struct Lease{pub binding:Binding}
    impl Lease {
        pub fn acquire(dir:&u8,fresh:bool)->io::Result<Self>{
            step(1);assert!(fresh && *dir==1);Ok(Self{binding:Binding})
        }
    }
    pub struct Binding;
    impl Binding {
        pub fn checked(&self,store:&Path)->io::Result<u8>{
            step(3);assert_eq!(store,Path::new("room/volume"));Ok(2)
        }
    }
}
fn provision(root: &Path,_:&Path,file:&Path,digest:&str,_:LaunchLogs,lease:Option<&volume::Lease>)->io::Result<bool>{
    check_root(root);
    step(2);assert_eq!(file,Path::new("room/sample.apk"));assert!(lease.is_some());
    assert_eq!(digest,"digest");Ok(FAIL.load(Relaxed)!=1)
}
fn provision_quickcore(root:&Path,_:&Path,_:&volume::Lease,_:AdmittedApp,bytes:&[u8],_:LaunchLogs)->io::Result<u8>{
    check_root(root);
    step(2);assert_eq!(bytes,b"apk");Ok(3)
}
mod visual_request {
    use super::*;
    pub fn verified_code(volume:&u8,_:AdmittedApp)->io::Result<()>{step(4);assert_eq!(*volume,2);Ok(())}
}
fn identity(volume:&u8)->io::Result<[u8;5]>{step(5);assert_eq!(*volume,2);Ok(*b"owner")}
mod catalog {
    use super::*;
    pub struct Entry;
    impl Entry {
        pub fn resolve(dir:&u8,volume:&u8,_:AdmittedApp,bytes:&[u8])->io::Result<Self>{
            step(7);assert_eq!((*dir,*volume),(1,2));assert_eq!(bytes,b"apk");
            assert_eq!(DROPS.load(Relaxed),0);
            if FAIL.load(Relaxed)==2{return Err(ErrorKind::PermissionDenied.into())}
            Ok(Self)
        }
    }
}
struct NativeFreshSettingsProof;
impl NativeFreshSettingsProof {
    fn publish(dir:&u8,volume:&u8,_:catalog::Entry)->io::Result<()>{
        step(8);assert_eq!((*dir,*volume),(1,2));PROOFS.fetch_add(1,Relaxed);Ok(())
    }
}
fn open(room:&Room,_:AdmittedApp,fresh:Option<u8>,opening:Opening)->io::Result<bool>{
    step(8);assert_eq!(Rc::strong_count(&room.reservation),2);
    assert_eq!(fresh,(!opening.regime.0).then_some(3));
    assert_eq!(DROPS.load(Relaxed),1,"source retained across session");
    OPENS.fetch_add(1,Relaxed);
    if FAIL.load(Relaxed)==3{return Err(ErrorKind::BrokenPipe.into())}
    Ok(true)
}
fn main() {
    for server in [false,true] {
        for (temporary,failure) in [(false,2),(false,0),(true,2),(true,1),(true,0),(true,3)] {
            if !server && failure==1 {continue}
            FAIL.store(failure,Relaxed);
            for counter in [&DROPS,&PROOFS,&OPENS,&ORDER,&WORKSPACES] {counter.store(0,Relaxed)}
            let held=Rc::new(Reservation(1));
            let result=create_admitted(AdmittedApp,Source(b"apk".to_vec()),
                Opening{logs:LaunchLogs::Off,regime:Regime(server),label:"sample"},
                temporary.then_some(Path::new("temporary-root")),Path::new("room"),&held).map_err(|e|e.kind());
            assert_eq!(WORKSPACES.load(Relaxed),usize::from(!temporary));
            assert_eq!(result,match failure {
                1=>Ok(false),2=>Err(ErrorKind::PermissionDenied),3=>Err(ErrorKind::BrokenPipe),_=>Ok(true)
            });
            assert_eq!(OPENS.load(Relaxed),usize::from(temporary && matches!(failure,0|3)));
            assert_eq!(PROOFS.load(Relaxed),usize::from(!temporary && !server && failure==0));
            assert_eq!(DROPS.load(Relaxed),1);
            assert_eq!(Rc::strong_count(&held),1);
        }
    }
}
"""


LOOKUP = r"""
use std::{io::{self,ErrorKind},path::{Path,PathBuf},cell::RefCell};
thread_local! { static EVENTS:RefCell<Vec<&'static str>>=RefCell::new(vec![]); }
fn record(event:&'static str){EVENTS.with(|v|v.borrow_mut().push(event))}
#[derive(Clone,Copy)] struct AdmittedApp(bool);
impl AdmittedApp {
    fn external(self)->bool{self.0}
    fn package(self)->&'static str{record("legacy-name");"sample"}
}
#[derive(PartialEq)] enum Installation {Absent,Incomplete,Installed}
fn laboratory()->PathBuf {record("root");"lab".into()}
mod container {
    use super::*;
    pub fn path(_:AdmittedApp)->io::Result<PathBuf>{record("container");Ok("place".into())}
    pub fn checked_directory(_:AdmittedApp)->io::Result<()>{
        record("receipt");
        if Path::new("reject").exists(){return Err(ErrorKind::PermissionDenied.into())}
        Ok(())
    }
}
fn kept(place:&Path)->io::Result<bool>{record("kept");place.join("data/volume").try_exists()}
fn installation(dir:&Path)->io::Result<Installation>{
    record(if dir==Path::new("place/runtime") {"runtime"} else {
        assert_eq!(dir,Path::new("lab/installed-sample"));"legacy"
    });
    if !dir.try_exists()? {return Ok(Installation::Absent)}
    Ok(if dir.join("launcher-v1").try_exists()?{Installation::Installed}else{Installation::Incomplete})
}
fn main()->io::Result<()> {
    use std::fs;
    let verify=|result:io::Result<PathBuf>,expected:Result<&str,ErrorKind>,events:&[&str]|{
        assert_eq!(result.map_err(|e|e.kind()),expected.map(PathBuf::from));
        EVENTS.with(|v|assert_eq!(v.take(),events,"unexpected legacy work"));
    };
    let local=AdmittedApp(false);
    let external=AdmittedApp(true);
    let runtime=Ok("place/runtime");
    let fallback=["root","container","runtime","kept","legacy-name","legacy"];
    verify(installed(local),runtime,&fallback);
    fs::create_dir_all("lab/installed-sample")?;
    verify(installed(local),Ok("lab/installed-sample"),&fallback);
    fs::write("lab/installed-sample/launcher-v1",b"ok")?;
    verify(installed(local),Ok("lab/installed-sample"),&fallback);
    verify(audit::installed(local),runtime,&["root","container","runtime","kept"]);
    verify(installed(external),runtime,&["root","container","receipt"]);
    fs::create_dir_all("place/data/volume")?;
    verify(installed(local),runtime,&["root","container","runtime","kept","receipt"]);
    fs::create_dir_all("place/runtime")?;
    verify(installed(local),runtime,&["root","container","runtime","receipt"]);
    fs::write("place/runtime/launcher-v1",b"ok")?;
    verify(installed(local),runtime,&["root","container","runtime","receipt"]);
    fs::write("reject",b"1")?;
    verify(installed(local),Err(ErrorKind::PermissionDenied),&["root","container","runtime","receipt"]);
    Ok(())
}
"""


class Visual(unittest.TestCase):
    def test_release_source(self):
        body = function((SOURCE / "recovery.rs").read_text(), "create_admitted")
        self.assertEqual(body.count("bytes: Vec<u8>"), 1)
        pilot(CREATION + body.replace("bytes: Vec<u8>", "bytes: Source"))

    def test_legacy_fallback(self):
        body = function((SOURCE / "selection.rs").read_text(), "installed").removeprefix("pub(super) ")
        # Exercise the counter-audit branch without consulting the operator's environment.
        guard = 'std::env::var_os("AETHER_AUDIT_OWN_VOLUME").is_some()'
        self.assertIn(guard, body)
        audit = body.replace('#[cfg(feature = "counter-audit")]', "").replace(guard, "true")
        pilot(LOOKUP + body + "mod audit {use super::*;pub(super) " + audit + "}")
