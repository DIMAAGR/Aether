"""AET-250. Exercise Android display contracts without a compositor or host UI."""
import unittest

from .display_scene import DISPLAY, exercise
from .selecao import function
from .constant_modules import pilot


def source(name, child="mod"):
    old = DISPLAY / (name + ".rs")
    return (old if old.exists() else DISPLAY / name / (child + ".rs")).read_text()


def split(name, **targets):
    """A green behavioural control alone cannot prove the planned move."""
    assert not (DISPLAY / (name + ".rs")).exists(), name + " still monolithic"
    facade = source(name)
    for target, symbol in targets.items():
        assert f"mod {target};" in facade
        assert f"fn {symbol}(" in source(name, target)


def module(name):
    old = DISPLAY / (name + ".rs")
    path = old if old.exists() else DISPLAY / name / "mod.rs"
    return f'#[path="{path}"] mod {name};\n'


class DisplaySplit(unittest.TestCase):
    def test_message(self):
        pilot(module("input_message") + r'''
use input_message::*;
fn main(){
    let mut coords=Coords::default();
    coords.resampled=true;
    for i in (0..29).rev(){coords.set(i,i as f32).unwrap()}
    coords.set(63,500.).unwrap();
    coords.set(1,-1.).unwrap();
    assert!(coords.set(30,0.).is_err());
    assert!(coords.set(64,0.).is_err());
    let p=Pointer{id:7,tool_type:9,coords};
    let message=|n|Outgoing::Motion(Motion{
        origin:Origin{event_id:0,event_time:0,device_id:0,source:0,display_id:0},
        action:0,action_button:0,flags:0,meta_state:0,button_state:0,classification:0,
        edge_flags:0,down_time:0,transform:[0.;6],precision:(0.,0.),cursor:(0.,0.),
        raw_transform:[0.;6],pointers:vec![p.clone();n]
    }).encode(13);
    for n in [0,17]{assert!(message(n).is_err())}
    for n in [1,16]{
        let bytes=message(n).unwrap();
        assert_eq!(bytes.len(),168+144*n);
        let mut expected=vec![0u8;bytes.len()];
        expected[0]=1;
        expected[4]=13;
        expected[12]=n as u8;
        for b in expected[168..].chunks_exact_mut(144){
            b[0]=7;b[4]=9;b[136]=1;
            b[8..16].copy_from_slice(&((u64::MAX<<35)|1).to_le_bytes());
            for i in 0..30{
                let v=match i {1=>-1.,29=>500.,_=>i as f32};
                b[16+4*i..20+4*i].copy_from_slice(&v.to_le_bytes());
            }
        }
        assert_eq!(bytes,expected);
    }
    let mut t=[0u8;33];
    t[0]=6;t[8]=17;t[16]=7;
    for time in [6,7,8]{
        t[24]=time;
        assert_eq!(matches!(Response::decode(&t[..32]),Ok(Response::Timeline{event_id:17,..})),time>7);
    }
    for n in [7,31,33]{assert!(Response::decode(&t[..n]).is_err())}
    t[0]=2;t[4]=11;
    assert!(matches!(Response::decode(&t[..24]),Ok(Response::Finished{seq:11,..})));
}
''')
        split("input_message", axes="set", encoding="decode")

    def test_cycle(self):
        exercise(r'''
pub fn run(){
    let mut s=Scene::default();
    let root=add(&mut s,None,CONTAINER);
    let base=add(&mut s,Some(root),BUFFER_STATE);
    let w=window(base,base,root);
    s.apply(11,vec![
        (root,Update{layer_stack:Some(0),..Update::default()}),
        (base,Update{sink:Some(w.sink),..Update::default()}),
    ],SCREEN).unwrap();
    s.latch(base,SCREEN).unwrap();
    let before=s.windows.clone();
    assert_eq!(before.len(),1);
    for relative in [false,true]{
        let mut first=Update{hidden:Some(true),..Update::default()};
        let mut second=Update::default();
        if relative {
            first.z=Some((1,Some(root)));
            second.z=Some((2,Some(base)));
        } else {
            second.parent=Some(Some(base));
        }
        let result=s.apply(11,vec![(base,first),(root,second)],SCREEN);
        assert!(matches!(result,Err(Error::Invalid)));
        assert!(std::sync::Arc::ptr_eq(&s.windows,&before));
        assert_eq!(s.latched,Some(base));
        assert_eq!(s.layers[&root].placement.parent,None);
        assert_eq!(s.layers[&base].placement.parent,Some(root));
        for id in [root,base] {
            assert_eq!(s.layers[&id].placement.relative_to,None);
            assert!(!s.layers[&id].placement.hidden);
        }
    }
    s.apply(11,vec![(root,Update{hidden:Some(true),..Update::default()})],SCREEN).unwrap();
    assert!(s.windows[0].hidden);
}
''')
        split("scene", geometry="app_extent", channels="input_windows", layers="create_child",
              producer="may_submit", transaction="apply")

    def test_callbacks(self):
        wire = DISPLAY.parent / "binder/wire.rs"
        pilot(module("display_manager") + r'''
use std::{cell::RefCell,io};
use subsystems::android;
use subsystems::android::binder::{Parcel,wire::Writer,host_service::{Call,Service}};
use subsystems::android::activity::authority::App;
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static ENCODE:AtomicUsize=AtomicUsize::new(0);
#[derive(Clone,Copy)] struct Refresh;
impl Refresh{fn hz(self)->f32{ENCODE.fetch_add(1,Relaxed);60.}}
#[derive(Clone,Copy)] struct DisplayConfiguration {
    width:u32,height:u32,density_dpi:u32,initial_task:Option<[i32;2]>,refresh:Refresh
}
mod subsystems {pub mod android {
    pub mod activity {pub mod authority{
        use crate::{Parcel,io};
        pub trait App{
            fn watch(&self,h:u32)->io::Result<()>;
            fn forget(&self,h:u32,dead:bool)->io::Result<()>;
            fn send(&self,h:u32,code:u32,p:Parcel)->io::Result<()>;
        }
    }}
    pub mod binder{
        const TYPE_FD:u32=0;
        #[path="WIRE_PATH"]pub mod wire;
        #[path="REFUSAL_PATH"]pub mod refusal;
        pub const STATUS_CODE:u32=8;
        pub struct Parcel(pub Vec<u8>);
        impl Parcel{pub fn new(bytes:Vec<u8>,o:Vec<u64>)->Self{assert!(o.is_empty());Self(bytes)}}
        pub mod host_service{
            use super::Parcel;
            pub const NODE:u64=1;
            pub struct Call<'a>{pub parcel:&'a[u8],pub objects:&'a[u64],pub pid:u32,
                pub uid:u32,pub node:u64,pub code:u32}
            pub trait Service{
                fn answer(&mut self,c:&Call<'_>)->Parcel;
                fn died(&mut self,h:u64);
                fn reply_flags(&self,node:u64,code:u32)->u32;
            }
        }
    }
}}
#[derive(Default)]struct Fake(RefCell<Vec<(char,u32)>>);
impl App for Fake{
    fn watch(&self,h:u32)->io::Result<()>{
        self.0.borrow_mut().push(('w',h));
        if h==99 {Err(io::Error::other("watch"))}else{Ok(())}
    }
    fn forget(&self,h:u32,d:bool)->io::Result<()>{
        self.0.borrow_mut().push((if d{'d'}else{'f'},h));
        if h==7{Err(io::Error::other("release"))}else{Ok(())}
    }
    fn send(&self,h:u32,c:u32,p:Parcel)->io::Result<()>{
        assert_eq!(c,1);assert!(!p.0.is_empty());self.0.borrow_mut().push(('s',h));Ok(())
    }
}
fn call(m:&mut impl Service,pid:u32,h:u32,events:i64)->Vec<u8>{
    let mut w=Writer::default();let mut o=vec![];
    w.interface(display_manager::DESCRIPTOR);
    if h==0{w.i32(0);}else{w.handle(&mut o,h);w.i64(events);}
    m.answer(&Call{node:1,code:if h==0{1}else{5},pid,uid:20,parcel:&w.bytes,objects:&o}).0
}
fn main(){
    let app=Fake::default();
    let mut m=display_manager::DisplayManager::new(&app,DisplayConfiguration{
        width:80,height:60,density_dpi:120,initial_task:None,refresh:Refresh});
    let before=call(&mut m,1,0,0);
    m.resize([80,60]);
    assert_eq!(before,call(&mut m,1,0,0));
    assert_eq!(ENCODE.load(Relaxed),1);
    for (pid,h,mask) in [(1,3,0),(1,5,4),(2,7,4)]{
        assert_eq!(call(&mut m,pid,h,mask),[0;4]);
    }
    assert_ne!(call(&mut m,3,9,32),[0;4]);
    assert_ne!(call(&mut m,3,99,4),[0;4]);
    m.resize([64,48]);
    assert_ne!(before,call(&mut m,1,0,0));
    assert_eq!(ENCODE.load(Relaxed),2);
    m.died(3);m.died(3);
    m.resize([40,20]);
    assert_eq!(call(&mut m,3,11,4),[0;4]);
    assert!(m.release().is_err());m.release().unwrap();
    m.resize([80,60]);
    assert_eq!(*app.0.borrow(),[('w',3),('w',7),('w',99),('s',3),('s',7),
        ('d',3),('s',7),('w',11),('f',7),('f',11)]);
}
'''.replace("WIRE_PATH", str(wire)).replace("REFUSAL_PATH", str(wire.with_name("refusal.rs"))))
        split("display_manager", projection="dispatch", callbacks="register")

    def test_pulse(self):
        facade = source("vsync")
        cadence = source("vsync", "cadence")
        subscription = source("vsync", "subscriptions")
        drop = "impl Drop for BitTubeSender"
        owner = next(text for text in (subscription, facade, cadence) if drop in text)
        shutdown = owner[owner.index(drop):owner.index("\n}", owner.index(drop))+2]
        # Only the loop owns the synthetic descriptor. No worker, kqueue or real deadline.
        pilot(r'''
use std::{cell::RefCell,rc::Rc,io::{self,ErrorKind},sync::{Arc,Mutex,Weak},time::Duration};
type File=();
struct Live{writer:Option<()>}
type DisplayLifetime=Mutex<Live>;
const NANOS_PER_SECOND:u64=1_000_000_000;
const REQUEST_NEXT:u8=1;
const REVOKED:usize=2;
#[derive(Default)]struct State{closed:bool,records:Vec<Vec<u8>>}
struct BitTubeSender(Rc<RefCell<State>>);
trait Output{
    fn shutdown(&self,mode:std::net::Shutdown)->io::Result<()>;
    fn try_send_record(&self,data:&[u8])->io::Result<()>;
}
impl Output for Rc<RefCell<State>>{
    fn shutdown(&self,mode:std::net::Shutdown)->io::Result<()>{
        assert_eq!(mode,std::net::Shutdown::Write);self.borrow_mut().closed=true;Ok(())
    }
    fn try_send_record(&self,data:&[u8])->io::Result<()>{
        assert!(!self.borrow().closed);self.borrow_mut().records.push(data.into());Ok(())
    }
}
struct Connected;
struct Read{count:usize}
impl Connected{
    fn receive(&self,b:&mut [u8],_:bool,_:bool)->io::Result<Read>{
        b[..2].copy_from_slice(&[1,1]);Ok(Read{count:2})
    }
    fn send(&self,_:&[u8])->io::Result<usize>{panic!("unexpected local send")}
}
struct Ready{token:usize,error:bool,hangup:bool}
thread_local!{static NOW:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};}
fn monotonic_ns()->io::Result<u64>{Ok(NOW.get())}
struct ReadQueue(std::cell::Cell<u32>,bool);
impl ReadQueue{
    fn wait(&self,n:usize,t:Option<Duration>)->io::Result<Vec<Ready>>{
        assert_eq!(n,2);
        let step=self.0.get();self.0.set(step+1);
        let ready=|token|Ready{token,error:false,hangup:false};
        match step{
            0=>{assert!(t.is_none());Ok(vec![ready(1)])}
            1=>{assert_eq!(t.unwrap().as_nanos(),16_666_667);Err(ErrorKind::Interrupted.into())}
            2=>{
                assert!(t.is_some());NOW.set(50_000_000);
                if self.1{Ok(vec![ready(1),ready(2)])}else{Ok(vec![])}
            }
            3=>{assert!(t.is_none());Ok(vec![ready(2)])}
            _=>panic!("missed revoke")
        }
    }
}
#[derive(Clone,Copy)]struct Refresh{frames:u32,seconds:u32}
impl Refresh {
''' + "\n".join("    "+cadence[i:cadence.index("\n    }",i)+6]
                for i in [cadence.index("fn phase("),cadence.index("fn deadline(")]) + "\n}\n"
              + shutdown + "\n" + function(cadence, "event").removeprefix("pub(super) ")
              + "\n" + function(subscription, "serve") + r'''
fn main(){
    let a=Rc::new(RefCell::new(State::default()));
    let b=Rc::new(RefCell::new(State::default()));
    for (revoke,tube) in [(true,&a),(false,&b)]{
        assert!(!b.borrow().closed);
        NOW.set(0);
        let live=Arc::new(Mutex::new(Live{writer:Some(())}));
        serve(Connected,(),Arc::downgrade(&live),ReadQueue(0.into(),revoke),
            Refresh{frames:60,seconds:1},Some(BitTubeSender(tube.clone()))).unwrap();
        assert!(tube.borrow().closed);
    }
    assert!(a.borrow().records.is_empty());
    let b=b.borrow();assert_eq!(b.records.len(),1);
    let packet=&b.records[0];
    assert_eq!(packet.len(),216);
    for (at,n) in [(16,50_000_000u64),(48,3),(56,66_666_667),(64,66_666_667)]{
        assert_eq!(&packet[at..at+8],&n.to_le_bytes());
    }
}
''')
        split("vsync", cadence="phase", subscriptions="serve")

    def test_anchor(self):
        exercise(r'''
pub fn run(){
    let mut s=Scene::default();
    let id=add(&mut s,None,BUFFER_STATE);
    COMPS.store(0,Relaxed);
    assert!(s.layers.contains_key(&id));
    assert_eq!(COMPS.load(Relaxed),1);
    let mut costs=vec![];
    assert_eq!(s.anchor(11,LayerId(44)),Err(Error::Missing));
    for owner in [11,90] {
        for live in [false,true] {
            for retired in [false,true] {
                for ty in [CONTAINER,BUFFER_STATE] {
                    for requester in [11,90,12] {
                        let l=s.layers.get_mut(&id).unwrap();
                        l.owner=owner;l.handle_alive=live;l.producer_retired=retired;l.flags=ty;
                        let granted=owner==90 && !retired && ty==BUFFER_STATE && requester==11;
                        let expected=if !live {Err(Error::Missing)}
                            else if requester==owner || granted {Ok(())}else{Err(Error::Owner)};
                        COMPS.store(0,Relaxed);
                        let actual=s.anchor(requester,id);
                        costs.push(COMPS.load(Relaxed));
                        assert_eq!(actual,expected);
                        assert_eq!(s.owned(requester,id).is_ok(),live && requester==owner);
                    }
                }
            }
        }
    }
    let l=s.layers.get_mut(&id).unwrap();
    l.producer_retired=false;l.metadata.insert(6,vec![11]);
    assert_eq!(s.anchor(11,id),Err(Error::Owner));
    assert_eq!(costs.into_iter().max(),Some(1));
}
''')

    def test_producer(self):
        exercise(r'''
pub fn run(){
    let mut s=Scene::default();
    let id=add(&mut s,None,BUFFER_STATE);
    let mut probe=window(id,id,id).sink;
    probe.uid=10009;
    let Endpoint::Channel(c)=&mut probe.endpoint else{panic!()};
    c.package="dev.aether.activityprobe".into();c.flags=0x81810120u32 as i32;
    assert!(probe.historical_probe());
    let mut maximum=0;
    for bits in 0..32 {
        for raw in [11u32.to_le_bytes().to_vec(),vec![11,0,0],vec![11,0,0,0,0],vec![0;4]] {
            let l=s.layers.get_mut(&id).unwrap();
            l.metadata.insert(6,raw.clone());
            let wms=bits&1!=0;
            l.owner=if wms {90}else{11};
            l.handle_alive=bits&2!=0;l.producer_retired=bits&4!=0;
            l.flags=if bits&8!=0{BUFFER_STATE}else{CONTAINER};
            l.placement.sink=(bits&16!=0).then(||probe.clone());
            for uid in [20,21]{
                let identity=bits&10==10 && uid==20 && raw==11u32.to_le_bytes();
                let can=identity && bits&20==0;
                assert_eq!(s.producer(id,uid,11),identity);
                assert_eq!(s.may_submit(id,uid,11),can);
                assert!(!s.producer(id,uid,0));
                assert!(!s.may_submit(id,uid,12));
                COMPS.store(0,Relaxed);
                let got=s.window_producer(id,uid);
                maximum=maximum.max(COMPS.load(Relaxed));
                assert_eq!(got,(wms&&can).then_some(11));
            }
        }
    }
    let l=s.layers.get_mut(&id).unwrap();
    l.producer_retired=false;l.placement.sink=None;
    l.metadata.insert(6,22u32.to_le_bytes().to_vec());
    assert_eq!(s.window_producer(id,20),Some(22));
    for bad in [1,6]{
        let bytes=s.layers.get_mut(&id).unwrap().metadata.remove(&bad).unwrap();
        assert_eq!(s.window_producer(id,20),None);
        s.layers.get_mut(&id).unwrap().metadata.insert(bad,bytes);
    }
    assert_eq!(maximum,1);
}
''')

    def test_child(self):
        exercise(r'''
pub fn run(){
    let mut s=Scene::default();
    let make=|parent,flags|Creation{parent,flags,metadata:BTreeMap::new(),name:"child".into()};
    COMPS.store(0,Relaxed);
    let child=s.create_child(20,11,make(None,EFFECT)).unwrap();
    let after=COMPS.load(Relaxed);
    assert_eq!(s.layers[&child].app_uid,Some(20));
    assert!(!s.layers[&child].placement.attached_to_display);
    assert_eq!(COMPS.load(Relaxed)-after,2);
    let base=s.create(11,make(None,CONTAINER)).unwrap();
    assert_eq!(s.layers[&base].app_uid,None);
    assert!(s.layers[&base].placement.attached_to_display);
    let nested=s.create_child(20,11,make(Some(base),BUFFER_STATE)).unwrap();
    assert_eq!(s.layers[&nested].placement.parent,Some(base));
    assert!(!s.layers[&nested].placement.attached_to_display);
    let w=add(&mut s,None,BUFFER_STATE);
    s.layers.get_mut(&w).unwrap().owner=90;
    assert!(s.create_child(20,11,make(Some(w),CONTAINER)).is_ok());
    let before=(s.next,s.layers.len());
    assert_eq!(s.create_child(21,11,make(Some(w),CONTAINER)),Err(Error::Owner));
    s.retire_producer(w);
    assert_eq!(s.create_child(20,11,make(Some(w),u32::MAX)),Err(Error::Owner));
    assert_eq!(s.create_child(20,11,make(Some(LayerId(900)),u32::MAX)),Err(Error::Missing));
    assert_eq!(s.create(11,make(Some(LayerId(900)),u32::MAX)),Err(Error::Unsupported));
    assert_eq!(before,(s.next,s.layers.len()));
    while s.layers.len()<MAX_APP_LAYERS+1{add(&mut s,None,CONTAINER);}
    assert_eq!(s.create_child(20,11,make(None,u32::MAX)),Err(Error::Unsupported));
    assert_eq!(s.create_child(20,11,make(None,CONTAINER)),Err(Error::Capacity));
    assert_eq!(after,0);
}
''')
