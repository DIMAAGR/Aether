"""AET-249. Pending work, terminal callbacks and ordered broadcast delivery."""
import unittest

from .facade_owners import network_source

from .account_choice import counter, part
from .selecao import ROOT, function
from .constant_modules import pilot
from .wire_text import HARNESS


ANDROID = ROOT / "src/subsystems/android"
AUTHORITY = ANDROID / "activity/authority"
BINDER = ANDROID / "binder"


def base():
    parcel = (BINDER / "parcel/mod.rs").read_text()
    limit = next(l for l in parcel.splitlines() if "const MAX_PARCEL:" in l)
    parent = (AUTHORITY / "requests.rs").read_text().replace("pub(super) fn ", "fn ")
    return (HARNESS.split("const VALUES:")[0] + "use crate::core::constants::units::KIB;\n" + limit + "\n"
            + f'#[path="{BINDER}/wire.rs"] pub mod wire;\n'
            + f'#[path="{BINDER}/kept.rs"] mod kept;\n'
            + f'#[allow(unfulfilled_lint_expectations)] #[path="{BINDER}/bundle/mod.rs"] pub mod bundle;\n'
            + f'#[path="{ANDROID}/intent/mod.rs"] mod intent;\n'
            + "pub mod android { pub mod binder {pub use crate::{wire,bundle};pub mod refusal {pub fn note(line:std::fmt::Arguments){eprintln!(\"{line}\")}}}\n"
            + "pub mod package {pub mod parcel_info {pub(crate) use crate::ActivityInfo;} } }\n"
            + "mod subsystems {pub use crate::android;}\n" + BASE
            + function(parent, "malformed") + "\n" + function(parent, "unanswered") + "\n"
            + function(parent, "finish") + "\n")


BASE = r"""
use std::{io,time::{Instant,Duration}};
use intent::Intent;
use bundle::PrivateExtras;
const EX_BAD_PARCELABLE:i32=-2;
const EX_ILLEGAL_STATE:i32=-5;
const EX_SECURITY:i32=-1;
const EX_UNSUPPORTED_OPERATION:i32=-7;
#[derive(Debug)]
enum Refusal{Exception(i32,String)}
struct Call<'a>{node:u64,code:u32,parcel:&'a[u8],objects:&'a[u64]}
#[derive(Debug,PartialEq)]
struct Parcel{bytes:Vec<u8>,offsets:Vec<u64>}
impl Parcel{fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{Self{bytes,offsets}}}
struct Name{name:Option<String>}
struct Component{item:Name,process_name:Option<String>}
pub(crate) struct ActivityInfo{component:Component}
impl ActivityInfo{fn write_to(&self,w:&mut Writer){w.i32(37);}}
"""


def jobs(case):
    folder = AUTHORITY / "jobs"
    front = (folder / "mod.rs").read_text()
    protocol = (folder / "protocol.rs").read_text()
    constraints = (folder / "constraints.rs").read_text().removeprefix("use super::*;\n\n")
    execution = (folder / "execution.rs").read_text()
    source = (front[:front.index("struct Run {")] + constraints[:constraints.index("impl Job {")]
              + part(front, "struct Run {", "impl Jobs {") + part(protocol, "impl Asked {", "impl Job {")
              + constraints[constraints.index("impl Job {"):].rstrip()[:-1]
              + part(protocol, "    /// `JobParameters", "impl<A: App>")
              + part(front, "impl Jobs {", "fn denied(") + protocol[protocol.index("impl<A: App>"):]
              + execution + front[front.index("fn denied("):]).replace("pub(in super::super) fn ", "pub(super) fn ")
    support = network_source()
    service = (ANDROID / "facades/state.rs").read_text()
    parent = (AUTHORITY / "transport.rs").read_text()
    owner = (part(source, "pub(super) const FIRST_JOB_NODE:", "impl Asked {")
             + part(source, "impl Job {", "/// A `ParceledListSlice<JobInfo>`, whole.")
             + part(source, "fn write_jobs<", "impl<A: App> ActivityAuthority"))
    owner = counter(owner, "fn running(&self, id: u64) -> Option<usize> {", "LOOKUPS")
    methods = (part(source, "    pub(super) fn job_call(", "    fn schedule_job(")
               + part(source, "    /// `closeAndCleanupJobLocked`", "    fn bind_job("))
    network = (part(support, "#[derive(Clone, Debug, PartialEq, Eq)]\nstruct Current", "fn write_bytes(")
               + "impl Networks {\n" + part(support, "    fn refresh(", "    pub(super) fn answer(")
               + "}\nimpl Facades {\n" + part(service, "    pub(crate) fn tell_network_callbacks(",
                                                     "    /// Tell the listeners whose alarm")
               + "}\n")
    # Observe the two real event-source calls in source order. No real route socket.
    turn = sorted(["facades.tell_network_callbacks()", "self.attend_jobs()"], key=parent.index)
    steps = "".join("self.facades.as_mut().unwrap().tell_network_callbacks();"
                    if t.startswith("facades") else t+";" for t in turn)
    # Binder and ConnectivityManager both have an INTERFACE constant.
    constants = part(support, "pub(super) const GET_ACTIVE_NETWORK:", "pub(super) fn known(")
    network += (constants.replace("const INTERFACE:", "const ETHERNET_INTERFACE:")
                + part(support, "/// ACCESS_NETWORK_STATE", "/// The addresses")
                + part(support, "pub(crate) struct Capabilities", "fn denied(")
                + "impl Networks {\n" + part(support, "    fn register(", "/// Per delivery pass")
                .replace("call: &Call<", "call: &Client<"))
    pilot(base() + "static LOOKUPS:AtomicUsize=AtomicUsize::new(0);\n"
          + "mod jobs {use super::*;use crate::android::binder::refusal::note;use crate::core::constants::android::parcel::{EX_SERVICE_SPECIFIC, EX_NULL_POINTER};\n" + owner + NETWORK + network + JOBS + methods
          + "fn turn(&mut self){" + steps + "}\n}\n"
          + function(source, "denied") + "\n" + function(source, "elapsed") + "\n"
          + case + "\n}\nfn main(){jobs::run()}\n")


NETWORK = r"""
use std::{cell::RefCell,collections::BTreeMap,os::fd::{AsFd,BorrowedFd}};
type Link=i32;
static ATTEMPTS:AtomicUsize=AtomicUsize::new(0);
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PROBES:AtomicUsize=AtomicUsize::new(0);
static ORDER:AtomicUsize=AtomicUsize::new(0);
static FAIL:AtomicUsize=AtomicUsize::new(0);
static NEWS:AtomicUsize=AtomicUsize::new(0);
struct RouteChanges(std::fs::File);
impl RouteChanges {
    fn watch()->io::Result<Self>{
        ATTEMPTS.fetch_add(1,Relaxed);
        if FAIL.load(Relaxed)>0{return Err(io::ErrorKind::Other.into())}
        let file=std::fs::File::open("pilot.rs")?;
        LIVE.fetch_add(1,Relaxed);
        Ok(Self(file))
    }
    fn news(&self)->bool{NEWS.swap(0,Relaxed)!=0}
}
impl Drop for RouteChanges{fn drop(&mut self){LIVE.fetch_sub(1,Relaxed);}}
impl AsFd for RouteChanges {fn as_fd(&self)->BorrowedFd<'_>{self.0.as_fd()}}
fn host_link()->Option<Link>{
    PROBES.fetch_add(1,Relaxed);
    if LIVE.load(Relaxed)==0 && FAIL.load(Relaxed)==0{ORDER.fetch_add(1,Relaxed);}
    LINK.with(|l|l.get())
}
fn state(a:&Owner)->(bool,usize,usize,usize,usize){
    (a.facades.as_ref().unwrap().network_signal().is_some(),ATTEMPTS.load(Relaxed),
     LIVE.load(Relaxed),PROBES.load(Relaxed),ORDER.load(Relaxed))
}
fn demand(a:&mut Owner,id:i32){
    let mut j=job(None,id);j.asked.network=Some(Capabilities::default_network());a.jobs.all.push(j);
}
trait App{fn watch(&self,_:u32)->io::Result<()>{Ok(())} fn forget(&self,_:u32,_:bool)->io::Result<()>{Ok(())}}
impl App for (){}
thread_local!{
    static LINK: std::cell::Cell<Option<Link>>=const{std::cell::Cell::new(None)};
    static NOTICES: RefCell<Vec<i32>>=const{RefCell::new(vec![])};
}
#[derive(Default)]
struct CallbackFields;
fn notify(_:&impl App,h:u32,what:i32,_:&[u8],_:&Current,_:&mut CallbackFields){
    assert_eq!(h,44);
    NOTICES.with(|n|n.borrow_mut().push(what));
}
struct Client<'a>{uid:u32,code:u32,_parcel:&'a[u8]}
struct Facades{app:&'static (),networks:Networks}
"""


JOBS = r"""
// Observe the Binder boundary without constructing a live callback object.
fn push_binder(w:&mut Writer,offsets:&mut Vec<u64>,node:u64){
    offsets.push(w.bytes.len() as u64);
    w.bytes.extend(node.to_le_bytes());
}
const PING:u32=0x5f504e47;
const INTERFACE:u32=0x5f4e5446;
struct Now{elapsed:i64}
impl Now{fn read()->io::Result<Self>{Ok(Self{elapsed:200})}}
enum Holder{Job(u64)}
struct Bind{package_name:String}
struct Start{bind:Bind}
struct Drain{deadline:Option<Instant>}
struct Owner{start:Start,jobs:Jobs,facades:Option<Facades>,drain:Option<Drain>,released:Vec<u64>}
fn owner()->Owner{
    Owner{start:Start{bind:Bind{package_name:"demo".into()}},jobs:Jobs::default(),
          facades:Some(Facades{app:&(),networks:Networks::default()}),drain:None,released:vec![]}
}
fn job(space:Option<&str>,id:i32)->Job {
    Job::new(space.map(str::to_owned),Asked{id,parcel:id.to_le_bytes().to_vec(),..Asked::default()},100)
}
fn running_job(id:u64)->Run{Run{id,service:Some(71),until:900,stopping:None}}
impl Owner{
    fn bound(&self)->bool{true}
    fn schedule_job(&mut self,_:&Call<'_>,_:Option<String>,_:&mut Reader<'_>)->Result<i32,Refusal>{unreachable!()}
    fn cancel_jobs(&mut self,_:impl Fn(&Job)->bool)->Result<(),Refusal>{unreachable!()}
    fn unbind_service(&mut self,holder:Holder)->Result<bool,Refusal>{
        let Holder::Job(id)=holder;self.released.push(id);Ok(true)
    }
    fn stop_job(&mut self,_:usize,_:Stop,_:i64){unreachable!()}
    fn bind_job(&mut self,at:usize,now:i64){self.jobs.all[at].retry(now,None);}
    fn start_bound_jobs(&mut self,_:i64){}
"""


class JobsBroadcasts(unittest.TestCase):
    def test_pending(self):
        jobs(r"""
fn call(a:&mut Owner,code:u32,space:Option<&str>)->(Parcel,(usize,usize)){
    let mut w=Writer::default();w.interface(DESCRIPTOR);
    if code==GET_ALL_PENDING_IN_NAMESPACE{
        match space {
            None => { w.i32(-1); }
            Some(text) => {
                w.i32(text.encode_utf16().count() as i32);
                for unit in text.encode_utf16().chain([0]) {
                    w.bytes.extend(unit.to_le_bytes());
                }
                while w.bytes.len()%4!=0 {w.bytes.push(0);}
            }
        }
    }
    measured(||a.job_call(&Call{code,node:0,parcel:&w.bytes,objects:&[]}))
}
fn expect(r:&mut Reader<'_>,ids:&[i32]){
    assert_eq!(r.i32().unwrap(),1);
    assert_eq!(r.i32().unwrap(),ids.len() as i32);
    if !ids.is_empty(){assert_eq!(r.string().unwrap(),JOB_INFO);}
    for &id in ids{assert_eq!(r.i32().unwrap(),1);assert_eq!(r.i32().unwrap(),id);}
}
pub fn run(){
    let mut a=owner();
    let mut cancelled=job(Some("gone"),1);
    cancelled.run=Some(Run{stopping:Some(Stop::Cancelled),..running_job(1)});
    a.jobs.all.push(cancelled);
    a.jobs.all.push(job(None,3));
    for n in 0..32 {a.jobs.all.push(job(Some(&format!("j{n}")),n));}
    let mut active=job(None,4);active.run=Some(running_job(2));a.jobs.all.push(active);
    let (p,cost)=call(&mut a,GET_ALL_PENDING,None);
    let mut r=Reader::new(&p.bytes);
    assert_eq!(r.i32().unwrap(),0);assert_eq!(r.i32().unwrap(),33);
    assert_eq!(r.nullable_string().unwrap(),None);expect(&mut r,&[3,4]);
    for n in 0..32 {assert_eq!(r.string().unwrap(),format!("j{n}"));expect(&mut r,&[n]);}
    assert!(r.is_empty() && p.offsets.is_empty());
    for (space,ids) in [(None,&[3,4][..]),(Some("j3"),&[3][..]),(Some("gone"),&[][..])] {
        let (p,_)=call(&mut a,GET_ALL_PENDING_IN_NAMESPACE,space);
        let mut r=Reader::new(&p.bytes);
        assert_eq!(r.i32().unwrap(),0);expect(&mut r,ids);assert!(r.is_empty());
    }
    println!("grouped pending jobs {cost:?}");
    assert!(cost.0<=2,"{} allocations for a single grouped response",cost.0);
    a.jobs.all.push(job(Some("💫"),41));
    let (p,_)=call(&mut a,GET_ALL_PENDING_IN_NAMESPACE,Some("💫"));
    let mut r=Reader::new(&p.bytes);
    assert_eq!(r.i32().unwrap(),0);expect(&mut r,&[41]);assert!(r.is_empty());
}
""")
        protocol = (AUTHORITY / "jobs/protocol.rs").read_text()
        self.assertIn("reply.nullable_string(space)", protocol)
        self.assertNotIn("fn write_optional(", protocol)

    def test_parameters_namespace(self):
        jobs(r"""
pub fn run(){
    for (space,encoded) in [
        (None,&[255,255,255,255][..]),
        (Some(""),&[0,0,0,0,0,0,0,0][..]),
        (Some("x"),&[1,0,0,0,120,0,0,0][..]),
        (Some("💫"),&[2,0,0,0,61,216,171,220,0,0,0,0][..]),
    ] {
        let p=job(space,41).parameters(&running_job(7),100,None);
        let mut prefix=Writer::default();
        prefix.interface("android.app.job.IJobService").i32(1).i32(41);
        prefix.bytes.extend_from_slice(encoded);
        prefix.i32(0).i32(0).i32(0); // empty extras, transient, absent clip
        assert_eq!(&p.bytes[..prefix.bytes.len()],prefix.bytes.as_slice(),"namespace {space:?}");
        assert_eq!(p.offsets,[prefix.bytes.len() as u64]);
        let at=prefix.bytes.len();
        assert_eq!(&p.bytes[at..at+8],&(FIRST_JOB_NODE+7).to_le_bytes());
    }
}
""")

    def test_callback(self):
        jobs(r"""
fn tell(a:&mut Owner,id:u64,job:i32,code:u32,again:i32)->i32{
    let mut w=Writer::default();w.interface(CALLBACK).i32(job).i32(again);
    let p=a.job_callback(&Call{code,node:FIRST_JOB_NODE+id,parcel:&w.bytes,objects:&[]});
    Reader::new(&p.bytes).i32().unwrap()
}
pub fn run(){
    let mut a=owner();
    a.jobs.issued=3;
    for (n,id) in [(0,9),(1,8),(2,9)] {
        let mut j=job(Some("n"),id);
        j.run=Some(running_job(n));a.jobs.all.push(j);
    }
    a.jobs.all[0].run.as_mut().unwrap().stopping=Some(Stop::Cancelled);
    assert_eq!(tell(&mut a,3,9,JOB_FINISHED,0),EX_SECURITY);
    assert_eq!(tell(&mut a,1,9,JOB_FINISHED,0),EX_SECURITY);
    assert_eq!(tell(&mut a,1,8,ACKNOWLEDGE_START,1),0);
    assert!(a.released.is_empty());
    LOOKUPS.store(0,Relaxed);
    assert_eq!(tell(&mut a,0,9,ACKNOWLEDGE_STOP,1),0);
    assert_eq!(tell(&mut a,0,9,JOB_FINISHED,0),0);
    assert_eq!(a.released,[0]);
    assert_eq!(tell(&mut a,1,8,JOB_FINISHED,1),0);
    assert_eq!(a.jobs.all[0].failures,1);
    assert_eq!(tell(&mut a,2,9,ACKNOWLEDGE_START,0),0);
    assert_eq!(a.jobs.all.len(),1);assert_eq!(a.released,[0,1,2]);
    assert_eq!(LOOKUPS.load(Relaxed),4,"a single lookup per issued callback");
}
""")

    def test_network(self):
        jobs(r"""
pub fn run(){
    let mut a=owner();
    a.turn();
    demand(&mut a,11);
    a.jobs.all[0].earliest=250;
    a.turn();
    for _ in 0..32{assert_eq!(state(&a),(false,0,0,0,0));}
    a.jobs.all[0].earliest=200;
    a.turn();
    let first=state(&a);
    demand(&mut a,12);
    a.turn();
    a.jobs.all.pop();a.turn();
    let shared=state(&a);
    a.jobs.all.clear();a.turn();
    let idle=state(&a);
    a.turn();
    demand(&mut a,13);a.turn();
    let again=state(&a);
    a.drain=Some(Drain{deadline:Some(Instant::now())});a.turn();
    let drained=state(&a);
    println!("{first:?} {shared:?} {idle:?} {again:?} {drained:?}");
    assert_eq!(first,(true,1,1,1,0));
    assert_eq!(shared,first);
    assert_eq!(idle,(false,1,0,1,0));
    assert_eq!(again,(true,2,1,2,0));
    assert_eq!(drained,(false,2,0,2,0));
}
""")

    def test_shared(self):
        jobs(r"""
pub fn run(){
    let mut a=owner();
    let req=|messenger,satisfiable|Request{messenger,satisfiable,parcel:vec![],told:None};
    let requests=&mut a.facades.as_mut().unwrap().networks.requests;
    requests.insert(1,req(Some(11),false));
    requests.insert(2,req(None,true));
    a.turn();
    assert_eq!(state(&a),(false,0,0,0,0));
    a.facades.as_mut().unwrap().networks.requests.insert(3,req(Some(22),true));
    demand(&mut a,17);a.turn();
    let first=state(&a);
    NEWS.store(1,Relaxed);
    a.jobs.all.clear();a.turn();a.turn();
    let shared=state(&a);
    assert!(a.facades.as_mut().unwrap().networks.died(&(),22));
    a.turn();
    let idle=state(&a);
    demand(&mut a,18);a.turn();a.turn();
    a.facades.as_mut().unwrap().networks.release(&()).unwrap();
    a.jobs.all.clear();a.turn();
    let released=state(&a);
    println!("{first:?} {shared:?} {idle:?} {released:?}");
    assert_eq!(first,(true,1,1,1,0));
    assert_eq!(shared,(true,1,1,2,0));
    assert_eq!(idle,(false,1,0,2,0));
    assert_eq!(released,(false,2,0,3,0));
}
""")

    def test_retry(self):
        jobs(r"""
pub fn run(){
    let mut a=owner();demand(&mut a,1);
    FAIL.store(1,Relaxed);a.turn();
    let failed=state(&a);
    FAIL.store(0,Relaxed);a.turn();a.turn();
    let recovered=state(&a);
    a.jobs.all.clear();a.turn();a.turn();
    demand(&mut a,2);FAIL.store(1,Relaxed);a.turn();
    a.jobs.all.clear();FAIL.store(0,Relaxed);a.turn();
    println!("{failed:?} {recovered:?} {:?}",state(&a));
    assert_eq!(failed,(false,1,0,1,0));
    assert_eq!(recovered,(true,2,1,2,0));
    assert_eq!(state(&a),(false,3,0,3,0));
}
""")

    def test_backoff(self):
        jobs(r"""
pub fn run(){
    let mut a=owner();demand(&mut a,1);
    a.turn();a.turn();
    assert!(state(&a).0);
    a.jobs.all[0].latest=Some(200);
    a.turn();
    assert!(a.jobs.all[0].earliest>200);
    assert_eq!(state(&a),(false,1,0,1,0));
}
""")

    def test_register(self):
        jobs(r"""
fn register(a:&mut Owner,name:&str,messenger:bool)->Result<(),Refusal>{
    let mut w=Writer::default();
    let mut offsets=vec![];
    w.i32(-1).i32(0).i32(2).i32(messenger.into());
    if messenger{w.handle(&mut offsets,44);}
    w.i32(0); w.null_binder();
    w.i32(-1).i32(0).string(name).i32(-1);
    let call=Client{uid:10009,code:REQUEST_NETWORK,_parcel:&w.bytes};
    let mut input=Reader::with_objects(&w.bytes,&offsets);
    a.facades.as_mut().unwrap().networks.register(&(),&call,"demo",&mut input,&mut Writer::default())
}
pub fn run(){
    let mut a=owner();
    LINK.with(|l|l.set(Some(5)));
    assert!(register(&mut a,"demo",true).is_err());
    a.facades.as_mut().unwrap().networks.grants.access=true;
    assert!(register(&mut a,"other",true).is_err());
    register(&mut a,"demo",false).unwrap();a.turn();
    let inactive=state(&a);
    register(&mut a,"demo",true).unwrap();a.turn();a.turn();
    let ready=state(&a);
    NEWS.store(1,Relaxed);a.turn();
    LINK.with(|l|l.set(Some(6)));NEWS.store(1,Relaxed);a.turn();
    LINK.with(|l|l.set(None));NEWS.store(1,Relaxed);a.turn();
    println!("{inactive:?} {ready:?}");
    NOTICES.with(|n|assert_eq!(*n.borrow(),[2,7,4]));
    assert_eq!(inactive,(false,0,0,0,0));
    assert_eq!(ready,(true,1,1,1,0));
}
""")

    def test_confirmed(self):
        broadcasts(r"""
pub fn run(){
    let mut direct=owner();
    let record=message();
    let delivery=Delivery{intent:&record.intent,results:&record.results,ordered:true,sticky:false,assumed:false};
    let (_,budget)=measured(||direct.schedule_receiver(&target(11),&delivery).unwrap());
    let mut a=owner();
    let mut queued=message();
    queued.targets.push(target(11));
    a.broadcasts.confirmed.push(queued);
    let (_,cost)=measured(||a.advance_broadcasts());
    assert_eq!(a.sent,direct.sent);
    assert_eq!(a.broadcasts.confirmed[0].waiting.len(),1);
    assert_eq!(a.broadcasts.confirmed[0].results.code,4);
    a.broadcasts.confirmed[0].targets.push(target(12));
    a.broadcasts.confirmed[0].result_to=Some(target(19));
    a.advance_broadcasts();assert_eq!(a.sent.len(),1);
    assert!(ack(&mut a,7,8,true).is_err());
    assert_eq!(a.sent.len(),1);
    ack(&mut a,3,8,false).unwrap();
    assert_eq!(a.sent.len(),2);
    assert_eq!(a.broadcasts.confirmed[0].results.code,8);
    ack(&mut a,3,9,false).unwrap();
    assert_eq!(a.sent.len(),3);assert_eq!(a.services.releases,[19]);
    assert!(a.broadcasts.confirmed.is_empty());
    assert_eq!(cost,budget,"confirmed dispatch duplicated payload or process");
}
""")

    def test_timeout(self):
        broadcasts(r"""
pub fn run(){
    let mut a=owner();
    let mut record=message();
    let due=Instant::now()+Duration::from_secs(90);
    record.waiting=vec![("main".into(),Instant::now()),("other".into(),due)];
    a.broadcasts.confirmed.push(record);
    a.broadcasts.late.reserve(2);
    // Exclude lazy initialization of stderr from the first diagnostic.
    eprintln!("expiry probe ready");
    let (next,cost)=measured(||a.attend_broadcasts());
    assert_eq!(next,Some(due));assert_eq!(a.broadcasts.late,["main"]);
    assert_eq!(a.broadcasts.confirmed[0].waiting,[("other".to_owned(),due)]);
    a.broadcasts.confirmed[0].waiting.push(("main".into(),due));
    ack(&mut a,3,17,true).unwrap();
    assert!(a.broadcasts.late.is_empty());
    assert_eq!(a.broadcasts.confirmed[0].waiting.len(),2);
    assert_eq!(a.broadcasts.confirmed[0].results.code,4);
    ack(&mut a,3,18,false).unwrap();
    assert_eq!(a.broadcasts.confirmed[0].results.code,18);
    a.receivers_ended("other");
    assert!(a.broadcasts.confirmed.is_empty());
    assert_eq!(cost,(0,0),"temporary expiry list or copied process");
}
""")


def broadcasts(case):
    folder = AUTHORITY / "broadcasts"
    front = (folder / "mod.rs").read_text()
    delivery = (folder / "delivery.rs").read_text()
    filters = (folder / "filters.rs").read_text()
    source = (front[:front.index("struct Delivery")] + part(delivery, "impl Results", "impl<A: App>")
              + part(front, "struct Delivery", "impl Broadcasts")
              + filters[filters.index("/// `Parcel.writeStringArray`"):]
              + delivery[delivery.index("impl<A: App>"):]).replace("pub(super) fn ", "fn ").replace("pub(in super::super) fn ", "pub(super) fn ")
    types = (part(source, "const REGISTER:", "use crate::core::constants::android::intent::ACTION_BATTERY_CHANGED as BATTERY_CHANGED;")
             + part(source, "struct Filter {", "/// `Parcel.writeStringArray`"))
    methods = (part(source, "    /// `IApplicationThread.scheduleReceiver", "    fn send_broadcast(")
               + part(source, "    /// `finishReceiver`", "    /// Who gets the Intent"))
    pilot(base() + "mod broadcasts{use super::*;\n" + types + BROADCASTS + methods
          + "\n}\n" + case + "\n}\nfn main(){broadcasts::run()}\n")


BROADCASTS = r"""
const ACTIVITY_MANAGER:&str="android.app.IActivityManager";
const PROCESS_STATE_TOP:i32=2;
mod bind{pub const DESCRIPTOR:&str="android.app.IApplicationThread";}
struct Compat;
impl Compat{fn write(&self,w:&mut Writer){w.i32(29);}}
struct Bind{process_name:String,package_name:String,compat:Compat}
struct Start{bind:Bind,pid:u32}
struct Companions;
impl Companions{
    fn name(&self,_:u32)->Option<&str>{None}
    fn of_thread(&self,_:u32)->Option<&str>{None}
}
#[derive(Default)]
struct Services{releases:Vec<u32>}
impl Services{fn release(&mut self,_:&(),id:u32){self.releases.push(id)}}
struct Owner {
    start:Start,thread:Option<u32>,broadcasts:Broadcasts,companions:Companions,
    app:&'static (),services:Services,sent:Vec<(u32,Parcel)>
}
fn target(receiver:u32)->Target{Target::Registered{receiver,pid:1}}
fn owner()->Owner{
    let mut broadcasts=Broadcasts::default();
    for receiver in [11,12]{
        broadcasts.filters.push(Filter{receiver,pid:1,priority:0,actions:vec![],categories:vec![],
             data:false,schemes:vec![],permission:None});
    }
    Owner{start:Start{pid:1,bind:Bind{package_name:"demo".into(),process_name:"main".into(),compat:Compat}},
          thread:Some(3),broadcasts,companions:Companions,app:&(),services:Services::default(),
          sent:Vec::with_capacity(4)}
}
fn message()->Confirmed{
    Confirmed{intent:Intent{action:Some("test".into()),categories:vec!["category".into()],..Intent::default()},
              ordered:true,results:Results{code:4,data:Some("value".into()),extras:None},
              result_to:None,targets:vec![],waiting:Vec::with_capacity(2)}
}
fn ack(a:&mut Owner,thread:u32,result:i32,abort:bool)->Result<(),Refusal>{
    let mut w=Writer::default();let mut offsets=vec![];
    w.interface(ACTIVITY_MANAGER);
    w.handle(&mut offsets,thread);
    w.i32(result).i32(-1).i32(0).i32(abort.into()).i32(0);
    a.receiver_finished(&Call{node:0,code:FINISH,parcel:&w.bytes,objects:&offsets})
}
impl Owner{
    fn session_notification(&self,_:&Call<'_>)->bool{true}
    fn send_in(&mut self,p:&str,c:u32,parcel:Parcel)->Result<(),Refusal>{
        assert_eq!(p,"main");self.sent.push((c,parcel));Ok(())
    }
"""
