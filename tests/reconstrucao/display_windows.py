"""AET-250. Isolated window and dispatch contracts, without a guest."""
import re
import unittest

from .allocations import FRESH_COUNTER
from .display_scene import DISPLAY, exercise
from .display_split import module, source, split
from .selecao import function
from .constant_modules import pilot
from .switch_cost import method


WIRE = 'const TYPE_FD:u32=0;\n#[path="' + str(DISPLAY.parent / "binder/wire.rs") + '"] mod wire;\n'
TRANSPORT = r'''
use std::{cell::{Cell,RefCell},collections::VecDeque,io,rc::Rc,time::{Duration,Instant}};
use input_dispatcher::{Answer,Connection};
use input_message::*;
mod platforms{
    pub mod process {
        pub enum Clock{Monotonic}
        pub fn clock_ns(_:Clock)->std::io::Result<i64>{Ok(1_000_000_000)}
        pub fn entropy(_: &mut[u8])->std::io::Result<()>{Ok(())}
    }
    pub mod fd_events{
        pub struct Interest<'a>{pub fd:std::os::fd::BorrowedFd<'a>,pub read:bool,pub write:bool}
        pub struct Ready{pub read:bool,pub hangup:bool,pub error:bool,pub invalid:bool}
        pub fn poll_one(_:Interest,_:Option<std::time::Duration>)->std::io::Result<Ready>{
            Ok(Ready{read:false,hangup:false,error:false,invalid:false})
        }
    }
    pub mod packet_stream{
        use super::super::*;
        use std::os::fd::{AsFd,BorrowedFd};
        pub struct PacketStream(pub Rc<State>,pub std::fs::File);
        pub struct Packet{pub size:usize,pub count:usize}
        impl AsFd for PacketStream{fn as_fd(&self)->BorrowedFd<'_>{self.1.as_fd()}}
        impl PacketStream{
            pub fn receive(&self,b:&mut[u8],peek:bool)->io::Result<Option<Packet>>{
                assert!(!peek); self.0.capacity.set(b.len());
                let v=self.0.incoming.borrow_mut().pop_front().ok_or(io::ErrorKind::WouldBlock)?;
                let count=v.len().min(b.len()); b[..count].copy_from_slice(&v[..count]);
                Ok(Some(Packet{size:v.len(),count}))
            }
            pub fn send(&self,b:&[u8])->io::Result<usize>{
                self.0.sent.borrow_mut().push(b.to_owned());Ok(b.len())
            }
        }
    }
}
#[derive(Default)]
struct State{incoming:RefCell<VecDeque<Vec<u8>>>,sent:RefCell<Vec<Vec<u8>>>,capacity:Cell<usize>}
impl State{fn push(&self,b:Vec<u8>){self.incoming.borrow_mut().push_back(b);}}
fn channel()->(Rc<State>,Connection){
    let s=Rc::new(State::default());
    let stream=platforms::packet_stream::PacketStream(s.clone(),std::fs::File::open("/dev/null").unwrap());
    (s,Connection::new(stream))
}
fn ack(seq:u8)->Vec<u8>{let mut b=vec![0;24];b[0]=2;b[4]=seq;b}
'''


def connection(body):
    pilot(module("input_message") + module("input_dispatcher") + TRANSPORT + body)


class DisplayWindows(unittest.TestCase):
    def test_focus(self):
        connection(r'''
fn main(){
    let (s,mut c)=channel();
    c.initial_focus().unwrap();
    c.publish_local(Outgoing::Motion(Motion{
        origin:Origin{event_id:3,event_time:0,device_id:0,source:0,display_id:0},
        action:0,action_button:0,flags:0,meta_state:0,button_state:0,classification:0,
        edge_flags:0,down_time:0,transform:[0.;6],precision:(0.,0.),cursor:(0.,0.),
        raw_transform:[0.;6],pointers:vec![Pointer{id:1,tool_type:1,coords:Coords::default()}]
    })).unwrap();
    c.focus(false).unwrap();
    assert!(!c.focused());
    let sent=s.sent.borrow();
    assert_eq!(sent.iter().map(|b|(b[0],b[4])).collect::<Vec<_>>(),[(3,1),(1,2),(1,3),(3,4)]);
    assert_eq!(sent[2][68],3);
    assert_eq!(sent[3][12],0);
    drop(sent);
    let now=Instant::now();
    let deadline=c.monitor(now).unwrap().unwrap().1.unwrap();
    for seq in [42,3]{
        s.push(ack(seq));
        let answer=c.receive(now).unwrap().unwrap();
        assert_eq!(matches!(answer,Answer::Unknown{..}),seq==42);
        assert_eq!(c.monitor(now).unwrap().unwrap().1,Some(deadline));
    }
    assert!(!c.unresponsive(deadline));
    assert!(c.unresponsive(deadline+Duration::from_nanos(1)));
    let (s,mut c)=channel();
    s.push(ack(1));
    assert_eq!(c.initial_focus().unwrap_err().kind(),io::ErrorKind::InvalidData);
    assert!(s.sent.borrow().is_empty());
}
''')
        split("input_dispatcher", focus="initial_focus", delivery="receive")

    def test_layout(self):
        layout = source("window_parcels", "layout")
        response = source("window_parcels", "response")
        helpers = "\n".join(function(layout, name).removeprefix("pub(super) ") for name in
                            ("unsupported", "bad", "boolean", "string8", "char_sequence", "no_array"))
        limit = next(line for line in response.splitlines() if line.startswith("const MAX_MERGED"))
        pilot(WIRE + "use std::io;use wire::{Reader,Writer};\n" + helpers + "\n" + limit
              + "\n" + function(response, "post_draw_transaction") + r'''
fn main(){
    let mut r=Reader::new(&[1,0,0,0]);
    assert_eq!(no_array(&mut r).unwrap_err().kind(),io::ErrorKind::Unsupported);
    assert_eq!(char_sequence(&mut Reader::new(&[0;4])).unwrap_err().kind(),io::ErrorKind::Unsupported);
    for n in [0,1,64,65]{
        let mut w=Writer::default();
        w.i32(1).i32(1).i64(0).i32(0).i32(0).i32(0).i32(0).i64(0).i32(0).i32(4);
        w.null_binder();
        for _ in 0..6{w.i32(0);}
        w.i32(n);
        let start=w.bytes.len();
        for _ in 0..n{w.i64(42);}
        let mut r=Reader::new(&w.bytes);
        if n<=64{
            assert_eq!(post_draw_transaction(&mut r).unwrap(),n as u32);
            assert!(r.is_empty());
            if n>0{
                let mut short=Reader::new(&w.bytes[..w.bytes.len()-1]);
                assert!(post_draw_transaction(&mut short).is_err());
                assert_eq!(short.position() as usize,w.bytes.len()-8);
            }
        }else{
            assert!(post_draw_transaction(&mut r).is_err());
            assert_eq!(r.position() as usize,start);
        }
    }
}
''')
        split("window_parcels", layout="string8", response="post_draw_transaction")

    def test_offer(self):
        offer = method(source("window_manager", "publication"), "offer")
        pilot(WIRE + r'''
use std::io;
use wire::{Reader,Writer,Binder};
use crate::core::constants::android::{identity::SYSTEM_UID,selinux::SYSTEM_SERVER_CONTEXT};
mod android{pub mod binder{pub mod wire{pub(crate) use crate::wire::Binder;}}}
#[derive(Clone,Copy)]struct DisplayConfiguration;
struct Layout;
impl Layout{fn matches(&self,_:DisplayConfiguration)->bool{true}}
struct Process{activity_token:Binder,layout:Layout}
struct HostedWindows{publisher_pid:u32,animator_scale:f32,process:Process}
struct Parcel;
impl Parcel{fn new(_:Vec<u8>,o:Vec<u64>)->Self{assert_eq!(o,[4]);Self}}
fn push_binder(w:&mut Writer,o:&mut Vec<u64>,root:u64){
    assert_eq!(root,33);o.push(w.bytes.len() as u64)
}
struct Call<'a>{pid:u32,uid:u32,security_context:&'a[u8],objects:&'a[u64],parcel:&'a[u8]}
struct Manager{publisher_pid:Option<u32>,admitted:bool}
const OFFER_DESCRIPTOR:&str="aether.private.WindowOffer";
impl<'a> Manager{
    fn new(_: &(),_:u64,_:f32)->Self{Self{publisher_pid:None,admitted:false}}
    fn admit(&mut self,p:Process)->io::Result<()>{
        assert_eq!(p.activity_token,Binder::Handle(9));self.admitted=true;Ok(())
    }
''' + offer.replace("app: &'a A", "app: &'a ()").replace("super::", "") + r'''
}
fn main(){
    let mut plan=Some(Box::new(HostedWindows{publisher_pid:7,animator_scale:1.,
        process:Process{layout:Layout,activity_token:Binder::Null}}));
    let mut w=Writer::default();let mut offsets=vec![];
    w.interface(OFFER_DESCRIPTOR);w.handle(&mut offsets,9);
    let mut call=Call{pid:8,uid:1000,security_context:b"u:r:system_server:s0\0",objects:&offsets,parcel:&w.bytes};
    assert_eq!(Manager::offer(&(),33,&call,&mut plan,DisplayConfiguration).err().unwrap().kind(),io::ErrorKind::PermissionDenied);
    call.pid=7;call.objects=&[0];
    assert!(Manager::offer(&(),33,&call,&mut plan,DisplayConfiguration).is_err());
    assert!(plan.is_some());
    call.objects=&offsets;
    let (manager,_)=Manager::offer(&(),33,&call,&mut plan,DisplayConfiguration).unwrap();
    assert_eq!(manager.publisher_pid,Some(7));assert!(manager.admitted && plan.is_none());
    assert!(Manager::offer(&(),33,&call,&mut plan,DisplayConfiguration).is_err());
}
''')
        split("window_manager", publication="offer", dispatch="control")

    def test_wire(self):
        exercise(r'''
pub fn run(){
    let mut w=Writer::default();
    w.i32(44);w.bytes.extend([0u8;40]);w.i32(1);
    let object=w.bytes.len() as u64;
    let node=(1i64<<32)+9;
    w.i32(0x7362_2a85).i32(0).i64(node).i64(node).i32(12).i32(9).i64(0);
    // Unselected drawing fields through blur radius, then metadata presence.
    for _ in 0..47{w.i32(0);}
    w.i32(1);
    // Empty metadata, neutral colour and cadence through buffer presence.
    for _ in 0..42{w.i32(0);}
    w.i32(1).i32(16).i32(0).i32(0).i32(0).i32(1);
    w.null_binder();
    for _ in 0..6{w.i32(0);}
    w.null_binder();
    w.i32(0).i32(0).i64(0).i32(1).i32(0).i32(0).i32(0).i64(99).i32(0);
    let read=|bytes:&[u8],objects:&[u64]|{
        let mut r=Reader::with_objects(bytes,objects);
        let result=transaction(&mut r,crate::SCREEN,false,false);
        (result,r.position())
    };
    let tx=read(&w.bytes,&[object]).0.unwrap();
    assert_eq!(tx.layers.len(),1);assert_eq!(tx.layers[0].0.sequence(),9);
    assert!(read(&w.bytes,&[]).0.is_err());
    let end=w.bytes.len() as u64;
    w.handle(&mut vec![],18);
    let (err,pos)=read(&w.bytes,&[object,end]);
    assert_eq!(pos,end);assert_eq!(err.err().unwrap().kind(),ErrorKind::InvalidData);
}
''', wire=True)
        self.assert_wire_layout()

    def test_wire_fixtures(self):
        self.assert_wire_layout()

    def assert_wire_layout(self):
        # Moving the source one level changes the meaning of include_str!
        # even when the entire frozen block still has the expected hash.
        facade = DISPLAY / "scene_wire.rs"
        nested = DISPLAY / "scene_wire/mod.rs"
        self.assertNotEqual(facade.exists(), nested.exists())
        origin = facade if facade.exists() else nested
        body, tests = origin.read_text().split("#[cfg(test)]\nmod tests {", 1)
        paths = re.findall(r'include_str!\(\s*"([^"]+)"', tests)
        self.assertEqual(len(set(paths)), 10)
        expected = DISPLAY.parents[3] / "tests/fixtures/quickcore/scene"
        for path in paths:
            candidate = origin.parent / path
            self.assertTrue(candidate.is_file(), f"missing original scene input {candidate.name}")
            self.assertTrue(candidate.samefile(expected / candidate.name))
        for child, symbol in (("values", "invalid"), ("window", "write_window"),
                              ("layer", "layer_header"), ("display", "display_state"),
                              ("transaction", "transaction")):
            self.assertIn(f"mod {child};", body)
            self.assertNotIn(f"fn {symbol}(", body)
            self.assertIn(f"fn {symbol}(", (nested.parent / (child + ".rs")).read_text())

    def test_vacant(self):
        text = source("window_session", "removal")
        pilot(r'''
use std::cell::RefCell;
const MAX_WINDOWS:usize=8;
struct App(RefCell<Vec<u32>>);
impl App{
    fn forget(&self,h:u32,died:bool)->std::io::Result<()>{
        assert!(!died);self.0.borrow_mut().push(h);
        if h==19 {Err(std::io::Error::other("expected"))}else{Ok(())}
    }
}
struct Window{uid:u32,pid:u32,client:u32,dialog:Option<()>,background:Option<u32>,session:u64}
struct Vacant{token:u32,session:u64,owner:(u32,u32),above:u32}
struct S{windows:Vec<Window>,vacant:Vec<Vacant>,app:App}
impl S{
''' + method(text, "vacate") + "\n" + method(text, "sweep_vacant") + r'''
}
fn main(){
    let make=|client,pid| Window{uid:80,pid,client,dialog:None,background:None,session:42};
    let mut s=S{windows:vec![make(1,2),make(2,3),make(3,3)],vacant:vec![],app:App(RefCell::new(vec![]))};
    let mut base=make(4,3);base.background=Some(19);
    s.vacate(&mut base,0);assert_eq!(base.background,None);
    let p=&s.vacant[0];assert_eq!((p.session,p.above,p.owner),(42,2,(80,3)));
    base.background=Some(20);s.vacate(&mut base,2);
    base.background=Some(21);base.dialog=Some(());
    s.vacate(&mut base,0);assert_eq!(base.background,Some(21));
    s.sweep_vacant();assert!(s.app.0.borrow().is_empty());
    s.windows.clear();s.sweep_vacant();s.sweep_vacant();
    assert_eq!(*s.app.0.borrow(),[19,20]);assert!(s.vacant.is_empty());
}
''')
        split("window_session", window="extent", protocol="answer", switching="switch_activity",
              creation="add", layout="relayout", drawing="finish_drawing", removal="vacate")

    def test_strings(self):
        add = method(source("window_session", "creation"), "add")
        # Sample only storage used by the two strings and retained LayoutParams.
        # Do not count Binder replies, channel names or unrelated allocator traffic.
        if "let (title, package)" in add:
            prepare = add[add.index("let (title, package)"):add.index("let window = Window {")]
            assert "open_app_window(title," in add
            assert "params.title.as_deref().unwrap_or_default()" in add
        else:
            prepare = next(line for line in add.splitlines() if "let title =" in line)
            field = next(line for line in add.splitlines() if "package: params." in line)
            prepare += "\nlet package = " + field.split("package: ")[1].rstrip(",") + ";"
        capture = next(line for line in add.splitlines() if "dialog_params: dialog." in line)
        pilot(FRESH_COUNTER + r'''
struct Params{title:Option<String>,package_name:Option<String>}
struct Stored{title:String,package:String,dialog_params:Option<Box<Params>>}
fn capture(mut params:Params,dialog:Option<()>) -> Stored{
''' + prepare + "\nStored{title,package," + capture + r'''
}}
fn main(){
    let mut counts=vec![];
    for d in [Some(()),None]{
        let title="Ação".repeat(127);
        let package="org.fixture".repeat(47);
        let params=Params{title:Some(title.clone()),package_name:Some(package.clone())};
        FRESH.store(0,Relaxed);
        let got=capture(params,d);
        counts.push(FRESH.load(Relaxed));
        assert_eq!(got.title,title);assert_eq!(got.package,package);
        assert_eq!(got.dialog_params.is_some(),d.is_some());
        if let Some(saved)=got.dialog_params{
            assert_eq!(saved.title.unwrap(),title);
            assert_eq!(saved.package_name.unwrap(),package);
        }
        let empty=capture(Params{title:None,package_name:None},d);
        assert!(empty.title.is_empty()&&empty.package.is_empty());
    }
    assert_eq!(counts,[3,0]);
}
''')
    def test_response(self):
        connection(r'''
fn main(){
    let (s,mut c)=channel();
    for n in [0,23,25,31,33,2472]{
        let mut b=vec![0;32];b[0]=6;b[8]=9;b[24]=1;b.resize(n,0);
        s.push(b);s.push(ack(73));
        assert_eq!(c.receive(Instant::now()).unwrap_err().kind(),io::ErrorKind::InvalidData);
        assert!(matches!(c.receive(Instant::now()).unwrap(),Some(Answer::Unknown{seq:73})));
    }
    let mut b=vec![0;32];b[0]=6;b[8]=9;b[24]=1;s.push(b);
    assert!(matches!(c.receive(Instant::now()).unwrap(),Some(Answer::Timeline{event_id:9,..})));
    assert_eq!(MAX_MESSAGE,2472);
    assert_eq!(s.capacity.get(),32);
}
''')
