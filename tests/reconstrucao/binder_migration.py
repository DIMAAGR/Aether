"""Transfer proofs only. Read censuses as data, never execute a legacy case."""
import csv
import hashlib
import tempfile
import unittest
from collections import Counter
from pathlib import Path

from .selecao import ROOT, function, pilot


ACT = ROOT / "src/core/app/activity"
BD = ACT / "binder_domain"
PREFIX = "core::app::activity::binder_domain::"
MODULES = {
    "binder_domain": "",
    "artd": "artd::",
    "binder_grants": "grants::",
    "binder_services": "services::",
    "installer": "installer::",
    "managed": "managed::",
    "direct_domain": "direct::",
    "angle": "direct::angle::",
    "presenter": "direct::presenter::",
}
IGNORED = [
    PREFIX + "artd::tests::confined_artd_denies_private_data_and_writes",
    PREFIX + "direct::tests::direct_files_match_consumers",
]
# Prefixes of the original test regions include helpers and ignore markers.
SUITES = {
    "mod.rs": (2218, "11247331ecc0339bbf193af5c232ccd811e1cc7dc7e02ae73858938ee951469f"),
    "artd.rs": (10434, "1c9634c35add1f90ac34ca74b6e9824756d357cc0ed882e63a9dd2184a54876d"),
    "grants.rs": (4500, "7b5e386d02c55a6e672aa54f6d70dc80be3d8abf35c9b173129a548b805366a7"),
    "services.rs": (7367, "1bcff153b305db9de189a1b19050eb294f5b228a9fab559f8002e2ceec957ca9"),
    "installer.rs": (8296, "1b087353166638935b4740223060a30daf95b7e8112ec22fd24cf975e73f7adf"),
    "managed.rs": (6048, "a617f1951c43e6b7616bd08fd6d63a70a3eacb1e2762cd715d1b63aa2b578064"),
    "direct/mod.rs": (9523, "5fc97df72be841684fece98d47b79dbc56c889cf762ce399f95297fbdd136f81"),
}


def expected_cases():
    cases = [PREFIX + "services::reconstrucao_stop::status_is_not_proof_of_a_stop_request"]
    origins = {str((ACT / (key + ".rs")).relative_to(ROOT)): module
               for key, module in MODULES.items()}
    with (ROOT / "docs/research/reconstrucao/legado.tsv").open() as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            if row["origem"] in origins:
                suite = "" if row["nome"] == "launcher_requests_are_whole_and_known" else "tests::"
                cases.append(PREFIX + origins[row["origem"]] + suite + row["nome"])
    return cases


def compare_lists(before, before_ignored, after, after_ignored):
    """Require the entire reviewed subtree, regardless of libtest ordering."""
    cases = expected_cases()
    if len(cases) != 40 or len(set(cases)) != 40 or not set(IGNORED) <= set(cases):
        raise ValueError("historical census")
    for path, expected in [(before, cases), (before_ignored, IGNORED),
                           (after, cases), (after_ignored, IGNORED)]:
        rows = Counter(line for line in path.read_text().splitlines() if line.startswith(PREFIX))
        if rows != Counter(name + ": test" for name in expected):
            raise ValueError("Binder census diverged: " + path.name)
    return len(cases), len(IGNORED)


class BinderMigration(unittest.TestCase):
    def participant_source(self, path):
        source = BD / path
        self.assertTrue(source.is_file(), f"missing separate owner {path}")
        return source.read_text()

    def test_transfer(self):
        for stem in MODULES.keys() - {"angle", "presenter"} | {"child_sample"}:
            self.assertFalse((ACT / (stem + ".rs")).exists(), stem)
        for path, (size, digest) in SUITES.items():
            body = (BD / path).read_bytes()
            region = body[body.index(b"#[cfg(test)]"):]
            if path == "services.rs":
                # The typed fixture replaced exactly one name at 23ccd79a.
                # Reconstruct the transferred bytes without changing their digest.
                typed = b"stop_sample: Some((root.clone(), ChildEvent::ProviderStop)),"
                self.assertEqual(region.count(typed), 1)
                self.assertIn(typed, region[:size])
                region = region.replace(typed, b'stop_sample: Some((root.clone(), "provider")),', 1)
            self.assertEqual(hashlib.sha256(region[:size]).hexdigest(), digest, path)
        for parent, item in [("mod.rs", "Domain"), ("mod.rs", "Broker"),
                             ("direct/mod.rs", "Direct")]:
            source = (BD / parent).read_text()
            self.assertIn("struct " + item + " {", source)
            self.assertNotIn("impl " + item + " {", source)
        for path, methods in [("participants.rs", ["prepare", "launch"]),
                              ("broker.rs", ["supervise"])]:
            for method in methods:
                self.assertIn("pub(in super::super) fn " + method, (BD / path).read_text())
        source = (BD / "direct/participants.rs").read_text()
        self.assertIn("pub(super) fn prepare", source)
        self.assertIn("pub(super) unsafe fn supervise", source)

    def test_lists(self):
        cases = expected_cases()
        self.assertEqual(len(set(cases)), 40)
        self.assertTrue(set(IGNORED) <= set(cases))
        with tempfile.TemporaryDirectory() as tmp:
            def listing(name, data):
                path = Path(tmp) / name
                path.write_text("outside::probe: test\n" + "".join(x + ": test\n" for x in data))
                return path

            before = listing("before", cases)
            skipped = listing("skipped", IGNORED)
            after = listing("after", reversed(cases))
            still = listing("still", reversed(IGNORED))
            self.assertEqual(compare_lists(before, skipped, after, still), (40, 2))
            for wrong in [[], cases[:-1], cases * 2, cases[1:] + [PREFIX + "renamed"],
                          cases + [PREFIX + "unplanned"]]:
                with self.assertRaises(ValueError):
                    compare_lists(before, skipped, listing("wrong", wrong), still)
            for wrong in [[], IGNORED[:1], IGNORED * 2, [cases[0], cases[1]]]:
                with self.assertRaises(ValueError):
                    compare_lists(before, listing("wrong", wrong), after, still)

    def test_launch(self):
        text = self.participant_source("participants.rs")
        body = text[text.index("        let mut clients = Vec::with_capacity"):].split(
            "        Ok(Broker {", 1)[0]
        # At this boundary the bindings, command and property descriptors have
        # been checked. Only exercise the participant loop and publication.
        layout = (ACT / "broker_layout.rs").read_text()
        roles = layout[layout.index("pub(super) fn roles"):].split("\n}")[0] + "\n}"
        pilot(EVENTS + r'''
use std::borrow::Cow;
#[derive(Copy, Clone)] struct AdmittedApp;
impl AdmittedApp {fn stem(self)->&'static str {"app"}}
use Principal::*;
#[derive(Copy, Clone)]
enum Principal {ServiceManager,SystemServer,Apexd,Health,Lmkd,AudioServer,Gatekeeper,
    Keystore,GraphicsAllocator,VisualProbe(AdmittedApp),Shell,Netd,Vold,Installd}
type Role = (Cow<'static,str>,Principal);
mod layout {use super::*;
''' + roles + r'''
}
struct Domain { roles:Vec<Role>, installer:Plan, managed:System, trace:bool, command:Command }
struct Command;
impl Drop for Command {fn drop(&mut self){event(904)}}
impl Command {fn spawn(&mut self)->io::Result<Child>{event(903); Ok(Child)}}
struct Child;
impl Child {fn id(&self)->u32{event(905); 42}}
struct Running(Child);
struct System;
impl System {fn bind(self,_:(),_:(),_:(),_:UnixStream,_:(),_:UnixStream){event(801)}}
struct Plan;
impl Plan {fn bind(self,_:(),_:UnixStream,_:UnixStream)->io::Result<()>{event(802); Ok(())}}
struct Service;
impl Service {
 fn profile(role:&str)->Option<()> {if role=="lmkd"{event(800)} Some(())}
 fn prepare(_:(),_:&mut Command,_:(),_:UnixStream,_:UnixStream)->io::Result<Self>{Ok(Self)}
 fn manager_grants(&mut self,_:(),_:(),_:())->io::Result<()>{event(803); Ok(())}
}
mod process {use super::*; pub fn inherit_adapter_endpoint(_:&mut Command,s:UnixStream){event(100+s.0)}}
mod session {use super::*; pub fn grant_trace(_:&mut Command,b:bool,_:()){assert!(b); event(902)}}
mod unix_rights {use super::*; pub fn send_marked_file(bad:usize,f:&File)->io::Result<()>{
 event(300+f.0); if bad==f.0 {Err(io::ErrorKind::BrokenPipe.into())} else {Ok(())}
}}
type File = UnixStream;
type OwnedFd = UnixStream;
struct Control(usize);
impl Control {
 fn as_fd(&self)->usize{self.0}
 fn write_all(&mut self,b:&[u8])->io::Result<()>{assert_eq!(b,&42u32.to_le_bytes());event(906); Ok(())}
 fn set_read_timeout(&self,t:Option<()>)->io::Result<()>{assert!(t.is_none());event(907);Ok(())}
}
impl Domain {
 fn exercise(mut self,mut control:Control)->io::Result<()>{
   let command=&mut self.command;
   let (logs,store,binding,system_properties)=((),(),(),());
   let mut manager=Some(((),(),()));
''' + body + r'''
   Ok(())
 }
}
fn run(app:Option<AdmittedApp>, bad:usize)->io::Result<()> {
 reset(0);
 Domain{roles:layout::roles(app),installer:Plan,managed:System,trace:true,command:Command}
   .exercise(Control(bad))
}
fn main(){
 for (app,n) in [(None,13),(Some(AdmittedApp),15)]{
  run(app,0).unwrap();
  let mut expected=Vec::new();
  let mut files=Vec::new();
  let mut pairs=0;
  for i in 0..n{
   pairs+=1; expected.push(100+pairs);
   if i!=5{pairs+=1}
   if i==0{expected.push(803)}
   if i==1{expected.push(801)}
   if i==4{expected.push(800)}
   if i==n-4{expected.push(802)}
   files.push(300+pairs);
  }
  expected.extend([902,903,904]); expected.extend(&files); expected.extend([905,906,907]);
  assert_eq!(events(),expected);
  assert_eq!(run(app,files[5]-300).unwrap_err().kind(),io::ErrorKind::BrokenPipe);
  assert_eq!(events(),expected[..expected.len()-n-3+6]);
 }
}
''')

    def test_monitor(self):
        impls = self.participant_source("broker.rs").split("impl Drop for Broker {", 1)[1]
        # The probe is a binary crate without the two enclosing modules.
        impls = impls.replace("pub(in super::super) fn supervise", "fn supervise")
        service = (ROOT / "src/core/services/concurrency/mod.rs").read_text()
        service = service[service.index("pub(in crate::core) fn collect_scoped"):]
        service = service.replace("pub(in crate::core)", "pub(crate)")
        service = service.replace("std::thread::ScopedJoinHandle<'scope, io::Result<()>>",
                                  "crate::std::thread::Job")
        completion = ROOT / "src/core/contracts/completion.rs"
        pilot(MONITOR + f'\nmod core {{pub mod contracts {{#[path="{completion}"] pub mod completion;}}'
              + "\npub mod services {pub mod concurrency {use crate::io;\n"
              + service + "\n}}}\nimpl Drop for Broker {" + impls + MONITOR_CASES)

    def test_direct(self):
        source = self.participant_source("direct/participants.rs")
        prepare = source[source.index("    pub(super) fn prepare("):].split("\n    }", 1)[0]
        confine = function((ACT / "app_worker.rs").read_text(), "confine")
        pilot(EVENTS + DIRECT.replace("CONFINE_BODY", confine)
              + prepare.replace("pub(super) fn", "fn") + "\n    }\n}" + DIRECT_CASES)


EVENTS = r'''
use std::{cell::{Cell,RefCell},io};
thread_local!{
 static EVENTS:RefCell<Vec<usize>>=RefCell::new(Vec::new());
 static PAIRS:Cell<usize>=Cell::new(0);
 static FAIL:Cell<usize>=Cell::new(0);
}
fn event(id:usize){EVENTS.with(|e|e.borrow_mut().push(id))}
fn events()->Vec<usize>{EVENTS.with(|e|e.borrow().clone())}
fn reset(fail:usize){EVENTS.with(|e|e.borrow_mut().clear()); PAIRS.set(0); FAIL.set(fail)}
struct UnixStream(usize);
impl UnixStream {
 fn pair()->io::Result<(Self,Self)>{
  let i=PAIRS.get()+1; PAIRS.set(i);
  if FAIL.get()==i{return Err(io::ErrorKind::Other.into())}
  Ok((Self(i),Self(i)))
 }
}
'''

DIRECT = r'''
use std::{path::Path, sync::mpsc::Receiver};
struct PrivateDisplay {windows:Option<Window>,active:bool}
struct Window{app:u8}
impl PrivateDisplay{fn active(&self)->bool{self.active}}
mod binder{pub struct Arrival;}
struct Notify;
impl Notify{fn try_clone(&self)->io::Result<Notify>{event(2);Ok(Notify)}}
mod fd_events{use super::*;
 pub fn pipe(b:bool)->io::Result<[Notify;2]>{assert!(b);event(1);Ok([Notify,Notify])}
}
#[derive(Debug,PartialEq)]
enum Principal {ServiceManager,HostedActivity(u8),VisualProbe(u8),Installd,Vold,
 GraphicsAllocator,AudioServer,MediaServer}
struct ManagerChannel{arrivals: Option<Receiver<binder::Arrival>>}
impl ManagerChannel{
 fn new(s:UnixStream)->Self{assert_eq!(s.0,9);Self{arrivals:None}}
 fn subscribe(&mut self){event(3)}
}
struct Service;
struct Command; struct Stdio;
impl Stdio{fn null(){}}
impl Command{
 fn env(&mut self,name:&str,_:())->&mut Self{
  event(match name{"TMPDIR"=>8,"fixture"=>9,_=>panic!("unexpected env")});self
 }
 fn stdin(&mut self,_:()){}
}
impl Service{
 fn profile(name:&str)->Option<()>{
  assert_eq!(name,"servicemanager");event(4); (FAIL.get()!=11).then_some(())
 }
 fn command(_:&(),_:Option<()>,_:&Path,m:UnixStream)->io::Result<Command>{
  assert_eq!(m.0,1); event(5); Ok(Command)
 }
 fn manager_endpoints(_:&mut Command,_:Notify,a:UnixStream,p:UnixStream){
  assert_eq!((a.0,p.0),(9,10));event(6)
 }
}
mod platforms{
 pub mod runtime{pub fn root(){}}
 pub mod memory{pub mod file{pub fn temporary_directory()->std::io::Result<()>{Ok(())}}}
}
mod app_worker{
 use super::*;
 pub struct OpeningChannels{pub activity:UnixStream,pub installd:UnixStream,
    pub vold:UnixStream,pub worker:UnixStream,pub allocator:UnixStream}
 pub const CONFINEMENT:&str="fixture";
 pub struct Guard;
 mod confinement{pub type Profile=super::Guard;}
 CONFINE_BODY
 impl Guard{pub fn text(&self){}}
 pub fn hosted_base(_:(),_:&Path)->io::Result<Guard>{event(7);Ok(Guard)}
}
struct Direct{
 participants:Vec<(UnixStream,Principal,Option<[Notify;2]>)>,
 display:(usize,PrivateDisplay), manager:ManagerChannel, properties:UnixStream,
}
struct Clients{opening:app_worker::OpeningChannels,manager:Command,ready:(),silent:[UnixStream;2]}
impl Direct {
'''
DIRECT_CASES = r'''
fn run(windows:bool,active:bool,fail:usize)->io::Result<(Direct,Clients)> {
 reset(fail);
 Direct::prepare(PrivateDisplay{windows:windows.then_some(Window{app:7}),active},Path::new("."),None)
}
fn main(){
 use Principal::*;
 use io::ErrorKind::*;
 for (w,a,f,kind,cost) in [(false,false,0,PermissionDenied,0),(true,false,0,NotConnected,0),
     (true,true,11,InvalidInput,10),(true,true,7,Other,7)]{
   assert_eq!(run(w,a,f).err().unwrap().kind(),kind);
   assert_eq!(PAIRS.get(),cost);
   assert!(!events().contains(&5));
 }
 let (d,c)=run(true,true,0).unwrap();
 assert_eq!(events(),vec![1,2,3,4,5,6,7,8,9]);
 assert_eq!(PAIRS.get(),10);
 assert_eq!((d.display.0,d.properties.0),(1,10));
 assert_eq!(d.participants.len(),8);
 for (i,((s,p,n),role)) in d.participants.into_iter().zip([ServiceManager,HostedActivity(7),
    VisualProbe(7),Installd,Vold,GraphicsAllocator,AudioServer,MediaServer]).enumerate(){
    assert_eq!((s.0,p,n.is_some()),(i+1,role,i==0));
 }
 let x=c.opening;
 assert_eq!([x.activity.0,x.worker.0,x.installd.0,x.vold.0,x.allocator.0,
    c.silent[0].0,c.silent[1].0],[2,3,4,5,6,7,8]);
}
'''

# Deterministic scheduler for precedence, drop order and cost. No real threads.
MONITOR = r'''
extern crate std as host;
use host::{cell::{Cell,RefCell}, io};
thread_local! {
 static TRACE:RefCell<Vec<usize>>=RefCell::new(Vec::new());
 static SCENARIO:Cell<usize>=Cell::new(0);
 static ROUND:Cell<usize>=Cell::new(0);
}
fn mark(n:usize){TRACE.with(|v|v.borrow_mut().push(n))}
fn trace()->Vec<usize>{TRACE.with(|v|v.borrow().clone())}
mod std {
 pub use host::iter;
 pub mod thread{
  use super::super::*;
  pub struct Scope;
  pub fn scope<T>(f:impl FnOnce(&Scope)->T)->T{f(&Scope)}
  pub struct Job(io::Result<()>,usize);
  pub struct Builder;
  impl Builder {
   pub fn new()->Self{Self}
   pub fn spawn_scoped(self,s:&Scope,f:impl FnOnce()->io::Result<()>)->io::Result<Job>{
    if SCENARIO.get()==5+trace().len(){return Err(io::ErrorKind::WouldBlock.into())}
    Ok(s.spawn(f))
   }
  }
  impl Scope{
   pub fn spawn(&self,f:impl FnOnce()->io::Result<()>)->Job{
    let value=f(); Job(value,*trace().last().unwrap())
   }
  }
  impl Job{
   pub fn join(self)->host::thread::Result<io::Result<()>>{
    mark(self.1+10);
    if (self.1==3 && SCENARIO.get()==4) || SCENARIO.get()==8 {Err(Box::new(()))}else{Ok(self.0)}
   }
  }
 }
}
struct Worker(usize);
impl Worker{
 fn serve(self)->io::Result<()>{mark(self.0);
  if SCENARIO.get()==3{Err(io::Error::other("worker"))}else{Ok(())}
 }
}
struct Running;
impl Drop for Running{fn drop(&mut self){mark(90)}}
struct Control(usize);
impl Control{
 fn as_fd(&self)->usize{self.0}
 fn read_exact(&mut self,b:&mut [u8])->io::Result<()>{b[0]=88;Ok(())}
}
struct Service{control:Control}
impl Service{
 fn advance(&mut self,_:&())->io::Result<bool>{mark(40+self.control.0);Ok(true)}
}
impl Drop for Service{fn drop(&mut self){mark(50+self.control.0)}}
mod services{
 use super::*;
 pub fn request(_:&mut Control,_:&mut Running,b:bool,op:u8)->io::Result<bool>{
  assert!(!b);assert_eq!(op,88);mark(60);Ok(true)
 }
}
mod fd_events{
 use super::*;
 pub struct Interest{pub fd:usize,pub read:bool,pub write:bool}
 pub struct Event{pub read:bool,pub error:bool,pub hangup:bool,pub invalid:bool}
 pub fn poll(i:&[Interest],_:Option<()>)->io::Result<Vec<Event>>{
  let n=ROUND.get(); ROUND.set(n+1);assert!(n<3);mark(20+i.len());
  assert!(i.iter().all(|x|x.read && !x.write));
  let expected:&[usize]=if n==2{&[0,3]}else{&[0,1,2,3]};
  assert_eq!(i.iter().map(|x|x.fd).collect::<Vec<_>>(),expected);
  match SCENARIO.get(){
   0 if n==0=>return Err(io::ErrorKind::Interrupted.into()),
   3|4=>return Err(io::Error::other("monitor")),
   _=>{}
  }
  Ok(i.iter().map(|x|Event{read:match SCENARIO.get(){
     0 if n==1=>x.fd==1 || x.fd==2,
     1=>x.fd==0,
     _=>true
  },error:false,hangup:false,invalid:false}).collect())
 }
}
struct Broker{
 artd:Option<Worker>,installer:Option<Worker>,managed:Option<Worker>,
 child:Running,control:Control,services:Vec<Service>,grants:(),
}
'''
MONITOR_CASES = r'''
fn exercise(id:usize)->io::Result<()>{
 TRACE.with(|v|v.borrow_mut().clear());ROUND.set(0);SCENARIO.set(id);
 Broker{artd:(id!=0).then_some(Worker(3)),installer:Some(Worker(2)),managed:Some(Worker(1)),
 child:Running,control:Control(0),services:(1..=3).map(|i|Service{control:Control(i)}).collect(),
 grants:()}.supervise()
}
fn main(){
 exercise(0).unwrap();
 assert_eq!(trace(),vec![24,24,42,52,41,51,22,43,53,60,90]);
 assert_eq!(exercise(1).unwrap_err().to_string(),"Binder exited with pending services");
 assert_eq!(trace(),vec![1,2,3,24,60,51,52,53,90,13,12,11]);
 exercise(2).unwrap();
 assert_eq!(trace(),vec![1,2,3,24,43,53,42,52,41,51,60,90,13,12,11]);
 assert_eq!(exercise(3).unwrap_err().to_string(),"monitor");
 assert_eq!(trace(),vec![1,2,3,24,51,52,53,90,13,12,11]);
 assert_eq!(exercise(4).unwrap_err().to_string(),"artd supervisor failed");
 assert_eq!(trace(),vec![1,2,3,24,51,52,53,90,13,12,11]);
 for (id,events) in [(5,vec![51,52,53,90]),(6,vec![1,51,52,53,90,11]),
                     (7,vec![1,2,51,52,53,90,12,11])]{
   assert_eq!(exercise(id).unwrap_err().kind(),io::ErrorKind::WouldBlock);
   assert_eq!(trace(),events);
 }
 assert_eq!(exercise(8).unwrap_err().to_string(),"artd supervisor failed");
 assert_eq!(trace(),vec![1,2,3,24,43,53,42,52,41,51,60,90,13,12,11]);
}
'''
