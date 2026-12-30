"""AET-249. Focus ownership, alarm mutations and media session state."""
import unittest

from .facade_owners import mounted

from .selecao import ROOT, function
from .constant_modules import pilot
from .wire_text import HARNESS


def example(module, case):
    android = ROOT / "src/subsystems/android"
    binder = android / "binder"
    root = android / "facades"
    facade = (root / "mod.rs").read_text()
    limit = next(l for l in (binder / "parcel/mod.rs").read_text().splitlines() if "const MAX_PARCEL:" in l)
    finish = function(facade, "finish").replace("if request.is_empty()", "FINISH.fetch_add(1,Relaxed); if request.is_empty()")
    body = (HARNESS.split("const VALUES:")[0] + "use crate::core::constants::units::KIB;\n" + limit + "\n"
            + f'#[path="{binder}/wire.rs"] pub mod wire;\n'
            + f'#[path="{binder}/kept.rs"] mod kept;\n'
            + f'#[allow(unfulfilled_lint_expectations)] #[path="{binder}/bundle/mod.rs"] pub mod bundle;\n'
            + FIXTURE + function(facade, "malformed") + "\n"
            + function(facade, "unanswered") + "\n" + finish + "\n")
    body += "mod facades { use super::*; fn note(line:std::fmt::Arguments){eprintln!(\"{line}\")}\n"
    for name in (("alarm", "media_session") if module == "media_session" else (module,)):
        source = mounted(root / name) if (root / name / "mod.rs").exists() else (root / f"{name}.rs").read_text()
        if name == "alarm":
            marker = "#[derive(Clone, Copy, Debug, PartialEq)]\npub(super) enum Target"
            assert source.count(marker) == 1
            source = source.replace(marker, marker.replace(", PartialEq", "")) + EQ
        body += "mod " + name + "{\n" + source + "\n"
        if name == module:
            body += case
        body += "\n}\n"
    pilot(body + "pub fn check(){" + module + "::run()}} fn main(){facades::check()}\n")


EQ = r"""
impl PartialEq for Target {
    fn eq(&self,other:&Self)->bool{
        COMPS.fetch_add(1,Relaxed);
        match (*self,*other){
            (Self::Sender(a),Self::Sender(b))=>a==b,
            (Self::Listener(a),Self::Listener(b))=>a==b,
            _=>false,
        }
    }
}
"""

FIXTURE = r"""
use std::{io,cell::{Cell,RefCell}};
static FINISH:AtomicUsize=AtomicUsize::new(0);
static COMPS:AtomicUsize=AtomicUsize::new(0);
const EX_BAD_PARCELABLE:i32=-2;
const EX_UNSUPPORTED_OPERATION:i32=-7;
const EX_ILLEGAL_ARGUMENT:i32=-3;
const EX_ILLEGAL_STATE:i32=-5;
const EX_SECURITY:i32=-1;
const USER_CURRENT:i32=-2;
const ALARM_COMPLETE_NODE:u64=99;
const ACCESSIBILITY_NODE:u64=300;
pub mod activity{pub mod authority{pub const FIRST_SENDER_NODE:u64=1<<30;}}
mod android{
    pub use crate::activity;
    pub mod binder{pub mod refusal{pub fn note(line:std::fmt::Arguments){eprintln!("{line}")}}pub mod host_service{pub(crate) use crate::push_binder;}}
    pub mod intent{
        #[derive(Default)]
        pub struct Intent{
            pub action:Option<String>,pub flags:i32,pub content_user_hint:i32,
            pub extras:Option<crate::bundle::PrivateExtras>,pub other:bool,
        }
        impl Intent{pub fn write(&self,_:&mut crate::Writer){unreachable!()}}
    }
}
mod platforms{pub mod process{
    pub enum Clock{Realtime,BootTime}
    pub fn clock_time(_:Clock)->std::io::Result<(i64,i64)>{Ok((6,0))}
}}
pub(crate) fn push_binder(_: &mut Writer,_:&mut Vec<u64>,_:u64){unreachable!()}
#[derive(Debug)] enum Refusal{Exception(i32,String)}
struct Call<'a>{code:u32,uid:u32,pid:u32,node:u64,objects:&'a[u64],parcel:&'a[u8]}
fn call<'a>(code:u32,w:&'a Writer,objects:&'a[u64])->Call<'a>{
    Call{code,uid:42,pid:9,node:0,objects,parcel:&w.bytes}
}
struct Parcel{bytes:Vec<u8>}
impl Parcel{fn new(bytes:Vec<u8>,objects:Vec<u64>)->Self{assert!(objects.is_empty());Self{bytes}}}
trait App{
    fn send(&self,handle:u32,code:u32,parcel:Parcel)->io::Result<()>;
    fn watch(&self,handle:u32)->io::Result<()>;
    fn forget(&self,handle:u32,dead:bool)->io::Result<()>;
}
#[derive(Default)]
struct Recorder{
    fail:Cell<u32>,events:RefCell<Vec<(u32,u32)>>,sent:RefCell<Vec<(u32,u32,Vec<u8>)>>
}
impl App for Recorder{
    fn watch(&self,h:u32)->io::Result<()>{
        self.events.borrow_mut().push((h,1));
        if self.fail.get()==h{return Err(io::ErrorKind::NotFound.into())}Ok(())
    }
    fn forget(&self,h:u32,dead:bool)->io::Result<()>{
        self.events.borrow_mut().push((h,if dead{3}else{2}));
        if self.fail.get()==h{return Err(io::ErrorKind::NotFound.into())}Ok(())
    }
    fn send(&self,h:u32,code:u32,p:Parcel)->io::Result<()>{
        self.sent.borrow_mut().push((h,code,p.bytes));Ok(())
    }
}
"""

FOCUS = r"""
fn focus(a:&mut Audio,app:&Recorder,client:&str,h:u32,d:u32)->Result<i32,Refusal>{
    let mut w=Writer::default();let mut offsets=vec![];
    w.i32(1).i32(1).i32(3).i32(-1).i32(0).i32(0).i32(0).i32(NULL_BUNDLE).i32(2);
    w.handle(&mut offsets,h);w.handle(&mut offsets,d);
    w.string(client).string("demo").i32(-1).i32(0);w.null_binder();w.i32(35);
    a.request_focus(app,&call(REQUEST_FOCUS,&w,&offsets),"demo",
        &mut Reader::with_objects(&w.bytes,&offsets))
}
"""

class AudioAlarm(unittest.TestCase):
    def test_focus(self):
        example("audio", FOCUS + r"""
pub(super) fn run(){
    let mut a=Audio::default();let app=Recorder::default();
    assert_eq!(focus(&mut a,&app,"old",1,2).unwrap(),REQUEST_GRANTED);
    assert_eq!(app.events.take(),[(1,1),(2,1)]);
    app.fail.set(8);
    assert!(focus(&mut a,&app,"new",8,7).is_err());assert_eq!(app.events.take(),[(8,1)]);
    assert!(focus(&mut a,&app,"new",2,8).is_err());assert_eq!(app.events.take(),[(8,1)]);
    assert!(focus(&mut a,&app,"old",7,8).is_ok());assert!(app.events.take().is_empty());
    assert!(focus(&mut a,&app,"new",7,8).is_err());
    assert!(app.sent.borrow().is_empty());assert_eq!(a.stack.len(),1);assert_eq!(a.stack[0].lost,0);
    assert_eq!(app.events.take(),[(7,1),(8,1),(7,2)]);
    app.fail.set(0);
    assert_eq!(focus(&mut a,&app,"new",7,7).unwrap(),REQUEST_GRANTED);
    assert_eq!(app.events.take(),[(7,1)]);assert!(a.died(&app,7));
    assert_eq!(app.events.take(),[(7,3)]);assert_eq!(app.sent.take().len(),2);
}
""")

    def test_handles(self):
        example("audio", FOCUS + r"""
pub(super) fn run(){
    let mut a=Audio::default();let app=Recorder::default();
    a.stack.reserve(2);app.events.borrow_mut().reserve(10);
    let h=Holder{client:"demo".into(),gain:2,flags:0,callback:7,dispatcher:Some(8),lost:0,notified:false};
    app.fail.set(7);
    let (result,drop_cost)=measured(||a.drop_unused(&app,&h,None));
    assert!(result.is_err());assert_eq!(app.events.take(),[(7,2),(8,2)]);
    app.fail.set(0);
    let mut w=Writer::default();let mut offsets=vec![];
    w.i32(1).i32(1).i32(3).i32(-1).i32(0).i32(0).i32(0).i32(NULL_BUNDLE).i32(2);
    w.handle(&mut offsets,7);w.handle(&mut offsets,8);
    w.string("demo").string("demo").i32(-1).i32(0);w.null_binder();w.i32(35);
    app.events.borrow_mut().reserve(10);
    let (result,acquire)=measured(||a.request_focus(&app,&call(REQUEST_FOCUS,&w,&offsets),
        "demo",&mut Reader::with_objects(&w.bytes,&offsets)));
    assert_eq!(result.unwrap(),REQUEST_GRANTED);
    assert_eq!(app.events.take(),[(7,1),(8,1)]);
    a.release(&app).unwrap();assert_eq!(app.events.take(),[(7,2),(8,2)]);
    assert_eq!((drop_cost,acquire),((0,0),(2,0)));
}
""")

    def test_replace(self):
        example("alarm", r"""
fn add(a:&mut Alarms,app:&Recorder,h:u32)->Result<(),Refusal>{
    let mut w=Writer::default();let mut offsets=vec![];
    w.string("demo").i32(3).i64(12_000).i64(0).i64(0).i32(0).i32(0);
    w.handle(&mut offsets,h);
    w.i32(-1).i32(0).i32(0);
    set(a,app,&call(SET,&w,&offsets),"demo",&mut Reader::with_objects(&w.bytes,&offsets))
}
pub(super) fn run(){
    let mut a=Alarms::default();let app=Recorder::default();
    for h in 1..=500{add(&mut a,&app,h).unwrap();}
    assert_eq!(app.events.take().len(),500);
    COMPS.store(0,Relaxed);add(&mut a,&app,7).unwrap();
    let comparisons=COMPS.load(Relaxed);
    assert_eq!(a.armed.len(),500);assert_eq!(a.armed.last().unwrap().target,Target::Listener(7));
    assert!(app.events.take().is_empty());
    app.fail.set(501);
    assert!(matches!(add(&mut a,&app,501),Err(Refusal::Exception(EX_UNSUPPORTED_OPERATION,_))));
    assert_eq!(app.events.take(),[(501,1)]);
    app.fail.set(0);
    assert!(matches!(add(&mut a,&app,501),Err(Refusal::Exception(EX_ILLEGAL_STATE,_))));
    assert_eq!(app.events.take(),[(501,1),(501,2)]);
    let mut expected:Vec<_>=(1..=500).filter(|h|*h!=7).map(Target::Listener).collect();
    expected.push(Target::Listener(7));
    assert_eq!(a.due(Now{elapsed:12_000,wall:1}),expected);
    assert_eq!(comparisons,7);
}
""")

    def test_remove(self):
        example("alarm", r"""
pub(super) fn run(){
    let app=Recorder::default();let mut counts=vec![];
    for code in [REMOVE,REMOVE_ALL]{
        let mut a=Alarms::default();
        a.armed.push(Armed{target:Target::Listener(3),kind:3,trigger:1,earliest:1,interval:0,clock:None});
        for bad in [true,false]{
            let mut w=Writer::default();let mut o=vec![];
            if code==REMOVE{w.i32(0);w.handle(&mut o,3);}else{w.string("demo");}
            if bad{w.i32(0);}
            FINISH.store(0,Relaxed);
            let result=answer(&mut a,&app,&call(code,&w,&o),"demo",&mut Reader::with_objects(&w.bytes,&o),
                       &mut Writer::default(),&mut vec![]);
            counts.push(FINISH.load(Relaxed));assert_eq!(result.is_err(),bad);
            assert_eq!(a.armed.is_empty(),!bad);
            if bad{assert!(app.events.take().is_empty());}else{assert_eq!(app.events.take(),[(3,2)]);}
        }
    }
    assert_eq!(counts,[1;4]);
}
""")

    def test_metadata(self):
        example("media_session", r"""
pub(super) fn run(){
    let app=Recorder::default();
    let mut s=Session{duration:47,metadata:vec![8;16],controllers:vec![7],..Session::default()};
    let mut before=vec![];
    for n in 0..5{
        let mut w=Writer::default();
        if n==3{w.i32(1).i32(12).i32(0x4c44_4e42).i32(1).i32(-1).i32(999).i32(32);}
        else{w.i32(0);}
        w.i64(n+100);
        if n!=0{w.i32(-1);}
        if n==1{w.i32(1);}
        let o:&[u64]=if n==2{&[0]}else{&[]};
        let result=s.told(&app,&call(SET_METADATA,&w,o),&mut Reader::new(&w.bytes),
                     &mut Writer::default(),&mut vec![]);
        if n<4{
            assert!(result.is_err());assert_eq!(s.metadata,[8;16]);assert!(app.sent.take().is_empty());
            before.push(s.duration);
        }else{
            result.unwrap();assert_eq!(s.duration,104);assert_eq!(s.metadata,[0;4]);
            assert_eq!(app.sent.take().len(),1);
        }
    }
    assert_eq!(before,[47;4]);
}
""")

    def test_queue(self):
        example("media_session", r"""
pub(super) fn run(){
    let app=Recorder::default();let mut s=Session::default();let mut costs=vec![];
    for queue in [None,Some(vec![]),Some(vec![vec![7;40],vec![3;104]])]{
        s.queue=queue;
        let mut reply=Writer::default();reply.bytes.reserve(512);reply.i32(0);
        let w=Writer::default();
        let (result,cost)=measured(||s.controlled(&app,&call(GET_QUEUE,&w,&[]),"demo",
                  &mut Reader::new(&[]),&mut reply,&mut vec![]));
        result.unwrap();costs.push(cost);
        let mut expected=Writer::default();expected.i32(0).i32(s.queue.is_some().into());
        if let Some(q)=&s.queue{
            expected.i32(q.len() as i32);
            if !q.is_empty(){expected.string(QUEUE_ITEM);}
            for bytes in q{expected.i32(1).bytes.extend_from_slice(bytes);}
        }
        assert_eq!(reply.bytes,expected.bytes);
    }
    let w=Writer::default();
    let (result,cost)=measured(||s.told(&app,&call(RESET_QUEUE,&w,&[]),&mut Reader::new(&[]),
                    &mut Writer::default(),&mut vec![]));
    result.unwrap();costs.push(cost);assert!(s.queue.is_none());
    s.controllers=vec![6,7];
    let mut w=Writer::default();w.i32(2).i32(1).string(QUEUE_ITEM).i64(44).i32(0);
    s.enqueue(&app,&call(SEND_LIST,&w,&[])).unwrap();assert!(app.sent.take().is_empty());
    let mut w=Writer::default();w.i32(1).string(QUEUE_ITEM).i64(45);
    s.enqueue(&app,&call(SEND_LIST,&w,&[])).unwrap();
    let mut expected=Writer::default();
    expected.interface(CONTROLLER_CALLBACK).i32(1).i32(2).string(QUEUE_ITEM).i32(1).i64(44).i32(1).i64(45);
    assert_eq!(app.sent.take(),[(6,ON_QUEUE_CHANGED,expected.bytes.clone()),(7,ON_QUEUE_CHANGED,expected.bytes)]);
    assert_eq!(costs,[(0,0);4]);
}
""")

    def test_rest(self):
        example("media_session", r"""
pub(super) fn run(){
    let app=Recorder::default();let mut s=Session::default();
    let mut costs=vec![];
    for code in [SET_PLAYBACK_TO_LOCAL,SET_MEDIA_BUTTON_BROADCAST_RECEIVER,SET_EXTRAS]{
        let mut w=Writer::default();w.i32(1).bytes.extend([3;4096]);
        let (result,cost)=measured(||s.told(&app,&call(code,&w,&[]),&mut Reader::new(&w.bytes),
               &mut Writer::default(),&mut vec![]));
        result.unwrap();costs.push(cost);
        if code==SET_EXTRAS{assert_eq!(s.extras,w.bytes);}
        for words in [vec![],vec![1],vec![0,1],vec![2,1]]{
            let mut bad=Writer::default();for v in words{bad.i32(v);}
            assert!(s.told(&app,&call(code,&bad,&[]),&mut Reader::new(&bad.bytes),
                    &mut Writer::default(),&mut vec![]).is_err());
        }
        assert!(s.told(&app,&call(code,&w,&[0]),&mut Reader::new(&w.bytes),
                    &mut Writer::default(),&mut vec![]).is_err());
    }
    assert_eq!(s.extras.len(),4100);
    assert_eq!(costs,[(0,0),(0,0),(1,0)]);
}
""")

    def test_ended(self):
        example("media_session", r"""
pub(super) fn run(){
    let app=Recorder::default();let mut ss=Sessions::default();
    let mut s=Session{number:1,callback:7,queue:Some(vec![vec![3;8]]),..Session::default()};
    let node=s.node(QUEUE_PART);
    s.end(&app,false).unwrap();assert!(s.queue.is_none());
    ss.known.push(s);
    let mut w=Writer::default();w.i32(1).i32(1).string(QUEUE_ITEM).i64(3);
    let mut c=call(SEND_LIST,&w,&[]);c.node=node;
    let result=ss.answer_session(&app,&c,"demo");
    println!("late accepted={} queue={} pending={}",result.is_ok(),
            ss.known[0].queue.is_some(),ss.known[0].coming.is_some());
    assert!(ss.known[0].ended);assert!(app.sent.take().is_empty());
    assert_eq!(app.events.take(),[(7,2)]);
}
""")
