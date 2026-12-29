"""Isolated permission refreshes and session ownership on synthetic records."""
import unittest

from .activity_owners import ACT, leaf, method
from .document_grants import REFRESH, pilot
from .account_choice import part


class OwnerAccess(unittest.TestCase):
    def test_refresh(self):
        choices = leaf("grants", "choices")
        methods = part(choices, "    pub(super) fn exact_alarms_allowed(", "\n}")
        pilot(REFRESH + methods + r"""
}
fn main(){
    let mut reads=0;
    for (i,query) in [Owner::install_packages_allowed,Owner::installs_offered,
                      Owner::battery_optimization_allowed].into_iter().enumerate(){
        for old in [None,Some(true),Some(false)]{
            for next in [None,Some(true),Some(false)]{
                for available in [false,true]{
                    let mut a=Owner::new(old,next,i+1);
                    a.start.user_choices.store=available.then_some(());
                    let update=available && old.is_some();
                    assert_eq!(query(&mut a),if update{next==Some(true)}else{old==Some(true)});
                    assert_eq!(a.refreshes,usize::from(update));
                    reads+=a.start.permissions.reads.get();
                }
            }
        }
    }
    assert_eq!(reads,54+18,"one read unless refreshing an applicable permission");
}
""")

    def test_session(self):
        front = (ACT / "authority/package_installer.rs").read_text()
        if "mod session;" in front:
            source = leaf("package_installer", "session").replace(
                "impl<A: App> ActivityAuthority<'_, A>", "impl Owner")
        else:
            source = "impl Owner{\n" + "\n".join(method(front, name) for name in
                ("own_session", "own_session_mut", "abandon_session")) + "\n}"
        pilot(SESSION + source + r"""
fn check<T>(result:Result<T,Refusal>,id:i32){
    assert!(matches!(result,Err(Refusal::Exception(-1,s)) if s==format!("Unknown session {id}")));
}
fn main(){
    let mut o=Owner{start:Start{bind:Bind{package_name:"me".into()}},app:(),installer:Installer{
        sessions:Sessions([(7,Session{installer_package:"other".into(),value:0}),
                           (8,Session{installer_package:"me".into(),value:0})].into())}};
    for id in [6,7]{
        check(o.own_session(id),id);
        check(o.own_session_mut(id),id);
        check(o.abandon_session(id),id);
        assert_eq!(o.installer.sessions.0.len(),2);
        EVENTS.with_borrow(|v|assert!(v.is_empty()));
    }
    o.own_session_mut(8).unwrap().value=31;
    assert_eq!(o.own_session(8).unwrap().value,31);
    o.abandon_session(8).unwrap();
    EVENTS.with_borrow(|v|assert_eq!(v,&[0,1,2]));
    assert_eq!(o.installer.sessions.0.keys().copied().collect::<Vec<_>>(),[7]);
    assert_eq!(VISITS.get(),9,"one tree search per operation");
}
""")


SESSION = r"""
use std::{cell::{Cell,RefCell},collections::{BTreeMap,btree_map::Entry}};
thread_local!{
 static VISITS:Cell<usize>=Cell::new(0);
 static EVENTS:RefCell<Vec<u32>>=RefCell::new(Vec::new());
}
const EX_SECURITY:i32=-1;
const ON_SESSION_ACTIVE_CHANGED:u32=1;
const ON_SESSION_FINISHED:u32=2;
#[derive(Debug)]enum Refusal{Exception(i32,String)}
struct Session{installer_package:String,value:i32}
impl Drop for Session{fn drop(&mut self){EVENTS.with_borrow_mut(|v|v.push(0));}}
struct Sessions(BTreeMap<i32,Session>);
fn visit(){VISITS.set(VISITS.get()+1);}
impl Sessions{
 fn get(&self,id:&i32)->Option<&Session>{visit();self.0.get(id)}
 fn get_mut(&mut self,id:&i32)->Option<&mut Session>{visit();self.0.get_mut(id)}
 fn remove(&mut self,id:&i32)->Option<Session>{visit();self.0.remove(id)}
 fn entry(&mut self,id:i32)->Entry<'_,i32,Session>{visit();self.0.entry(id)}
}
struct Owner{start:Start,installer:Installer,app:()}
struct Start{bind:Bind}
struct Bind{package_name:String}
struct Installer{sessions:Sessions}
struct Writer(Vec<i32>);
impl Writer{fn i32(&mut self,n:i32)->&mut Self{self.0.push(n);self}}
impl Installer{
 fn notify(&self,_:(),op:u32,write:impl Fn(&mut Writer)){
   let mut w=Writer(vec![]);write(&mut w);assert_eq!(w.0,[8,0]);
   assert!(!self.sessions.0.contains_key(&8));EVENTS.with_borrow_mut(|v|v.push(op));
 }
}
"""
class CallerPackage(unittest.TestCase):
    def test_borrow(self):
        from .allocations import FRESH_COUNTER
        code = leaf("package_installer", "installer")
        setup = part(code, "        let caller_pkg =", "        match call.code")
        branch = part(code, "            GET_ALL_SESSIONS =>", "            GET_MY_SESSIONS =>")
        pilot(FRESH_COUNTER + r"""
struct Bind{package_name:String}
struct Start{bind:Bind,uid:u32}
struct Owner{start:Start,installer:Installer}
struct Installer;
impl Installer{
 fn write_session_slice(&self,w:&mut Writer,pkg:&str){
    assert_eq!(pkg,"org.example");w.i32(1);
 }
}
struct Writer(i32);
impl Writer{fn i32(&mut self,v:i32){self.0+=v;}}
const GET_ALL_SESSIONS:u32=7;
const EX_SECURITY:i32=-1;
#[derive(Debug)]enum Refusal{Exception(i32,String)}
struct Reader(i32);
impl Reader{fn i32(&self)->Result<i32,()>{Ok(self.0)}}
fn malformed(_:())->Refusal{unreachable!()}
fn finish(_:&Reader)->Result<(),Refusal>{Ok(())}
impl Owner{
 fn list(&self,request:Reader,reply:&mut Writer)->Result<(),Refusal>{
""" + setup + "match 7{\n" + branch + r"""
 _=>unreachable!()
 }
 Ok(())
 }
}
fn main(){
 let a=Owner{start:Start{bind:Bind{package_name:"org.example".into()},uid:1},installer:Installer};
 let mut w=Writer(0);
 FRESH.store(0,Relaxed);
 a.list(Reader(0),&mut w).unwrap();
 let count=FRESH.load(Relaxed);
 assert!(matches!(a.list(Reader(1),&mut w),Err(Refusal::Exception(-1,_))));
 assert_eq!(w.0,1);
 assert_eq!(count,0);
}
""")
