"""AET-249. Real service state machine with a single-threaded synthetic app."""
import unittest

from .account_choice import part
from .binder_export import local_binder
from .selecao import ROOT, function
from .constant_modules import pilot
from .wire_text import HARNESS


def exercise(main):
    android = ROOT / "src/subsystems/android"
    binder = android / "binder"
    folder = android / "activity/authority/services"
    def leaf(name):
        return (folder / (name + ".rs")).read_text().removeprefix("use super::*;\n\n").replace(
            "pub(in super::super) fn ", "pub(super) fn ")
    front = leaf("mod")
    registry, start, binding = leaf("registry"), leaf("start"), leaf("binding")
    source = (front[:front.index("mod binding;")] + front[front.index("/// The tokens"):]
              + registry.rstrip()[:-1] + part(start, "    /// `startServiceLocked`", "    pub(super) fn stop_token")
              + part(binding, "    pub(super) fn request_binding", "    /// A binder a process gave")
              + start[start.index("    pub(super) fn stop_token"):start.index("    /// `killServicesLocked`")]
              + leaf("foreground").split("\n", 1)[1] + binding[binding.index("    /// A binder a process gave"):].rstrip()[:-1]
              + start[start.index("    /// `killServicesLocked`"):])
    host = (binder / "host_service/contract.rs").read_text()
    limit = next(l for l in (binder / "parcel/mod.rs").read_text().splitlines() if "const MAX_PARCEL:" in l)
    pilot(HARNESS.split("const VALUES:")[0] + "use crate::core::constants::units::KIB;\n" + limit + '\n'
          + f'#[path="{binder}/wire.rs"] pub mod wire;\n'
          + f'#[path="{binder}/kept.rs"] mod kept;\n'
          + '#[allow(unfulfilled_lint_expectations)]\n'
          + f'#[path="{binder}/bundle/mod.rs"] pub mod bundle;\n'
          + f'#[path="{android}/intent/mod.rs"] mod intent;\n'
          + "pub mod android { pub mod binder {pub use crate::{wire,bundle};\n"
          + f'#[path="{binder}/refusal.rs"] pub mod refusal;}}\n'
          + "pub mod activity { pub mod transaction {pub(crate) use crate::ActivityResult;} } }\n"
          + "mod subsystems {pub use crate::android;}\n"
          + "struct ActivityResult {who:Option<String>,request:i32,code:i32,data:Option<Box<intent::Intent>>}\n"
          + "mod services {use super::*;\n"
          + function(host, "push_binder") + "\n" + function(host, "push_stable_binder") + "\n"
          + local_binder(host)
          + part(host, "pub(crate) enum Stability", "/// What a service does")
          + part(source, "use std::{", "impl<A: App> ActivityAuthority") + FIXTURE
          + part(source, "    /// `ActiveServices.retrieveServiceLocked`", "    /// `setServiceForegroundInnerLocked`")
          + source[source.index("    /// A binder a process gave"):]
          + main + "\n}\nfn main(){services::run()}\n")


FIXTURE = r"""
use std::{io,cell::{Cell,RefCell}};
use intent::Intent;
const TYPE_BINDER:u32=0x7362_2a85;
const EX_SECURITY:i32=-1;
const EX_ILLEGAL_STATE:i32=-5;
const PROCESS_STATE_TOP:i32=2;
mod bind {pub const DESCRIPTOR:&str="android.app.IApplicationThread";}
#[derive(Debug)]
pub(super) enum Refusal {Exception(i32,String)}
fn unanswered(message:impl Into<String>)->Refusal {Refusal::Exception(-99,message.into())}
pub(super) struct Parcel(Vec<u8>,Vec<u64>);
impl Parcel {
    fn new(data:Vec<u8>,offsets:Vec<u64>)->Self {
        assert!(!data.is_empty());
        assert!(offsets.iter().all(|&at| (at as usize)<data.len()));
        Self(data,offsets)
    }
}
pub(super) trait App {
    fn watch(&self,handle:u32)->io::Result<()>;
    fn forget(&self,handle:u32,dead:bool)->io::Result<()>;
    fn send(&self,handle:u32,code:u32,p:Parcel)->io::Result<()>;
}
#[derive(Default)]
struct Client {
    reject:Cell<Option<u32>>, watches:RefCell<Vec<u32>>,
    forgotten:RefCell<Vec<(u32,bool)>>, messages:RefCell<Vec<(u32,u32)>>,
    news:RefCell<Vec<(u64,Option<u32>)>>,
}
impl App for Client {
    fn watch(&self,h:u32)->io::Result<()> {
        self.watches.borrow_mut().push(h);
        if self.reject.get()==Some(h){return Err(PermissionDenied.into())}
        Ok(())
    }
    fn forget(&self,h:u32,d:bool)->io::Result<()> {self.forgotten.borrow_mut().push((h,d));Ok(())}
    fn send(&self,h:u32,c:u32,_:Parcel)->io::Result<()> {self.messages.borrow_mut().push((h,c));Ok(())}
}
impl Client {
    fn tell(&self,id:u64,b:Option<u32>){self.news.borrow_mut().push((id,b));}
}
struct ServiceInfo {component:Component}
impl ServiceInfo {fn write_to(&self,w:&mut Writer){w.i32(7);}}
struct Component {process_name:Option<String>}
struct Hooks;
impl Hooks {
    fn write(&self,w:&mut Writer){w.i32(8);}
    fn issued(&self,_:u64)->bool{false}
    fn died(&mut self,_:u32){}
}
struct Start {bind:Bind}
struct Bind {process_name:String,package_name:String,compat:Hooks}
struct ActivityAuthority<'a,A:App> {
    app:&'a A,start:Start,services:Services,accounts:&'a Client,jobs:&'a Client,
    senders:Hooks,broadcasts:Hooks,codes:Vec<u32>,ensured:usize,last:Option<Parcel>,
}
fn owner(c:&Client)->ActivityAuthority<'_,Client>{
    ActivityAuthority {app:c,services:Services::default(),accounts:c,jobs:c,senders:Hooks,
        broadcasts:Hooks,codes:vec![],ensured:0,last:None,
        start:Start{bind:Bind{process_name:"main".into(),package_name:"demo".into(),compat:Hooks}}}
}
fn intent(class:&str)->Intent {
    Intent{component:Some(("demo".into(),class.into())),..Intent::default()}
}
impl<A:App> ActivityAuthority<'_,A>{
    fn service_info(&self,i:&Intent)->Result<Option<(String,ServiceInfo)>,Refusal>{
        Ok(i.component.as_ref().map(|(_,class)|(class.clone(),ServiceInfo{
            component:Component{process_name:(class=="Remote").then(|| "remote".into())}})))
    }
    fn ensure_process(&mut self,_:&str)->Result<(),Refusal>{self.ensured+=1;Ok(())}
    fn send_in(&mut self,p:&str,code:u32,parcel:Parcel)->Result<(),Refusal>{
        self.last=Some(parcel);
        assert!(matches!(p,"main"|"remote"));self.codes.push(code);Ok(())
    }
    fn end_service(&mut self,at:usize,_:bool){assert_eq!(self.services.live[at].notice,0);}
    fn receivers_ended(&mut self,_:&str){}
"""


class AuthorityServices(unittest.TestCase):
    def test_arguments(self):
        exercise(r"""
pub fn run(){
    let batch=|preallocate:bool|{
        let c=Client::default();
        let mut a=owner(&c);
        a.bind_own(intent("Remote"),Holder::App(1),1).unwrap();
        let record=&mut a.services.live[0];
        if preallocate {record.delivered.reserve(64);}
        for id in 0..64 {
            record.pending.push_back(StartItem{id,intent:None,deliveries:(id%2) as u8});
        }
        let (_,cost)=measured(||a.send_arguments(0).unwrap());
        let record=&a.services.live[0];
        assert!(record.pending.is_empty());
        assert_eq!(record.delivered.len(),64);
        let Parcel(bytes,objects)=a.last.unwrap();
        let mut expected=Writer::default();
        let mut offsets=Vec::new();
        expected.interface(bind::DESCRIPTOR);
        push_binder(&mut expected,&mut offsets,record.token);
        expected.i32(1).i32(64).string(START_ARGS);
        for id in 0..64 {
            let item=&record.delivered[id as usize];
            assert_eq!((item.id,item.deliveries),(id,(id%2+1) as u8));
            expected.i32(1).i32(0).i32(id).i32(id%2).i32(0);
        }
        assert_eq!((bytes,objects),(expected.bytes,offsets));
        cost
    };
    let normal=batch(false);
    let reserved=batch(true);
    println!("arguments {normal:?} reserved {reserved:?}");
    assert_eq!(normal.1,reserved.1);
}
""")

    def test_schedule(self):
        exercise(r"""
pub fn run(){
    let c=Client::default();
    let mut a=owner(&c);
    assert!(a.bind_own(intent("Remote"),Holder::App(1),1).unwrap());
    assert_eq!(a.codes,[3,11]);
    let (_,cost)=measured(||{
        a.bring_up(0).unwrap();
        a.send_arguments(0).unwrap();
        a.request_binding(0,0,false).unwrap();
        a.services.live[0].restart=Some(Instant::now()+RESTART_DELAY);
        a.bring_up(0).unwrap();
        a.services.live[0].restart=None;
    });
    let mut same=intent("Remote");same.flags=32;
    assert!(a.bind_own(same,Holder::App(1),1).unwrap());
    assert_eq!(a.codes,[3,11]);assert_eq!(*c.watches.borrow(),[1]);
    assert_eq!(a.services.held,[(1,2)]);
    let mut other=intent("Remote");other.action=Some("distinct".into());
    assert!(a.bind_own(other,Holder::Job(3),1).unwrap());
    assert_eq!(a.codes,[3,11,11]);
    a.unbind_service(Holder::App(1)).unwrap();
    a.unbind_service(Holder::Job(3)).unwrap();
    assert_eq!(a.codes,[3,11,11,12,12,4]);
    assert_eq!(*c.forgotten.borrow(),[(1,false)]);
    assert_eq!(cost,(0,0),"allocations on scheduling guards");
}
""")

    def test_publish(self):
        exercise(r"""
pub fn run(){
    let c=Client::default();
    let mut a=owner(&c);
    let i=intent("Local");
    for h in [Holder::Account(11),Holder::Job(12),Holder::Account(13)] {
        a.bind_own(i.clone(),h,1).unwrap();
    }
    let token=a.services.live[0].token;
    c.reject.set(Some(9));
    assert!(a.publish_service(token,&i,Some(9)).is_err());
    assert!(c.news.borrow().is_empty() && a.services.held.is_empty());
    assert_eq!(a.services.live[0].bindings[0].published,None);
    c.reject.set(None);
    c.news.borrow_mut().reserve(3);
    a.services.held.reserve(1);
    let (_,cost)=measured(||a.publish_service(token,&i,Some(9)).unwrap());
    a.publish_service(token,&i,Some(10)).unwrap();
    assert_eq!(*c.news.borrow(),[(11,Some(9)),(12,Some(9)),(13,Some(9))]);
    assert_eq!(*c.watches.borrow(),[9,9]);
    a.bind_own(i.clone(),Holder::App(1),1).unwrap();
    assert_eq!(*c.messages.borrow(),[(1,1)]);
    let mut j=i.clone();j.action=Some("null".into());
    a.bind_own(j.clone(),Holder::Job(14),1).unwrap();
    a.publish_service(token,&j,None).unwrap();
    a.publish_service(token,&j,Some(10)).unwrap();
    assert_eq!(a.services.live[0].bindings[1].published,Some(None));
    assert_eq!(c.news.borrow().last(),Some(&(14,None)));
    a.services.close(&c);
    assert_eq!(*c.forgotten.borrow(),[(9,false),(1,false)]);
    assert_eq!(cost,(0,0),"owned class or waiting list");
}
""")

    def test_refusal(self):
        exercise(r"""
pub fn run(){
    let c=Client::default();
    let mut a=owner(&c);
    c.reject.set(Some(1));
    assert!(matches!(a.bind_own(intent("Rejected"),Holder::App(1),1),
                     Err(Refusal::Exception(EX_ILLEGAL_STATE,_))));
    let orphan=a.services.in_use();
    let next=FIRST_SERVICE_NODE+a.services.issued;
    assert!(a.services.held.is_empty() && a.codes.is_empty());
    a.start_own_service(intent("Local")).unwrap().unwrap().unwrap();
    let live=a.services.live.last().unwrap();
    assert_eq!(live.token,next);
    assert!(a.bind_own(intent("Local"),Holder::App(1),0).is_err());
    assert!(a.services.live.last().unwrap().started);
    for _ in 0..512 {
        assert!(a.bind_own(intent("Local"),Holder::App(2),0).unwrap());
    }
    assert!(matches!(a.bind_own(intent("Overflow"),Holder::App(3),0),
                     Err(Refusal::Exception(_,s)) if s=="too many service connections"));
    assert_eq!(*c.watches.borrow(),[1,1,2]);
    assert_eq!(a.services.held,[(2,512)]);
    let count=a.services.live.len();
    a.unbind_service(Holder::App(2)).unwrap();
    assert_eq!(*c.forgotten.borrow(),[(2,false)]);
    assert!(a.stop_token("Local",next,-1).unwrap());
    assert_eq!(a.codes,[3,8,11,12,4]);
    assert_eq!((orphan,count,a.services.in_use()),(false,1,false));
}
""")

    def test_passive(self):
        exercise(r"""
pub fn run(){
    for died in [false,true] {
        let c=Client::default();
        let mut a=owner(&c);
        for id in [1,2] {a.bind_own(intent("Local"),Holder::App(id),0).unwrap();}
        let token=a.services.live[0].token;
        a.unbind_service(Holder::App(1)).unwrap();
        assert!(a.services.in_use());assert_eq!(a.services.held,[(2,1)]);
        if died {a.service_binder_died(2);} else {a.unbind_service(Holder::App(2)).unwrap();}
        assert!(a.codes.is_empty() && a.services.held.is_empty());
        assert_eq!(a.ensured,0);
        assert_eq!(*c.forgotten.borrow(),[(1,false),(2,died)]);
        assert!(!a.services.in_use(),"passive record after release, died={died}");
        a.bind_own(intent("Local"),Holder::App(3),0).unwrap();
        assert_eq!(a.services.live[0].token,token+1);
        a.start_own_service(intent("Local")).unwrap().unwrap().unwrap();
        a.unbind_service(Holder::App(3)).unwrap();
        assert!(a.services.in_use());
        assert_eq!(a.codes,[3,11,8,12]);
        a.stop_token("Local",token+1,-1).unwrap();
        assert_eq!(a.codes,[3,11,8,12,4]);
        assert!(!a.services.in_use());
    }
}
""")

    def test_restart(self):
        exercise(r"""
pub fn run(){
    let c=Client::default();
    let mut a=owner(&c);
    a.bind_own(intent("Local"),Holder::App(1),0).unwrap();
    a.start_own_service(intent("Remote")).unwrap().unwrap().unwrap();
    a.bind_own(intent("Remote"),Holder::App(2),1).unwrap();
    let token=a.services.live[1].token;
    a.publish_service(token,&intent("Remote"),Some(8)).unwrap();
    let (_,cost)=measured(||a.process_ended("unrelated"));
    assert_eq!(a.codes,[3,8,11]);assert!(c.forgotten.borrow().is_empty());
    a.process_ended("remote");
    let r=&a.services.live[1];
    assert!(!r.running && r.started && r.restart.is_some());
    assert_eq!(r.pending[0].deliveries,1);
    assert_eq!(r.bindings[0].published,None);
    assert_eq!(*c.forgotten.borrow(),[(8,false)]);
    a.bind_own(intent("Remote"),Holder::App(3),0).unwrap();
    a.unbind_service(Holder::App(3)).unwrap();
    assert_eq!(a.codes,[3,8,11]);
    a.services.live[1].restart=Some(Instant::now());
    assert!(a.restart_services().is_none());
    assert!(a.restart_services().is_none());
    assert_eq!(a.codes,[3,8,11,3,11,8]);
    assert_eq!(a.services.live[1].delivered[0].deliveries,2);
    assert_eq!(a.services.live[1].token,token);
    a.services.close(&c);
    assert!(a.services.held.is_empty());
    assert_eq!(cost,(0,0),"process name clones on unrelated exit");
}
""")
