"""AET-248. Exercise the real orchestration with sealed inert endpoints."""
from pathlib import Path
import subprocess
import tempfile
import unittest

from .allocations import FRESH_COUNTER
from .observed_child import services_source
from .selecao import ROOT, function, pilot

BASE = ROOT / "src/core/app/activity"
S = BASE / "session"


def run(case, *, scenarios=None):
    # Only the child handle annotation differs. Command has no path to spawn
    # a native child, and all authority, policy and guest peers are doubles.
    with tempfile.TemporaryDirectory() as scratch:
        cwd = Path(scratch)
        (cwd / "session").mkdir()
        for unit in ("mod", "adapter", "collection"):
            text = (S / (unit + ".rs")).read_text().replace("std::process::Child", "crate::Child")
            (cwd / "session" / (unit + ".rs")).write_text(text)
        (cwd / "session/assets.rs").write_text(ASSETS)
        (cwd / "profile").write_bytes(BASE.with_suffix(".args").read_bytes())
        keys = ROOT / "src/core/constants/mod.rs"
        services = services_source().replace("pub(in crate::core)", "pub(crate)")
        services += f'#[path="{keys}"] pub mod constants; }}\n'
        (cwd / "main.rs").write_text(PEERS + services + case)
        subprocess.run(["rustc", "--edition=2024", "--cfg", 'feature="telemetry"',
                        "--cfg", 'feature="counter-audit"', "--cfg", 'feature="keystore"', "main.rs"], cwd=cwd, check=True)
        env = {
            "AETHER_TEST_POISON": "no", "AETHER_LAB_MOCK": "no",
            "AETHER_APP_SCRIPT": "/synthetic", "AETHER_BINDER_COUNT": "1",
            "AETHER_BINDER_CAPTURE": "x" * 1024,
        }
        if scenarios is not None:
            for scenario in scenarios:
                subprocess.run(["./main"], cwd=cwd, check=True, timeout=10, env=scenario)
            return
        subprocess.run(["./main"], cwd=cwd, check=True, timeout=10, env=env)
        if case == ARGUMENTS:
            for capture in ("x" * 1025, "x!"):
                subprocess.run(["./main"], cwd=cwd, check=True, timeout=10, env={
                    **env, "AETHER_BINDER_CAPTURE": capture, "AETHER_APP_SCRIPT": "relative",
                    "INVALID": "1",
                })


class SessionTransfer(unittest.TestCase):
    def test_environment_name_cost(self):
        source = (ROOT / "src/core/app/activity/mod.rs").read_text()
        pilot(FRESH_COUNTER + function(source, "visual_environment") + r"""
struct AdmittedApp;
impl AdmittedApp {
    fn stem(&self) -> &'static str { "sample-a" }
}
fn main() {
    FRESH.store(0, Relaxed);
    for (name, accepted) in [
        ("m06-sample-a-0123456789", true),
        ("m06-sample-a-FedCBa9876", true),
        ("m06-sample-a-012345678", false),
        ("m06-sample-a-01234567890", false),
        ("m06-sample-a-012345678z", false),
        ("m06-sample-a0123456789", false),
        ("m06-sample-ab-0123456789", false),
        ("m06-sample-a-01234567é", false),
    ] {
        assert_eq!(visual_environment(name, AdmittedApp), accepted);
    }
    let count = FRESH.load(Relaxed);
    println!("name allocations={count}");
    assert_eq!(count, 0);
}
""")

    def test_layout(self):
        facade = (BASE / "mod.rs").read_text()
        self.assertNotIn("fn session(", facade)
        self.assertNotIn("struct Launch {", facade)
        self.assertNotIn("enum Phase<", facade)
        self.assertIn("pub(super) enum Phase", (S / "mod.rs").read_text())
        self.assertIn("pub(super) struct Launch", (S / "mod.rs").read_text())
        run(LAYOUT)

    def test_adapter_arguments(self):
        self.assertTrue((S / "adapter.rs").is_file())
        run(ARGUMENTS)
        self.assertNotIn('format!("AETHER_TEST_{key}")', (S / "adapter.rs").read_text())

    def test_admission_order(self):
        self.assertTrue((S / "adapter.rs").is_file())
        run(ADMISSION)

    def test_collection(self):
        self.assertTrue((S / "collection.rs").is_file())
        run(COLLECTION)

    def test_receipt_order(self):
        self.assertTrue((S / "collection.rs").is_file())
        run(RECEIPT)

    def test_counter_schedule(self):
        text = (S / "assets.rs").read_text()
        if "fn counter_schedule(" not in text:
            text = (BASE / "mod.rs").read_text()
        body = function(text.replace("pub(in super::super) ", ""), "counter_schedule")
        pilot(FRESH_COUNTER + "\nuse std::io;\n" + body + COUNTER)

    def test_fixed_channels(self):
        self.assertTrue((S / "adapter.rs").is_file())
        text = (S / "adapter.rs").read_text()
        collection = (S / "collection.rs").read_text()
        self.assertIn("ObservedChild<3>", collection)
        self.assertEqual(collection.count("worker.observe("), 3)
        service = (ROOT / "src/core/services/concurrency/observation.rs").read_text()
        self.assertIn("[Option<JoinHandle<io::Result<()>>>; N]", service)
        pilot(FRESH_COUNTER + CHANNELS.replace("ENDPOINTS", function(text, "endpoints")))


COUNTER = r'''
fn main() {
    let s=vec!["02000";200].join(",");
    FRESH.store(0,Relaxed);
    let result=counter_schedule(&s,200,0,2000).unwrap();
    let count=FRESH.load(Relaxed);
    assert_eq!(result,vec!["2000";200].join(","));
    assert_eq!(count,1);
    for a in ["0","1","+2","0003","15","65535","65536","1 ","","٣","-1"] {
        for b in ["2","4","","-7","5,6"] {
            let input=format!("{a},{b}");
            let old=input.split(',').map(str::parse::<u16>).collect::<Result<Vec<_>,_>>().ok()
                .filter(|v|v.len()==2&&v.iter().all(|n|*n<=15))
                .map(|v|v.iter().map(u16::to_string).collect::<Vec<_>>().join(","));
            let now=counter_schedule(&input,2,0,15);
            if let Err(e)=&now {
                assert_eq!(e.kind(),io::ErrorKind::InvalidInput);
                assert_eq!(e.to_string(),"invalid Counter delay schedule");
            }
            assert_eq!(now.ok(),old);
        }
    }
    assert!(counter_schedule(&"0,".repeat(50000),2,0,10).is_err());
    assert_eq!(counter_schedule("65535",1,65535,65535).unwrap(),"65535");
}
'''

CHANNELS = r'''
use std::io;
static PAIRS:AtomicUsize=AtomicUsize::new(0);
static DROPS:AtomicUsize=AtomicUsize::new(0);
static FAIL:AtomicUsize=AtomicUsize::new(0);
struct UnixStream(usize);
impl Drop for UnixStream {fn drop(&mut self){DROPS.fetch_add(1,Relaxed);}}
impl UnixStream {
 fn pair()->io::Result<(Self,Self)> {
  let n=PAIRS.fetch_add(1,Relaxed)+1;
  if FAIL.load(Relaxed)==n{return Err(io::ErrorKind::BrokenPipe.into())}
  Ok((Self(n),Self(n)))
 }
}
struct Command(usize);
mod process{
 use super::*;
 pub fn inherit_adapter_endpoint(c:&mut Command,s:UnixStream){
   c.0+=1;assert_eq!(c.0,s.0);assert_eq!(c.0,PAIRS.load(Relaxed));
 }
}
ENDPOINTS
fn main(){
 for fail in [0,1,2,3]{
  FAIL.store(fail,Relaxed);PAIRS.store(0,Relaxed);DROPS.store(0,Relaxed);
  let mut c=Command(0);
  FRESH.store(0,Relaxed);
  let result=endpoints(&mut c);
  assert_eq!(FRESH.load(Relaxed),0);
  assert_eq!(c.0,if fail==0{3}else{fail-1});
  if fail==0{assert_eq!(result.unwrap().each_ref().map(|s|s.0),[1,2,3])}
  else{assert_eq!(result.err().unwrap().kind(),io::ErrorKind::BrokenPipe)}
  assert_eq!(DROPS.load(Relaxed),c.0*2);
 }
}
'''

ASSETS = r'''
use super::*;
pub(in super::super) struct Asset;
pub(in super::super) fn executable(a:bool,s:bool)->Asset{event(if a{"counter"}else if s{"script"}else{"asset"});Asset}
impl Asset{
 pub(in super::super) fn path(&self)->&'static Path{Path::new("window")}
 pub(in super::super) fn verified_path(&self)->io::Result<&'static Path>{step("verified")?;Ok(self.path())}
}
'''

PEERS = r'''
#![allow(dead_code,unused_imports)]
use std::{fs::{self,File},path::{Path,PathBuf},io::{self,ErrorKind as E},
 os::unix::net::UnixStream,process::Stdio,time::Duration,sync::Mutex};
mod session;
use session::{Phase,Launch,session,assets};
const APK:&str="probe";
const PROFILE:&str=include_str!("profile");
static EVENTS:Mutex<Vec<&str>>=Mutex::new(Vec::new());
static ERRORS:Mutex<Vec<&str>>=Mutex::new(Vec::new());
static ARGS:Mutex<Vec<String>>=Mutex::new(Vec::new());
static ENV:Mutex<Vec<(String,Option<String>)>>=Mutex::new(Vec::new());
fn event(n:&'static str){EVENTS.lock().unwrap().push(n)}
fn bad(n:&str)->bool{ERRORS.lock().unwrap().contains(&n)}
fn step(n:&'static str)->io::Result<()>{event(n);if bad(n){Err(match n{
 "wait"=>E::Interrupted,"send"=>E::UnexpectedEof,"finish"=>E::WriteZero,"binding"=>E::PermissionDenied,
 "pm"=>E::InvalidData,"policy"=>E::BrokenPipe,"ready"=>E::NotConnected,_=>E::InvalidInput}.into())}else{Ok(())}}
fn reset(f:&[&'static str]){
 *ERRORS.lock().unwrap()=f.to_vec();EVENTS.lock().unwrap().clear();
 fs::create_dir_all("logs").unwrap();fs::create_dir_all("store").unwrap();
 fs::write("logs/activation.jsonl","").unwrap();
}
fn events()->Vec<&'static str>{EVENTS.lock().unwrap().clone()}
fn ordered(names:&[&str]){
 let all=events();let mut rest=all.iter();
 for n in names{assert!(rest.any(|e|e==n),"missing {n} in {all:?}")}
}
fn argument(k:&str)->Option<Option<String>>{ENV.lock().unwrap().iter().find(|p|p.0==k).map(|p|p.1.clone())}
fn valid_name(s:&str)->bool{s=="a"}
fn visual_environment(_: &str,_:AdmittedApp)->bool{true}
fn diagnostic_digest(path:&Path,limit:u64)->io::Result<String>{
 assert_eq!(limit,16*1024*1024);
 assert_eq!(fs::read(path)?, b"fixture");
 Ok(APK.into())
}
fn workspace()->io::Result<PathBuf>{Ok("work".into())}
fn essentials()->PathBuf{"essential".into()}
fn uptime_ns()->io::Result<i64>{Ok(19)}
fn identity(_:&File)->io::Result<[u8;16]>{step("identity")?;Ok([7;16])}
fn admit(_:&mut UnixStream,_:&Path,_:&File,_:&[u8;16])->io::Result<()>{step("admit")}
fn session_path(p:&Path)->io::Result<(PathBuf,[u8;16])>{step("draw")?;Ok(session_destination(p,[8;16]))}
fn session_destination(_:&Path,id:[u8;16])->(PathBuf,[u8;16]){event(if id==[9;16]{"ticket"}else{"fresh"});("logs".into(),id)}
#[derive(PartialEq,Clone,Copy)]enum LaunchLogs{Full,Off}
#[derive(PartialEq,Clone,Copy,Default)]struct Regime(bool);
impl Regime{fn uses_system_server(&self)->bool{!self.0}
 fn manifest(&self)->String{event("manifest");"default".into()}
 fn visual_manifest(&self,_:AdmittedApp)->String{event("manifest");"visual".into()}}
#[derive(PartialEq)]struct Record;
impl Record{
 fn services(&self)->io::Result<()>{step("services")}
 fn collect(&self,_:&Path,k:&str)->io::Result<()>{assert_eq!(k,"authority.stdout");step("collect")}
}
#[derive(Clone,Copy,PartialEq)]enum Window<'a>{Measure(&'a Record),Interactive(u16),Background}
impl<'a> Window<'a>{
 fn record(self)->Option<&'a Record>{if let Self::Measure(r)=self{Some(r)}else{None}}
 fn argument(self)->String{match self{Self::Measure(_)=>"-1".into(),Self::Interactive(t)=>t.to_string(),Self::Background=>"0".into()}}
}
fn counter_request(_:AdmittedApp,_:Window,_:bool,_:bool)->bool{false}
fn counter_load(_:&mut Command)->io::Result<()>{unreachable!()}
#[derive(Clone,Copy,PartialEq)]struct AdmittedApp;
impl AdmittedApp{fn from_digest(d:&str)->Option<Self>{(d=="hash").then_some(Self)}
 fn digest(self)->&'static str{"hash"}fn stem(self)->&'static str{"x"}}
struct Command(std::process::Command);
impl std::ops::Deref for Command{type Target=std::process::Command;fn deref(&self)->&Self::Target{&self.0}}
impl std::ops::DerefMut for Command{fn deref_mut(&mut self)->&mut Self::Target{&mut self.0}}
impl Drop for Command{fn drop(&mut self){event("drop-command")}}
impl Command{
 fn spawn(&mut self)->io::Result<Child>{
    *ARGS.lock().unwrap()=self.0.get_args().map(|a|a.to_str().unwrap().to_owned()).collect();
    *ENV.lock().unwrap()=self.0.get_envs().map(|(k,v)|(k.to_string_lossy().into_owned(),v.map(|s|s.to_string_lossy().into_owned()))).collect();
    assert_eq!(self.0.get_current_dir(),Some(Path::new("cwd")));step("spawn")?;Ok(Child)
 }}
struct Child;
struct Status;
impl Child{
 fn wait(&mut self)->io::Result<Status>{step("wait")?;Ok(Status)}
 fn try_wait(&mut self)->io::Result<Option<Status>>{Ok(Some(Status))}
 fn kill(&mut self)->io::Result<()>{panic!("already exited")}
}
impl Status{fn success(&self)->bool{!bad("status")}}
mod platforms{
 pub mod runtime{pub fn root()->&'static std::path::Path{std::path::Path::new("cwd")}}
 pub mod process{pub fn sealed(_: &str)->crate::Command{crate::event("seal");crate::Command(std::process::Command::new("never-executed"))}}
}
mod process{use super::*;pub fn inherit_adapter_endpoint(c:&mut Command,_:UnixStream){event("endpoint");c.arg("fd");}}
mod volume{
 use super::*;pub struct Lease{pub binding:Binding}
 #[derive(Clone,Copy)]pub struct Binding;
 impl Binding{pub fn checked(self,_:&Path)->io::Result<()>{
  step("binding")?;
  if bad(&format!("deny{}",events().iter().filter(|e|**e=="binding").count())){
   return Err(E::PermissionDenied.into())
  }
  Ok(())
 }}
 impl Lease{pub fn inherit(&self,c:&mut Command)->io::Result<()>{c.arg("inherit");step("inherit")}}
}
mod diagnostics{
 use super::*;pub struct Rotation(pub bool);impl Drop for Rotation{fn drop(&mut self){event("rotate")}}
 pub struct Scratch{pub work:PathBuf}
 impl Scratch{
 pub fn create(p:&Path,_:&mut Command)->io::Result<Self>{step("scratch")?;Ok(Self{work:p.into()})}
 pub fn finish(&self,_:&Path,_:LaunchLogs,ok:bool)->io::Result<()>{event(if ok{"good"}else{"failed"});step("finish")}
 }
 impl Drop for Scratch{fn drop(&mut self){event("cleanup")}}
 pub fn check_managed(_:&Path)->io::Result<()>{step("managed")}
}
mod catalog{
 use super::*;#[derive(Clone,Copy,PartialEq)]pub struct Entry{pub owner:[u8;16],pub app:AdmittedApp}
 impl Entry{
 pub fn installation(_:&Path,_:&str)->io::Result<File>{step("install")?;File::open("profile")}
 pub fn preparation(_:&File,_:&str)->io::Result<(File,package_cache::Setup)>{step("prepare")?;Ok((File::open("profile")?,package_cache::Setup))}
 pub fn send(self,_:&mut UnixStream)->io::Result<()>{step("send")}
 }}
mod private_files {use super::*;
 pub fn open_directory_nofollow(p:&Path)->io::Result<File>{File::open(p)}
}
mod package_cache{
 use super::*;pub struct Pending;pub struct Setup;
 impl Pending{pub fn new(_:&Path,_:(),_:())->io::Result<Self>{step("pending")?;Ok(Self)}}
}
mod app_snapshot{pub struct Projection;}
mod visual_request{
 use super::*;use std::sync::Arc;
 #[derive(Default,Clone)]pub struct Decisions{pub trace:bool,pub setup:Option<Arc<package_cache::Setup>>,pub id:Arc<u8>}
 impl Decisions{pub fn bind_packages(&self,_:package_cache::Pending)->io::Result<()>{step("bind")}}
 pub struct Hosted<'a>{pub record:Option<&'a Record>,pub projection:&'a app_snapshot::Projection,pub logs:&'a Path,pub decisions:&'a Decisions,pub counter_text:bool}
 #[derive(PartialEq)]pub enum VisualOutcome{Complete,OwnerLost}
 pub struct VisualRequest;
 impl VisualRequest{
 pub fn acquire(_:&File,_:&str,_:bool,g:[u8;16])->io::Result<Self>{assert!(g==[8;16]||g==[9;16]);step("request")?;Ok(Self)}
 pub fn authorize(self,_:&mut UnixStream,_:&Path,_:&File,_:&[u8;16],h:Option<Hosted>)->io::Result<VisualOutcome>{
 if let Some(h)=h{assert_eq!(Arc::as_ptr(&h.decisions.id) as usize,binder_policy::ID.load(std::sync::atomic::Ordering::Relaxed));}
 step("authorize")?;Ok(if bad("lost"){VisualOutcome::OwnerLost}else{VisualOutcome::Complete})}
 }}
mod snapshot{use super::*;pub enum Role{System}pub fn create(_:&Path,_:Role)->io::Result<()>{step("snapshot")}}
mod reuse{use super::*;pub fn measure<T>(_:bool,_:&Path,_:&str,f:impl FnOnce()->io::Result<T>)->io::Result<T>{f()}}
mod system_profile{use super::*;pub fn stage(_:&Path,_:bool)->io::Result<()>{step("system")}}
mod role_apex{use super::*;pub fn stage(_:&Path)->io::Result<app_snapshot::Projection>{step("apex")?;Ok(app_snapshot::Projection)}}
mod boot_files{use super::*;pub fn stage(_:&Path,_:&Phase)->io::Result<()>{step("boot")}}
mod binder_policy{
 use super::*;pub struct Evaluator;pub static ID:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
 impl Evaluator{
 pub fn prepare(p:&Phase,_:Option<&diagnostics::Scratch>,_:&Command,_:&Path,_:&str,d:visual_request::Decisions)->io::Result<Self>{
 assert_eq!(matches!(p,Phase::Prepare),d.setup.is_some());
 ID.store(std::sync::Arc::as_ptr(&d.id) as usize,std::sync::atomic::Ordering::Relaxed);step("evaluator")?;Ok(Self)}
 pub fn supervise(self,_:UnixStream,_:&Path,_:&Path,_:volume::Binding)->io::Result<()>{step("policy")}
 }}
mod readiness{use super::*;pub fn serve(_:UnixStream)->io::Result<()>{step("ready")}}
mod binder_domain{pub mod child_sample{use crate::*;pub fn mark(_:&Path,_:&str)->io::Result<()>{step("terminal")}}}
mod package_list{use super::*;pub fn verify(_:&Path,_:AdmittedApp)->io::Result<()>{step("pm")}}
fn launch(w:Window)->Phase{Phase::Preview(Some(w),Some(Launch{
 entry:catalog::Entry{app:AdmittedApp,owner:[7;16]},regime:Regime(false),generation:Some([9;16]),marks:Some((1,2))}))}
fn go(p:Phase,full:bool,hosted:bool)->Result<bool,E>{
 session(Path::new("."),Path::new("store"),Path::new("files/app"),"hash",p,
 if full{LaunchLogs::Full}else{LaunchLogs::Off},hosted.then_some(&volume::Lease{binding:volume::Binding})).map_err(|e|e.kind())
}
'''

LAYOUT = r'''
fn main(){
 fs::write("activity-probe.apk","fixture").unwrap();
 let request=session::execute("a",Path::new("activity-probe.apk"),false).unwrap();
 assert_eq!(request.client,Path::new("activity-probe.apk").canonicalize().unwrap());
 assert_eq!(request.workspace,Path::new("work"));
 assert_eq!(request.store,Path::new("essential/volumes/m05-close-a"));
 assert_eq!(request.digest,APK);assert!(request.fixture.is_none());
 assert_eq!(session::execute("bad",Path::new("absent"),false).err().unwrap().kind(),E::InvalidInput);
 reset(&[]);
 assert_eq!(go(launch(Window::Background),true,false),Err(E::PermissionDenied));
 assert_eq!(events(),["ticket","rotate"]);
 let mut p=launch(Window::Background);
 if let Phase::Preview(_,Some(ref mut l))=p{l.regime=Regime(true)}
 reset(&[]);assert_eq!(go(p,true,true),Err(E::InvalidInput));assert_eq!(events(),["ticket","rotate"]);
 reset(&[]);assert_eq!(go(Phase::Preview(None,None),false,false),Ok(true));
 ordered(&["draw","fresh","seal","identity","request","spawn","drop-command","authorize","wait","rotate"]);
 assert!(!events().contains(&"binding"));assert!(!events().contains(&"endpoint"));
 reset(&[]);assert_eq!(go(launch(Window::Measure(&Record)),true,true),Ok(true));
 ordered(&["ticket","seal","services","spawn","collect","rotate"]);assert!(!events().contains(&"draw"));
}
'''

ARGUMENTS = r'''
fn expected(start:&[&str],suffix:&[&str]){
 let args=ARGS.lock().unwrap();
 let rest=PROFILE.split_ascii_whitespace().chain(["--logs","logs","--user-store","store"]);
 let want=start.iter().copied().chain(rest).chain(suffix.iter().copied()).chain(["files","hash"]).collect::<Vec<_>>();
 assert_eq!(*args,want);
}
fn main(){
 if std::env::var_os("INVALID").is_some(){
  reset(&[]);assert_eq!(go(launch(Window::Background),true,true),Ok(true));
  assert_eq!(argument("AETHER_TEST_BINDER_CAPTURE"),None);
  assert_eq!(argument("AETHER_TEST_APP_SCRIPT"),None);assert!(!events().contains(&"script"));return;
 }
 let exe=std::env::current_exe().unwrap();
 let prefix=["-I","tools/android_session/hosted.py",exe.to_str().unwrap(),"window","fd","fd","fd","inherit"];
 let boundary="D SystemServerTiming: UpdateWatchdogTimeout";
 reset(&[]);assert_eq!(go(Phase::Install,false,true),Ok(true));
 for key in ["MEDIA_JNI","NO_WALLPAPER","PREPARE_AUDIO","NO_MEDIA_METRICS","LOCAL_CODECS"] {
  assert_eq!(argument(&format!("AETHER_TEST_{key}")),Some(Some("1".into())));
 }
 expected(&prefix,&["--window-manager-boundary",boundary,"--launch-mode","hosted","--keystore","create","--install-activity"]);
 assert_eq!(argument("AETHER_TEST_ACTIVATION_TRACE"),None);
 assert!(!events().contains(&"verified"));assert!(!events().contains(&"pending"));
 reset(&[]);assert_eq!(go(Phase::Prepare,false,true),Ok(true));
 expected(&prefix,&["--window-manager-boundary",boundary,"--launch-mode","direct","--reopen-users","--keystore","reopen","--prepare-user","--launch-activity"]);
 ordered(&["prepare","pending","bind"]);
 for (w,s) in [(Window::Measure(&Record),"-1"),(Window::Interactive(0),"0"),(Window::Background,"0")]{
  reset(&[]);assert_eq!(go(launch(w),true,true),Ok(true));
  expected(&prefix,&["--visual-window",s,"--launch-mode","direct","--reopen-users","--keystore","reopen","--core-admission","--launch-activity"]);
  assert_eq!(events().contains(&"script"),s!="-1");
  assert_eq!(argument("AETHER_TEST_POISON"),Some(None));assert_eq!(argument("AETHER_LAB_MOCK"),Some(None));
  assert_eq!(argument("AETHER_TEST_BINDER_CAPTURE"),Some(Some("x".repeat(1024))));
  assert_eq!(argument("AETHER_TEST_BINDER_COUNT"),Some(Some("1".into())));
  assert_eq!(argument("AETHER_TEST_CORE_UPTIME"),Some(Some("1,2,19".into())));
 }
 reset(&[]);assert_eq!(go(Phase::Preview(None,None),true,false),Ok(true));
 expected(&["tests/differential/binder-domain.py"],&["--window-manager-boundary",boundary,"--launch-mode","direct","--reopen-users","--keystore","reopen","--core-admission","--launch-activity"]);
 assert_eq!(argument("AETHER_LAB_MOCK"),None);
 assert_eq!(argument("AETHER_TEST_BINDER_COUNT"),None);
 assert_eq!(session(Path::new("."),Path::new("store"),Path::new("files/app"),APK,Phase::Install,LaunchLogs::Off,None).unwrap_err().kind(),E::AlreadyExists);
 assert!(session(Path::new("."),Path::new("store"),Path::new("files/app"),APK,Phase::Open,LaunchLogs::Off,None).unwrap());
 ordered(&["admit","wait"]);
}
'''

ADMISSION = r'''
fn main(){
 reset(&["deny2"]);assert_eq!(go(launch(Window::Measure(&Record)),false,true),Err(E::PermissionDenied));
 ordered(&["evaluator","binding","cleanup","rotate"]);
 assert!(!events().contains(&"services"));assert!(!events().contains(&"spawn"));
 for fail in ["verified","binding","inherit","scratch","identity","request","snapshot","system","apex","boot","pending","bind","evaluator","services","spawn"]{
  reset(&[fail]);assert!(go(launch(Window::Measure(&Record)),false,true).is_err());
  assert!(events().contains(&fail));assert!(!events().contains(&"wait"));
  assert!(!events().contains(&"spawn")||fail=="spawn");
  assert_eq!(events().last(),Some(&"rotate"));
 }
 let mut p=launch(Window::Background);
 if let Phase::Preview(_,Some(ref mut l))=p{l.entry.owner=[8;16];}
 reset(&[]);assert_eq!(go(p,true,true),Err(E::PermissionDenied));assert!(!events().contains(&"request"));
 reset(&["send"]);assert_eq!(go(launch(Window::Measure(&Record)),false,true),Err(E::UnexpectedEof));
 assert!(!events().contains(&"authorize"));
 ordered(&["verified","endpoint","endpoint","endpoint","binding","inherit","scratch","identity","request","snapshot","system","apex","boot","pending","bind","evaluator","binding","services","spawn","drop-command","send","manifest","wait","collect","finish","cleanup","binding","rotate"]);
}
'''

COLLECTION = r'''
fn main(){
 reset(&["policy","ready"]);assert_eq!(go(launch(Window::Background),true,true),Err(E::BrokenPipe));
 ordered(&["drop-command","send","authorize","manifest","wait","terminal","rotate"]);
 assert_eq!(events().iter().filter(|v|**v=="ready").count(),2);
 assert!(!events().contains(&"pm"));
 reset(&["lost"]);assert_eq!(go(launch(Window::Background),true,true),Ok(false));assert!(!events().contains(&"terminal"));
 reset(&["status"]);fs::remove_file("logs/activation.jsonl").unwrap();
 assert_eq!(go(launch(Window::Background),true,true),Ok(false));assert!(!events().contains(&"terminal"));
 // Wait failure in the diagnostic branch has no detached observers.
 reset(&["wait"]);assert_eq!(go(Phase::Preview(None,None),false,false),Err(E::Interrupted));
 assert!(!events().contains(&"terminal"));ordered(&["wait","rotate"]);
}
'''

RECEIPT = r'''
fn main(){
 let measure=||launch(Window::Measure(&Record));
 reset(&["send","deny3"]);assert_eq!(go(measure(),false,true),Err(E::PermissionDenied));
 ordered(&["send","collect","good","finish","cleanup","binding","rotate"]);
 reset(&[]);assert_eq!(go(measure(),false,true),Ok(true));
 ordered(&["wait","pm","managed","collect","good","finish","cleanup","binding","rotate"]);
 reset(&["pm","finish"]);assert_eq!(go(measure(),false,true),Err(E::WriteZero));
 ordered(&["pm","failed","finish","cleanup","rotate"]);assert!(!events().contains(&"managed"));
 reset(&["pm","send"]);assert_eq!(go(measure(),false,true),Err(E::InvalidData));
 assert!(!events().contains(&"collect"));
 reset(&["managed"]);assert_eq!(go(measure(),false,true),Err(E::InvalidInput));
 assert!(!events().contains(&"collect"));ordered(&["managed","failed","finish","cleanup"]);
 reset(&["collect"]);assert_eq!(go(measure(),false,true),Err(E::InvalidInput));
 ordered(&["collect","failed","finish","cleanup"]);
 reset(&["send"]);assert_eq!(go(measure(),false,true),Err(E::UnexpectedEof));
 ordered(&["send","wait","pm","managed","collect","good","finish","cleanup","binding"]);
}
'''
