"""AET-249. Private task transitions, using only synthetic activities and handles."""
import unittest

from .activity_owners import leaf, unit
from .account_choice import counter, part
from .selecao import ROOT, function, pilot
from .wire_objects import FIXTURE as OBJECTS
from .wire_text import HARNESS


def exercise(main):
    android = ROOT / "src/subsystems/android"
    binder = android / "binder"
    activity = android / "activity"
    authority = (activity / "authority/attach.rs").read_text().replace("pub(super) fn ", "fn ")
    transaction = (activity / "transaction/mod.rs").read_text() + (activity / "transaction/delivery.rs").read_text()
    front = unit("authority/handoff")
    request, task, finish = (leaf("handoff", name) for name in ("request", "task", "finish"))
    source = (front[:front.index("    #[cfg(test)]")] + task + request + finish)
    limit = next(l for l in (binder / "parcel/mod.rs").read_text().splitlines() if "const MAX_PARCEL:" in l)
    methods = part(source, "    /// Place an admitted launch", "    fn deliver_to_top(")
    methods = counter(methods, "fn reuse(&self, launch: &LaunchActivity) -> Result<Reuse, Refusal> {", "handoff::REUSE")
    methods += part(source, "    /// The top Activity is on screen", "    pub(super) fn takes_another")
    methods += part(source, "    /// Pause the top Activity", "    /// Apply what waited")
    methods += part(source, "    fn leaves_no_history(", "    /// A live Activity of this task")
    methods += part(source, "    /// An Activity of this app that", "\n}")
    methods += part(source, "    fn deliver_queued" if "fn deliver_queued" in source else "    fn pop_activity(", "    pub(super) fn paused(")
    methods += part(source, "    fn restore_caller(", "\n}")
    methods += part(authority, "    fn launch_items(", "    /// `ActivityTaskSupervisor.realStart")
    pilot(HARNESS.split("const VALUES:")[0] + limit + "\n"
          + f'#[path="{binder}/wire.rs"] pub mod wire;\n'
          + f'#[path="{binder}/kept.rs"] mod kept;\n'
          + f'#[allow(unfulfilled_lint_expectations)] #[path="{binder}/bundle/mod.rs"] pub mod bundle;\n'
          + f'#[path="{android}/intent/mod.rs"] mod intent;\n'
          + "pub mod android { pub mod binder {pub use crate::{wire,bundle};pub(crate) use crate::MAX_PARCEL;\n"
          + f'#[path="{binder}/refusal.rs"] pub mod refusal;}}\n'
          + "pub mod display {pub const MAX_WINDOWS:usize=8;} }\n"
          + "mod subsystems {pub use crate::android;} use intent::Intent;\n"
          + OBJECTS + "\n"
          + part(transaction, "#[derive(Clone, Debug, PartialEq)]\npub(crate) struct ActivityResult",
                 "#[derive(Clone, Debug, PartialEq)]\npub(crate) enum Item")
          + "mod bind{pub const DESCRIPTOR:&str=\"app\";}mod transaction {use super::*;use crate::handoff::Item;\n"
          + function(transaction, "schedule") + "\n}\n"
          + "mod handoff {use super::*;\n"
          + part(front, "pub(super) const NEXT:", "#[track_caller]")
          + part(source, "pub(super) const START_INTENT_NOT_RESOLVED:", "impl<A: App>")
          + FIXTURE + methods + "\n}\n" + main + "\n}\nfn main(){handoff::run()}\n")


FIXTURE = r"""
use intent::Intent;

mod cursor {pub const FIRST_OPEN_NODE:u64=1000;}
const STORAGE_STATS_NODE:u64=19;
const ACTIVITY_TOKEN:u64=16;
const FLAG_NO_HISTORY:i32=128;
const PROCESS_STATE_TOP:i32=2;
static REUSE:AtomicUsize=AtomicUsize::new(0);
static COPIES:AtomicUsize=AtomicUsize::new(0);
static SCHEDULES:AtomicUsize=AtomicUsize::new(0);
static SIZE:AtomicUsize=AtomicUsize::new(0);
#[derive(Default,Debug)]
struct CopyMeter;
impl Clone for CopyMeter {
    fn clone(&self)->Self {COPIES.fetch_add(1,Relaxed);Self}
}
#[derive(Default,Clone,Debug)]
struct Component {item:Name}
#[derive(Default,Clone,Debug)]
struct Name {name:Option<String>}
#[derive(Default,Clone,Debug)]
struct Info {
    component:Component,target_activity:Option<String>,launch_mode:i32,
    document_launch_mode:i32,flags:i32,uid:i32,
}
#[derive(Default,Clone,Debug)]
struct Config {seq:i32,meter:CopyMeter}
#[derive(Default,Clone,Debug)]
pub(super) struct LaunchActivity {
    intent:Intent,info:Info,referrer:Option<String>,ident:i32,proc_state:i32,
    config:Config,override_config:Config,device_id:i32,forward:bool,launched_from_bubble:bool,
    token:Token,assist_token:Token,activity_client_controller:Token,shareable_activity_token:Token,
    task_fragment_token:Token,initial_caller_info_access_token:Token,window:(),
}
fn launch(class:&str)->LaunchActivity {
    let mut a=LaunchActivity::default();
    a.info.component.item.name=Some(class.into());
    a.intent.component=Some(("demo".into(),class.into()));
    a.intent.content_user_hint=-2;
    a
}
#[derive(Clone,Copy,PartialEq,Debug)]
pub(super) enum Token {Node(u64)}
impl Default for Token {fn default()->Self {Self::Node(0)}}
#[derive(Debug)]
enum Refusal {Exception(i32,String)}
fn denied()->Refusal{Refusal::Exception(1,"denied".into())}
fn unanswered(text:impl Into<String>)->Refusal{Refusal::Exception(2,text.into())}
enum Destination {
    Private(Box<LaunchActivity>,Option<i32>),Unresolved(i32),Neighbor(Box<Intent>,Option<i32>)
}
struct Packages;
impl Packages {
    fn own_activity(&self,_:&Info,_:&str,class:&str)->Result<Info,String>{Ok(launch(class).info)}
}
struct Bind {package_name:String,process_name:String,info:Info}
struct Start {launch:LaunchActivity,bind:Bind,packages:Option<Packages>}
fn scope_affinity(_:&mut Info,_:i32){}
fn valid_application(uid:u32,_:&Bind,a:&LaunchActivity)->bool {
    assert!(a.intent.extras.is_none()); uid==7
}
pub(super) enum Item {
    Destroy{token:Token,finished:bool},
    Launch(Box<LaunchActivity>),
    Resume{token:Token,proc_state:i32,update_proc_state:bool,forward:bool,send_compat_fake_focus:bool},
    Result{token:Token,result:ActivityResult},
    NewIntent{token:Token,intent:Box<Intent>,referrer:Option<String>},
    TopResumedChange{token:Token,on_top:bool},Config
}
impl Item {
    pub(super) fn write(&self,w:&mut Writer,offsets:&mut Vec<u64>) {
        match self {
            Self::Launch(a)=>{
                SCHEDULES.fetch_add(1,Relaxed);
                assert!(a.intent.extras.is_some());
                a.intent.write_with_objects(w,offsets,|_|false);
                assert_eq!(offsets.len(),1);
            },
            Self::Resume{forward:true,..}=>w.bytes.resize(SIZE.load(Relaxed),0),
            _=>panic!("unexpected launch item")
        }
    }
}
#[derive(PartialEq)]
enum State {Resumed,Pausing,Destroying,Destroyed,Attached}
use std::time::Instant;
struct Drain{deadline:Option<Instant>}
struct Call<'a>{objects:&'a[u64]}
const PROCESS_STATE_CACHED_EMPTY:i32=19;
#[derive(PartialEq)]
enum WindowChange {Pop,PopSeeThrough}
struct Owner {
    start:Start,task:Task,handoff:Handoff,state:State,ancestors:Vec<Ancestor>,
    window_presented:bool,windowless:bool,drain:Option<Drain>,
    window_drawn:bool,next_token:u64,log:Vec<i32>,busy:bool,
}
fn owner()->Owner {
    Owner{window_presented:true,windowless:false,drain:None,start:Start{launch:launch("First"),bind:Bind{
        package_name:"demo".into(),process_name:"main".into(),info:Info::default()
    },packages:Some(Packages)},task:Task::default(),handoff:Handoff::Initial,
    state:State::Resumed,ancestors:vec![],window_drawn:true,next_token:NEXT+4,
    log:Vec::with_capacity(24),busy:false}
}
fn payload(id:u32,released:&Released)->PrivateExtras {
    let mut extras=read(&frame(&[(HANDLE,id.into(),0)]),&[16]).0;
    extras.keep(Kept::new(extras.handles(),released),|_|false);
    extras
}
impl Owner {
    fn settle(&mut self){}
    fn show_screens(&mut self){unreachable!()}
    fn close_late_window(&mut self)->bool{unreachable!()}
    fn closing(&self)->bool{false}
    fn set_process_state(&mut self,_:i32)->Result<(),Refusal>{unreachable!()}
    fn token(&self)->Token{Token::Node(self.handoff.node())}
    fn pause_for(&mut self,_:bool,_:bool)->Result<(),Refusal>{self.state=State::Pausing;Ok(())}
    fn deliver_to_top(&mut self,_:Box<LaunchActivity>,_:Option<i32>)->Result<i32,Refusal>{Ok(3)}
    fn deliver_below(&mut self,_:u64,_:Intent)->Result<i32,Refusal>{Ok(3)}
    fn finish_covered(&mut self,id:u64,_:i32,_:Option<Box<Intent>>){self.task.finishing.push(id)}
    fn transfer(&mut self,_:WindowChange,_:u64,_:u64)->Result<bool,Refusal>{Ok(!self.busy)}
    fn reconfigure(&mut self,_:i32)->Option<Item>{Some(Item::Config)}
    fn schedule(&mut self,items:impl IntoIterator<Item=Item>)->Result<(),Refusal>{
        for i in items {
            let code=match i {
                Item::Config=>1,
                Item::Result{token:Token::Node(16),result}=>result.code,
                Item::NewIntent{token:Token::Node(16),intent,referrer}=>{
                    assert_eq!(referrer.as_deref(),Some("demo"));intent.flags
                },
                Item::Resume{token:Token::Node(16),forward:false,..}=>2,
                Item::TopResumedChange{token:Token::Node(16),on_top:true}=>3,
                _=>panic!("unexpected resume item")
            };
            self.log.push(code);
        }
        Ok(())
    }
"""


class HandoffCosts(unittest.TestCase):
    def test_root(self):
        exercise(r"""
pub fn run(){
    let released=Released::default();
    let mut a=owner();
    a.start.launch.info.target_activity=Some("Actual".into());
    a.start.launch.intent.action=Some("first".into());
    a.start.launch.intent.uri=Some((1,"demo:root".into()));
    a.start.launch.intent.categories=vec!["B".into(),"A".into()];
    let (_,base)=measured(||a.opened());
    a.task.root=None;
    a.start.launch.intent.extras=Some(payload(44,&released));
    let (_,with)=measured(||a.opened());
    let (name,filter)=a.task.root.as_ref().unwrap();
    assert_eq!(name,"Actual");assert!(filter.extras.is_none());
    assert_eq!(filter.uri,a.start.launch.intent.uri);
    let mut same=launch("Actual");
    same.intent.flags=NEW_TASK;
    same.intent.action=Some("first".into());
    same.intent.categories=vec!["A".into(),"B".into()];
    same.intent.uri=filter.uri.clone();
    assert_eq!(a.reuse(&same).unwrap(),Reuse::Front);
    same.intent.identifier=Some("other".into());
    assert_eq!(a.reuse(&same).unwrap(),Reuse::New);
    assert!(released.take().is_empty());
    a.start.launch=same;
    assert_eq!(released.take(),[44]);
    a.opened();assert_eq!(a.task.root.as_ref().unwrap().1.identifier,None);
    a.start.launch.intent.flags|=CLEAR_TASK;
    a.opened();assert_eq!(a.task.root.as_ref().unwrap().1.identifier.as_deref(),Some("other"));
    assert_eq!(with,base,"root snapshot copied extras");
}
""")

    def test_preflight(self):
        exercise(r"""
pub fn run(){
    let released=Released::default();
    let a=owner();
    COPIES.store(0,Relaxed);
    let plain=a.own_destination(launch("Second").intent,Some(5),7).unwrap();
    assert!(matches!(plain,Destination::Private(_,Some(5))));
    let base=COPIES.load(Relaxed);
    assert_eq!(SCHEDULES.load(Relaxed),0);
    let make=||{
        let mut i=launch("Second").intent;
        i.extras=Some(payload(14,&released));i
    };
    assert!(matches!(a.own_destination(make(),None,8),Err(Refusal::Exception(1,_))));
    assert_eq!(released.take(),[14]);assert_eq!(SCHEDULES.load(Relaxed),0);
    SIZE.store(MAX_PARCEL+1,Relaxed);
    assert!(matches!(a.own_destination(make(),None,7),Err(Refusal::Exception(2,s)) if s.contains("Binder limit")));
    assert_eq!(released.take(),[14]);
    SIZE.store(MAX_PARCEL,Relaxed);
    COPIES.store(0,Relaxed);
    let Destination::Private(next,Some(5))=a.own_destination(make(),Some(5),7).unwrap() else{panic!()};
    assert_eq!(SCHEDULES.load(Relaxed),2);
    assert_eq!(next.intent.extras.as_ref().unwrap().handles(),[14]);
    assert!(released.take().is_empty());drop(next);assert_eq!(released.take(),[14]);
    assert_eq!(COPIES.load(Relaxed),base,"preflight copied the launch");
}
""")

    def test_reuse(self):
        exercise(r"""
pub fn run(){
    let mut a=owner();
    a.open(Box::new(launch("Second")),Some(8)).unwrap();
    let visits=REUSE.load(Relaxed);
    assert!(matches!(a.handoff,Handoff::Pushing{parent:16,child:24,request:Some(8),..}));
    assert_eq!(a.next_token,28);
    REUSE.store(0,Relaxed);
    a.open(Box::new(launch("First")),None).unwrap();
    assert_eq!(REUSE.load(Relaxed),0);
    assert_eq!(a.task.deferred.len(),1);
    a.handoff=Handoff::Visiting{parent:16,child:24,launch:Box::new(launch("First")),
        phase:Visit::Stopped,request:None};
    a.start.launch=launch("Second");a.state=State::Resumed;
    let mut target=launch("First");
    target.intent.flags=CLEAR_TOP;
    assert_eq!(a.reuse(&target).unwrap(),Reuse::Replace(16));
    target.intent.flags|=SINGLE_TOP;
    assert_eq!(a.reuse(&target).unwrap(),Reuse::Deliver(16));
    target.intent.flags=REORDER_TO_FRONT;
    assert!(a.reuse(&target).is_err());
    target.intent.flags=CLEAR_TASK|NEW_TASK;
    a.task.finishing.push(16);
    assert_eq!(a.reuse(&target).unwrap(),Reuse::Replace(24));
    a.task.finishing.clear();
    a.task.deferred.clear();
    a.visit(Box::new(target),None).unwrap();
    assert_eq!(a.task.finishing,[24,16]);
    assert_eq!(visits,1,"open and immediate visit resolved twice");
}
""")

    def test_return(self):
        exercise(r"""
fn result(n:i32)->ActivityResult{ActivityResult{who:None,request:n,code:n,data:None}}
fn restore(others:bool)->(usize,usize){
    let mut a=owner();
    let released=Released::default();
    a.handoff=Handoff::Visiting{parent:16,child:24,launch:Box::new(launch("Prior")),
        phase:Visit::Returning(Some(result(13))),request:Some(13)};
    for (t,n) in [(16,11),(8,21),(16,12),(4,22)] {
        if !others && t!=16 {continue}
        a.task.results.push((t,result(n)));
        let i=Intent{flags:n+20,extras:Some(payload(n as u32,&released)),..Intent::default()};
        a.task.intents.push((t,Box::new(i)));
    }
    a.busy=true;a.pop_activity().unwrap();
    assert!(released.take().is_empty() && a.log.is_empty());
    a.busy=false;
    let (_,cost)=measured(||a.pop_activity().unwrap());
    assert_eq!(a.log,[1,11,12,13,31,32,2,3]);
    assert_eq!(released.take(),[11,12]);
    if others{
        assert_eq!(a.task.results.iter().map(|(t,r)|(*t,r.code)).collect::<Vec<_>>(),[(8,21),(4,22)]);
        assert_eq!(a.task.intents.iter().map(|(t,i)|(*t,i.flags)).collect::<Vec<_>>(),[(8,41),(4,42)]);
        drop(a);assert_eq!(released.take(),[21,22]);
    }else{assert!(a.task.results.is_empty() && a.task.intents.is_empty())}
    cost
}
pub fn run(){
    let base=restore(false);
    assert_eq!(restore(true),base,"extra buffers for the untouched callers");
}
""")

    def test_retirement(self):
        exercise(r"""
pub fn run(){
    let released=Released::default();
    let mut a=owner();
    a.task.retired.push(24);
    for t in [24,16] {
        a.task.orientations.push((t,1));
        a.task.results.push((t,ActivityResult{who:None,request:1,code:2,data:None}));
        let i=Intent{extras:Some(payload(t as u32,&released)),..Intent::default()};
        a.task.intents.push((t,Box::new(i)));
    }
    let mut w=Writer::default();
    w.i32(LOCAL as i32).i32(0x1000).i64(24).i64(24).i32(0);
    let call=Call{objects:&[0]};
    assert!(!a.destroyed(&call,&mut Reader::new(&w.bytes)));
    assert_eq!(a.task.retired,[24]);assert!(released.take().is_empty());
    assert!(a.destroyed(&call,&mut Reader::with_objects(&w.bytes,&[0])));
    assert!(a.task.retired.is_empty());
    assert!(!a.destroyed(&call,&mut Reader::with_objects(&w.bytes,&[0])));
    let mut freed=released.take();
    assert!(!freed.contains(&16));
    println!("after ack: orientations={} results={} intents={} released={:?}",
        a.task.orientations.len(),a.task.results.len(),a.task.intents.len(),freed);
    drop(a);freed.extend(released.take());freed.sort();
    assert_eq!(freed,[16,24]);
}
""")
