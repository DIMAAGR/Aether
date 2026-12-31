"""Direct WindowManager controls. Real writer, synthetic host and session ledger."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function
from .constant_modules import pilot
from .binder_export import local_binder
from .switch_cost import method


ANDROID = ROOT / "src/subsystems/android"
MANAGER = "\n".join((ANDROID / "display/window_manager" / name).read_text().replace("super::super::", "super::")
                    for name in ("publication.rs", "dispatch.rs"))
IDS = (ANDROID / "display/window_manager/window_id.rs").read_text()
SERVICE = (ANDROID / "binder/host_service/contract.rs").read_text()


def exercise(case):
    wire = (ANDROID / "binder/wire.rs").read_text().split("#[cfg(test)]")[0]
    push = function(SERVICE, "push_binder") + function(SERVICE, "push_stable_binder")
    push += local_binder(SERVICE)
    push = push.replace("    offsets.push(", "    PUSHES.fetch_add(1,Relaxed);\n    offsets.push(")
    methods = [method(MANAGER, name) for name in ("died", "forget_last", "sized")]
    methods += [method(IDS, name) for name in ("sweep_window_ids", "release_window_id",
                                              "forget_observer", "report_focus")]
    controls = r'''
const TYPE_FD:u32=0;
const TYPE_BINDER:u32=0x73622a85;
enum Stability {System=12}
use wire::{Writer,Reader};
static PUSHES:AtomicUsize=AtomicUsize::new(0);
static CHECKS:AtomicUsize=AtomicUsize::new(0);
use std::cell::RefCell;
use std::io;
use std::rc::Rc;
type Events=Rc<RefCell<Vec<(u64,bool)>>>;
mod scene {pub type LayerId=u32;}
mod android {
    pub mod activity {pub mod authority {pub const WINDOW_SIZED:u32=88;}}
    pub mod binder {
        pub mod wire {pub(crate) use crate::wire::Writer;}
        #[path="REFUSAL_PATH"]pub mod refusal;
    }
}
struct Parcel {bytes:Vec<u8>,offsets:Vec<u64>}
impl Parcel {fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{Self{bytes,offsets}}}
struct WindowAuthority<'a>(&'a ());
struct Port {
    sent: RefCell<Vec<(u32,u32,Parcel)>>,
    events: Events,
}
impl Port {
    fn send(&self,to:u32,code:u32,p:Parcel)->io::Result<()>{
        self.sent.borrow_mut().push((to,code,p));
        if to==22 {Err(io::ErrorKind::BrokenPipe.into())} else {Ok(())}
    }
    fn forget(&self,token:u32,died:bool)->io::Result<()>{
        self.events.borrow_mut().push((token.into(),died));
        if token==22 {Err(io::ErrorKind::NotFound.into())} else {Ok(())}
    }
}
struct Windows {events:Events,focus:bool,revoked:Option<(u32,u32)>}
impl Windows {
    fn process(&self,uid:u32,pid:u32)->Option<()>{
        CHECKS.fetch_add(1,Relaxed);
        (pid!=9 && self.revoked!=Some((uid,pid))).then_some(())
    }
    fn focused(&self,node:u64,client:u32)->Option<bool>{(node!=0 && client!=0).then_some(self.focus)}
    fn died(&mut self,cookie:u64,_:&mut WindowAuthority<'_>){self.events.borrow_mut().push((1000+cookie,true))}
    fn revoke_process(&mut self,uid:u32,pid:u32,_:u64){self.revoked=Some((uid,pid))}
    fn released(&mut self,node:u64,_:&mut WindowAuthority<'_>){self.events.borrow_mut().push((100+node,false))}
    fn sized(&mut self,id:u32,_:[i32;2],_:bool)->Option<(u32,u32)>{(id==1).then_some((11,0x12345678))}
}
#[derive(Clone,Copy)]
struct Session {uid:u32,pid:u32,node:u64,callback:u32}
fn session(node:u64,pid:u32,callback:u32)->Session {Session{uid:20,node,pid,callback}}
struct WindowId {node:u64,session:Session,client:u32,focused:bool,observers:Vec<u32>}
fn identity(node:u64,pid:u32,observers:&[u32])->WindowId {
    WindowId {node,session:session(node+100,pid,1),client:77,focused:false,observers:observers.to_vec()}
}
struct Manager {windows:Windows,app:Port,ids:Vec<WindowId>,sessions:Vec<Session>}
mod manager {
use super::*;
'''
    consts = IDS[IDS.index("const OBSERVER:"):IDS.index("const MAX_OBSERVERS:")]
    init = r'''
}
}
fn manager()->Manager{
    let events=Events::default();
    Manager{windows:Windows{events:events.clone(),focus:true,revoked:None},
        app:Port{events,sent:RefCell::new(Vec::with_capacity(32))},ids:vec![],sessions:vec![]}
}
'''
    controls = controls.replace("REFUSAL_PATH", str(ANDROID / "binder/refusal.rs"))
    methods = ["pub(super) " + m for m in methods]
    pilot(FRESH_COUNTER + "mod wire {\n" + wire + "\n}\n" + controls + consts +
          push + "\nimpl Manager {\n" + "\n".join(methods) + init + case)


class DisplayAuthority(unittest.TestCase):
    def test_size(self):
        exercise(r'''
fn main(){
    let mut m=manager();
    m.sized(2,[640,480],true);
    assert!(m.app.sent.borrow().is_empty());
    let mut costs=vec![];
    for half in [false,true]{
        FRESH.store(0,Relaxed);
        m.sized(1,[640,480],half);
        costs.push(FRESH.load(Relaxed));
        let (to,code,parcel)=m.app.sent.borrow_mut().pop().unwrap();
        assert_eq!((to,code),(11,88));
        let mut expected=vec![0x78,0x56,0x34,0x12,128,2,0,0,224,1,0,0];
        if half { expected.extend([1,0,0,0]); }
        assert_eq!(parcel.bytes,expected);
        assert!(parcel.offsets.is_empty());
    }
    assert_eq!(costs,[1,1]);
}
''')

    def test_focus(self):
        exercise(r'''
fn main(){
    let mut m=manager();
    m.ids=vec![identity(1,2,&[]),identity(2,3,&[21,22,23]),identity(3,4,&[24])];
    m.report_focus();
    assert!(m.ids.iter().all(|id|id.focused));
    let first=PUSHES.load(Relaxed);
    m.ids[0].observers.push(20);
    m.report_focus();
    assert_eq!(m.app.sent.borrow().len(),4);
    assert_eq!(PUSHES.load(Relaxed),first);
    m.windows.focus=false;
    m.report_focus();
    let second=PUSHES.load(Relaxed)-first;
    let calls=m.app.sent.borrow();
    assert_eq!(calls.iter().map(|(to,_,_)|*to).collect::<Vec<_>>(),[21,22,23,24,20,21,22,23,24]);
    for (i,(_,code,p)) in calls.iter().enumerate(){
        assert_eq!(*code,if i<4{1}else{2});
        let mut r=Reader::with_objects(&p.bytes,&p.offsets);
        r.interface("android.view.IWindowFocusObserver").unwrap();
        assert_eq!(p.offsets,[r.position()]);
        let node=match i {3|8=>3,4=>1,_=>2};
        assert_eq!(r.nullable_local_binder().unwrap(),Some(node));
        assert!(r.is_empty());
        assert!(calls[..i].iter().all(|(_,_,q)|p.bytes.as_ptr()!=q.bytes.as_ptr() && p.offsets.as_ptr()!=q.offsets.as_ptr()));
    }
    assert_eq!((first,second),(2,3));
}
''')

    def test_sweep(self):
        exercise(r'''
fn main(){
    let mut m=manager();
    m.ids=vec![identity(1,1,&[11,20]),identity(2,2,&[11]),identity(3,9,&[11,21,22]),
        identity(4,3,&[20]),identity(5,9,&[21,23])];
    m.sweep_window_ids(11);
    let first=CHECKS.load(Relaxed);
    assert_eq!(m.ids.iter().map(|id|id.node).collect::<Vec<_>>(),[1,2,4]);
    assert_eq!(m.ids[0].observers,[20]);
    assert!(m.ids[1].observers.is_empty());
    assert_eq!(*m.app.events.borrow(),[(11,true),(22,false),(21,false),(23,false)]);
    m.sweep_window_ids(11);
    assert_eq!(m.app.events.borrow().len(),4);
    assert_eq!(first,5);
}
''')

    def test_sessions(self):
        exercise(r'''
fn main(){
    let mut m=manager();
    m.sessions=vec![session(1,1,11),session(2,2,12),session(3,3,13),
        session(4,3,13),session(5,4,14),session(6,9,15)];
    m.died(13,&mut WindowAuthority(&()));
    let count=CHECKS.load(Relaxed);
    assert_eq!(m.windows.revoked,Some((20,3)));
    assert_eq!(m.sessions.iter().map(|s|s.node).collect::<Vec<_>>(),[1,2,5]);
    assert_eq!(*m.app.events.borrow(),[(1013,true),(103,false),(106,false),(15,false),(104,false),(13,true)]);
    m.died(13,&mut WindowAuthority(&()));
    assert_eq!(m.app.events.borrow().len(),7);
    assert_eq!(count,6);
}
''')
