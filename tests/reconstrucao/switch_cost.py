"""R250-SW. Extract real transfer methods, instrument only the surrounding ports."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


def method(source, name, counter=None):
    start = source.index(f"fn {name}(")
    body = source[start:source.index("\n    }", start) + 6]
    if counter:
        body = body.replace("{", f"{{\n        {counter}.fetch_add(1, Relaxed);", 1)
    return body


def transfer(case):
    session = ROOT / "src/subsystems/android/display/window_session.rs"
    main = session.read_text()
    switching = session.with_suffix("") / "switching.rs"
    code = switching.read_text() if switching.exists() else main
    methods = "\n".join(method(main, name) for name in ("admit", "owns_handle", "holder"))
    methods += "\n" + "\n".join(method(code, name) for name in (
        "switch_activity", "cover_floating", "leave_floating", "uncover"))
    window = "\n".join([method(main, "undrawn"), method(main, "is_overlay", "OVERLAYS"),
                        method(main, "is_floating_activity", "FLOATING")])
    pilot(FRESH_COUNTER + r'''
use std::{io, cell::{Cell, RefCell}, ops::{Deref, DerefMut}};
use io::ErrorKind::{AlreadyExists, BrokenPipe, PermissionDenied, ResourceBusy};
type Action = (&'static str, u32);
thread_local! {
    static ACTIONS: RefCell<Vec<Action>> = RefCell::new(Vec::with_capacity(128));
    static FAIL: Cell<Action> = const { Cell::new(("",0)) };
}
static OVERLAYS: AtomicUsize = AtomicUsize::new(0);
static FLOATING: AtomicUsize = AtomicUsize::new(0);
static SCANS: AtomicUsize = AtomicUsize::new(0);
fn reset() {
    ACTIONS.with_borrow_mut(Vec::clear);
    FAIL.set(("",0));
    OVERLAYS.store(0,Relaxed);
    FLOATING.store(0,Relaxed);
    SCANS.store(0,Relaxed);
    FRESH.store(0,Relaxed);
}
fn action(kind:&'static str, value:u32) -> io::Result<()> {
    ACTIONS.with_borrow_mut(|calls| calls.push((kind,value)));
    if FAIL.get()==(kind,value) { Err(BrokenPipe.into()) } else { Ok(()) }
}
fn trace(expected:&[Action]) {
    ACTIONS.with_borrow(|calls| assert_eq!(calls.as_slice(), expected));
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Binder { Null, Local(u64), Handle(u32) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switch { Over { see_through:bool }, Back { stayed:bool } }
const OVER: Switch = Switch::Over { see_through:false };
const BACK: Switch = Switch::Back { stayed:false };
const STAYED: Switch = Switch::Back { stayed:true };
struct Process { pid:u32, uid:u32, activity_token:Binder, opened:bool, see_through:bool }
struct Processes(Vec<Process>);
impl Deref for Processes {
    type Target = Vec<Process>;
    fn deref(&self)->&Self::Target { &self.0 }
}
impl DerefMut for Processes {
    fn deref_mut(&mut self)->&mut Self::Target { &mut self.0 }
}
impl Processes {
    fn iter(&self)->std::slice::Iter<'_,Process> {
        SCANS.fetch_add(1,Relaxed);
        self.0.iter()
    }
    fn iter_mut(&mut self)->std::slice::IterMut<'_,Process> {
        SCANS.fetch_add(1,Relaxed);
        self.0.iter_mut()
    }
}
struct App;
impl App {
    fn watch(&self, token:u32)->io::Result<()> { action("watch",token) }
    fn forget(&self, token:u32, dead:bool)->io::Result<()> {
        assert!(!dead);
        action("forget",token)
    }
}
#[derive(Clone, Copy)]
struct Surface { surface:u32 }
#[derive(Clone, Copy)]
struct Dialog { base:u32, overlay:Option<u32> }
struct Attributes { kind:u32 }
const TYPE_BASE_APPLICATION:u32 = 1;
struct Connection { layer:u32, broken:bool }
impl Connection {
    fn broken(&self)->bool { self.broken }
    fn focus(&mut self, on:bool)->io::Result<()> {
        action(if on { "gain" } else { "lose" }, self.layer)
    }
}
struct Window {
    pid:u32, uid:u32, app:Surface, client:u32, connection:Connection, session:u64,
    background:Option<u32>, dialog:Option<Dialog>, dialog_params:Option<Attributes>,
    layout:Option<()>, shown:bool, waiting:bool, announced:bool, returning:bool,
    leaves:bool, concealed:bool,
}
impl Window {
''' + window + r'''
}
fn base(layer:u32, background:Option<u32>)->Window {
    Window { pid:7, uid:42, app:Surface { surface:layer }, client:100+layer,
        connection:Connection { layer, broken:false }, session:11, background,
        dialog:None, dialog_params:None, layout:Some(()), shown:true,
        waiting:true, announced:true, returning:false, leaves:false, concealed:false }
}
fn dialog(layer:u32, parent:u32, floating:bool)->Window {
    let mut w=base(layer,None);
    w.dialog=Some(Dialog { base:parent, overlay:None });
    w.dialog_params=Some(Attributes { kind:if floating {TYPE_BASE_APPLICATION} else {2} });
    w
}
mod scene {
    pub type LayerId=u32;
    pub struct Layer { pub layer:u32, pub hidden:bool }
    pub struct Scene { pub latched:Option<u32>, pub windows:Vec<Layer> }
}
struct Authority(scene::Scene);
impl Authority {
    fn scene(&self)->&scene::Scene { &self.0 }
    fn permits_input(&self, w:&scene::Layer)->bool { !w.hidden }
    fn hide_base(&mut self, app:Surface, _: &mut ())->io::Result<()> {
        action("hide",app.surface)
    }
    fn show_base(&mut self, app:Surface, _: &mut ())->io::Result<()> {
        action("show",app.surface)
    }
    fn focus_app_window(&mut self, app:Surface, send:impl FnOnce()->io::Result<()>)->io::Result<()> {
        action("focus",app.surface)?;
        send()
    }
}
struct Compositor<'a,'b> {
    presented_base:Option<u32>, windows:&'a mut Authority, display:&'b mut (),
}
struct Vacant { token:u32 }
struct Sessions { processes:Processes, windows:Vec<Window>, app:App, vacant:Vec<Vacant> }
impl Sessions {
''' + methods + r'''
}
fn process(pid:u32, token:u32)->Process {
    Process { pid, uid:42, activity_token:Binder::Handle(token), opened:true, see_through:false }
}
fn setup(windows:Vec<Window>)->Sessions {
    let mut s=Sessions { processes:Processes(vec![]), windows:vec![], app:App, vacant:vec![] };
    s.admit(process(8,88)).unwrap();
    s.admit(process(7,10)).unwrap();
    s.windows=windows;
    reset();
    s
}
fn main() {
    let mut display=();
    let mut windows=Authority(scene::Scene { latched:Some(2),
        windows:vec![scene::Layer { layer:2,hidden:false }] });
    let c=&mut Compositor { presented_base:Some(2), windows:&mut windows, display:&mut display };
''' + case + "\n}")


class SwitchCost(unittest.TestCase):
    def test_return_stack(self):
        transfer(r'''
    let mut s=setup(vec![base(1,Some(20)),base(2,None)]);
    s.switch_activity(10,20,BACK,c).unwrap();
    let work=(FRESH.load(Relaxed),FLOATING.load(Relaxed));
    trace(&[("hide",2),("lose",2)]);
    assert_eq!(s.processes[1].activity_token,Binder::Handle(20));
    assert!(s.windows[0].returning && !s.windows[0].shown && s.windows[0].layout.is_none());
    assert_eq!(s.windows[1].background,Some(10));
    let mut s=setup(vec![base(3,None),base(1,Some(21)),base(2,None)]);
    // Wrong parent wins over an inconsistent deeper base.
    assert_eq!(s.switch_activity(10,20,BACK,c).unwrap_err().kind(),PermissionDenied);
    assert!(s.windows[2].announced);
    s.windows[1].background=Some(20);
    s.windows[1].session=99;
    assert_eq!(s.switch_activity(10,20,BACK,c).unwrap_err().kind(),PermissionDenied);
    s.windows[1].session=11;
    s.windows[1].connection.broken=true;
    assert_eq!(s.switch_activity(10,20,BACK,c).unwrap_err().kind(),PermissionDenied);
    s.windows[1].connection.broken=false;
    assert_eq!(s.switch_activity(10,20,BACK,c).unwrap_err().kind(),ResourceBusy);
    assert!(!s.windows[2].announced);
    trace(&[]);
    let mut s=setup(vec![base(1,Some(20))]);
    s.processes[1].opened=false;
    s.switch_activity(10,20,BACK,c).unwrap();
    trace(&[("forget",10)]);
    assert!(s.windows[0].returning && s.processes[1].opened);
    let mut s=setup(vec![]);
    assert_eq!(s.switch_activity(10,20,BACK,c).unwrap_err().kind(),ResourceBusy);
    assert_eq!(s.switch_activity(10,10,BACK,c).unwrap_err().kind(),PermissionDenied);
    assert_eq!(s.switch_activity(10,0,OVER,c).unwrap_err().kind(),PermissionDenied);
    assert_eq!(s.switch_activity(77,20,OVER,c).unwrap_err().kind(),PermissionDenied);
    trace(&[]);
    println!("return fresh allocations and floating predicates {work:?}");
    assert_eq!(work,(0,0));
''')

    def test_dialog_cover(self):
        transfer(r'''
    let mut overlay=dialog(4,2,false);
    overlay.dialog.as_mut().unwrap().overlay=Some(1);
    let mut other=dialog(5,2,false);
    other.uid=99;
    let mut s=setup(vec![base(2,None),dialog(3,2,false),overlay,other]);
    s.switch_activity(10,20,OVER,c).unwrap();
    let predicates=OVERLAYS.load(Relaxed);
    trace(&[("hide",3),("lose",3),("focus",2),("watch",20),("hide",2),("lose",2)]);
    assert_eq!(s.windows[1].background,Some(10));
    assert!(s.windows[2].background.is_none() && s.windows[3].background.is_none());
    let mut s=setup(vec![base(2,None),dialog(3,2,false)]);
    s.windows[1].shown=false;
    s.switch_activity(10,20,Switch::Over {see_through:true},c).unwrap();
    trace(&[("focus",2),("watch",20),("lose",2)]);
    assert!(s.processes[1].see_through);
    let mut s=setup(vec![base(2,None),dialog(3,2,false)]);
    s.windows[0].shown=false;
    s.switch_activity(10,20,OVER,c).unwrap();
    trace(&[("watch",20)]);
    assert!(!s.windows[1].waiting);
    let mut s=setup(vec![base(2,None)]);
    c.windows.0.windows[0].hidden=true;
    assert_eq!(s.switch_activity(10,20,OVER,c).unwrap_err().kind(),ResourceBusy);
    assert!(!s.windows[0].announced);
    trace(&[]);
    c.windows.0.windows[0].hidden=false;
    FAIL.set(("hide",2));
    assert_eq!(s.switch_activity(10,20,OVER,c).unwrap_err().kind(),BrokenPipe);
    trace(&[("watch",20),("hide",2),("forget",20)]);
    assert_eq!(s.processes[1].activity_token,Binder::Handle(10));
    assert_eq!(s.windows[0].background,None);
    reset();
    FAIL.set(("lose",2));
    assert_eq!(s.switch_activity(10,20,OVER,c).unwrap_err().kind(),BrokenPipe);
    trace(&[("watch",20),("hide",2),("lose",2)]);
    assert_eq!(s.processes[1].activity_token,Binder::Handle(20));
    assert_eq!(s.windows[0].background,Some(10));
    println!("cover overlay predicates {predicates}");
    assert!(predicates <= 3, "at most one check for each eligible window");
''')

    def test_floating_owner(self):
        transfer(r'''
    let mut s=setup(vec![base(2,Some(30)),dialog(3,2,true)]);
    assert_eq!(s.admit(process(7,25)).unwrap_err().kind(),AlreadyExists);
    assert_eq!(s.switch_activity(10,88,OVER,c).unwrap_err().kind(),PermissionDenied);
    assert_eq!(s.switch_activity(10,103,OVER,c).unwrap_err().kind(),PermissionDenied);
    s.vacant.push(Vacant {token:55});
    assert_eq!(s.switch_activity(10,55,OVER,c).unwrap_err().kind(),PermissionDenied);
    trace(&[]);
    reset();
    s.switch_activity(10,20,OVER,c).unwrap();
    let over=SCANS.load(Relaxed);
    trace(&[("watch",20),("hide",2),("hide",3),("lose",3)]);
    assert!(s.windows[1].leaves && s.windows[1].dialog.is_none());
    assert_eq!(s.processes[0].activity_token,Binder::Handle(88));
    assert_eq!(s.processes[1].activity_token,Binder::Handle(20));
    let mut s=setup(vec![base(2,Some(20)),dialog(3,2,true)]);
    s.switch_activity(10,20,STAYED,c).unwrap();
    let back=(SCANS.load(Relaxed),FLOATING.load(Relaxed));
    trace(&[("hide",3),("lose",3),("forget",10),("show",2),("gain",2)]);
    assert_eq!(s.processes[1].activity_token,Binder::Handle(20));
    assert_eq!(s.windows[0].background,None);
    let mut s=setup(vec![base(2,Some(20)),dialog(3,2,true)]);
    FAIL.set(("hide",3));
    assert_eq!(s.switch_activity(10,25,OVER,c).unwrap_err().kind(),BrokenPipe);
    trace(&[("watch",25),("hide",2),("hide",3),("forget",25)]);
    assert!(s.windows[1].dialog.is_some() && s.windows[1].background.is_none());
    assert_eq!(s.processes[1].activity_token,Binder::Handle(10));
    reset();
    s.windows[0].connection.broken=true;
    assert_eq!(s.switch_activity(10,20,STAYED,c).unwrap_err().kind(),PermissionDenied);
    trace(&[]);
    println!("process scans over={over} back and floating predicates={back:?}");
    // Forward still checks ownership of next independently of looking up previous.
    assert_eq!((over,back),(2,(1,0)));
''')
