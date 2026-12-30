"""Isolated geometry and relayout decisions. No Binder, app or compositor."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function
from .constant_modules import pilot
from .switch_cost import method


DISPLAY = ROOT / "src/subsystems/android/display"
SESSION = "\n".join((DISPLAY / "window_session" / name).read_text().replace("pub(super) fn", "fn")
                    for name in ("protocol.rs", "layout.rs", "removal.rs"))
PARCELS = "\n".join((DISPLAY / "window_parcels" / name).read_text()
                    for name in ("mod.rs", "layout.rs"))
RELAYOUT = method(SESSION, "relayout")


COMMON = r'''
#[derive(Clone,Copy,Debug,Default,PartialEq)]
struct Rect {left:i32,top:i32,right:i32,bottom:i32}
#[derive(Clone,Copy)]
struct DisplayConfiguration {width:u32,height:u32}
const SCREEN:DisplayConfiguration=DisplayConfiguration{width:640,height:480};
mod scene {
    pub type LayerId=u32;
    pub struct Dialog {
        pub base:LayerId,pub origin:[i32;2],pub frame_origin:[i32;2],
        pub dim:f32,pub managed_pose:Option<()>,pub overlay:Option<[i32;2]>,
    }
}
#[derive(Default)]
struct LayoutParams {
    width:i32,height:i32,x:i32,y:i32,kind:i32,flags:i32,gravity:i32,
    horizontal_margin:f32,vertical_margin:f32,format:i32,alpha:f32,dim_amount:f32,
    input_features:i32,blur_behind_radius:i32,surface_insets:Rect,
}
''' + function(SESSION, "whole")


def geometry(case):
    text = (DISPLAY / "window_session/dialog.rs").read_text()
    scene = (DISPLAY / "scene/geometry.rs").read_text().replace(
        "pub(in super::super) fn", "pub(crate) fn").replace("super::super::", "super::")
    text = text.replace("fn is_inert_app(attrs: &LayoutParams) -> bool {",
                        "fn is_inert_app(attrs: &LayoutParams) -> bool { super::INERT_CALLS.fetch_add(1,super::Relaxed);")
    base = COMMON.replace("mod scene {", """mod scene {
        use super::DisplayConfiguration;
        """ + function(scene, "app_extent").replace("super::DisplayConfiguration", "DisplayConfiguration")
        + function(scene, "compat_factor"))
    source = FRESH_COUNTER + base + r'''
const TYPE_BASE_APPLICATION:i32=1;
const FLAG_HARDWARE_ACCELERATED:i32=0x01000000;
const TRANSLUCENT:i32=-3;
static INERT_CALLS:AtomicUsize=AtomicUsize::new(0);
mod compatibility {pub const SCALES:[(i64,f32);1]=[(0,0.5)];}
mod window_parcels {use super::Rect;
''' + function(PARCELS, "scaled") + "}\n"
    text = text.replace("use super::super::window_parcels::scaled;", "use crate::window_parcels::scaled;")
    pilot(source + "mod dialog {\n" + text + "\nuse super::{SCREEN,INERT_CALLS,Relaxed};\n" +
          case + "\n}\nfn main(){dialog::run()}\n")


class WindowSession(unittest.TestCase):
    def test_overlay(self):
        geometry(r'''
pub fn run(){
    let parent=super::whole([640,480]);
    let mut a=LayoutParams{kind:1002,width:32,height:20,gravity:0x33,..Default::default()};
    let project=|a:&LayoutParams|overlay_geometry(a,SCREEN,1.,parent,None);
    a.x=i32::MAX;
    assert_eq!(project(&a).unwrap().frame.left,608);
    a.x=i32::MIN;
    assert_eq!(project(&a).unwrap().frame.left,0);
    a.flags=FLAG_LAYOUT_NO_LIMITS;
    a.x=16384;
    assert_eq!(project(&a).unwrap().frame.right,16416);
    a.x=-16384;
    assert_eq!(project(&a).unwrap().frame.left,-16384);
    a.x=-16385;
    assert!(project(&a).is_none());
    a.x=i32::MAX;
    assert!(project(&a).is_none());
    a.x=0;
    a.y=i32::MAX;
    assert!(menu_geometry(&a,SCREEN,1.,parent,None).is_none());
}
''')

    def test_gravity(self):
        geometry(r'''
pub fn run(){
    let at=|bits,offset,margin,free|gravity_axis(bits,640,32,None,offset,margin,1.,free);
    for bits in [0,1,3,5] {
        assert_eq!(at(bits,10000,0.,false),Some(if bits==5{(0,32)}else{(608,640)}));
        assert_eq!(at(bits,-10000,0.,false),Some(if bits==5{(608,640)}else{(0,32)}));
    }
    assert_eq!(at(3,16352,0.,true),Some((16352,16384)));
    assert_eq!(at(3,16353,0.,true),None);
    assert_eq!(at(7,1,0.,false),Some((0,640)));
    assert_eq!(at(3,i32::MAX,0.,false),Some((608,640)));
    assert_eq!(at(1,0,f32::NAN,false),None);
    assert_eq!(at(1,i32::MAX,0.,false),None);
    assert_eq!(at(0,i32::MAX,0.,false),None);
    assert_eq!(at(5,i32::MIN,0.,false),None);
    assert_eq!(at(1,0,4000000.,false),None);
    let mut a=LayoutParams{kind:1,width:32,height:20,gravity:0x11,alpha:1.,..Default::default()};
    assert_eq!(activity_geometry(&a,SCREEN,1.,None,None).unwrap().frame.left,304);
    a.x=i32::MAX;
    assert!(activity_geometry(&a,SCREEN,1.,None,None).is_none());
}
''')

    def test_surface(self):
        declaration = PARCELS[PARCELS.index("struct SurfaceControl {"):PARCELS.index("\n}", PARCELS.index("struct SurfaceControl {"))+2]
        construct = RELAYOUT[RELAYOUT.index("let surface = "):RELAYOUT.index("// Keep the window's merged")]
        projection = next(l for l in RELAYOUT.splitlines() if l.strip().startswith("surface:"))
        pilot(FRESH_COUNTER + declaration + r'''
struct Window {composer:u64,app:App,title:String,format:i32}
struct App {surface:Layer}
struct Layer;
static QUERIES:AtomicUsize=AtomicUsize::new(0);
impl Layer {
    fn binder(&self)->u64{QUERIES.fetch_add(1,Relaxed);0x100000001}
    fn sequence(&self)->i32{QUERIES.fetch_add(1,Relaxed);1}
}
struct Reply<'a> {surface:Option<&'a SurfaceControl>}
fn main(){
    let window=Window{composer:9,app:App{surface:Layer},title:"β".into(),format:-3};
    for export in [true,false]{
        QUERIES.store(0,Relaxed); FRESH.store(0,Relaxed);
''' + construct + "let reply=Reply{\n" + projection + r'''
        };
        let cost=(FRESH.load(Relaxed),QUERIES.load(Relaxed));
        if export {
            let s=reply.surface.unwrap();
            assert_eq!((s.client,s.layer,s.layer_id,s.name.as_str(),s.format),(9,0x100000001,1,"β",-3));
            assert_eq!((s.transform_hint,s.width,s.height),(0,0,0));
            assert_eq!(cost.1,2);
        } else {
            assert!(reply.surface.is_none());
            assert_eq!(cost,(0,0));
        }
    }
}
''')

    def test_menu(self):
        start = RELAYOUT.index("let window = &self.windows[index];")
        end = RELAYOUT.index("let window = &mut self.windows[index];", start)
        body = RELAYOUT[start:end]
        owner = method(SESSION, "menu_owner", "OWNERS")
        pilot(FRESH_COUNTER + function(SESSION, "whole") + r'''
#[derive(Clone,Copy,Debug,PartialEq)]
struct Rect {left:i32,top:i32,right:i32,bottom:i32}
#[derive(Clone,Copy)] struct WindowLayout {frame:Rect,extent:[i32;2]}
#[derive(PartialEq)] enum Binder {Handle(u32)}
struct Params {token:Binder}
#[derive(Clone,Copy)] struct Dialog {base:u32}
struct App {surface:u32}
struct Window {
    dialog_params:Option<Params>,client:u32,app:App,session:u64,uid:u32,pid:u32,
    layout:Option<WindowLayout>,shown:bool,background:Option<u32>,dialog:Option<Dialog>,popup:bool,
}
static POPUPS:AtomicUsize=AtomicUsize::new(0);
static OWNERS:AtomicUsize=AtomicUsize::new(0);
impl Window {
    fn is_popup(&self)->bool{POPUPS.fetch_add(1,Relaxed);self.popup}
    fn is_subwindow_overlay(&self)->bool{false}
    fn is_floating_activity(&self)->bool{false}
    fn dialog_parent_frame(&self)->Option<Rect>{Some(self.layout?.frame)}
}
struct Process {uid:u32,pid:u32}
impl Process {fn extent(&self,_:u32)->Option<[i32;2]>{Some([640,480])}}
const EX_ILLEGAL_STATE:i32=-5;
fn refused(_:i32,msg:&'static str)->&'static str{msg}
struct Session {windows:Vec<Window>,processes:Vec<Process>}
impl Session {
''' + owner + r'''
    fn select(&self,index:usize)->Result<(Option<Rect>,bool),&'static str>{
        let screen=0;
''' + body + r'''
        Ok((parent_frame,nested))
    }
}
fn main(){
    let mut s=Session{processes:vec![Process{uid:2,pid:3}],windows:(0..8).map(|n|Window{
        app:App{surface:n},session:1,uid:2,pid:3,client:n+10,
        layout:Some(WindowLayout{frame:whole([100+n as i32,80]),extent:[100,80]}),
        dialog:(n>0).then_some(Dialog{base:0}),dialog_params:Some(Params{token:Binder::Handle(16)}),
        shown:true,popup:n==7,background:None,
    }).collect()};
    assert_eq!(s.select(7),Ok((Some(whole([106,80])),true)));
    let cost=(POPUPS.load(Relaxed),OWNERS.load(Relaxed));
    s.windows[6].layout=None;
    assert_eq!(s.select(7),Err("menu without its dialog"));
    s.windows[7].popup=false;
    assert_eq!(s.select(7),Ok((Some(whole([100,80])),false)));
    s.windows[0].layout=None;
    assert_eq!(s.select(7),Err("inactive parent layout"));
    assert_eq!(cost,(1,1));
}
''')

    def test_dialog(self):
        geometry(r'''
pub fn run(){
    for (kind,flags,gravity,inert) in [(2,INERT,0x33,true),(2,0,CENTER,false),(1002,0,0x33,false)] {
        let a=LayoutParams{kind,flags,width:32,height:20,gravity,alpha:1.,..Default::default()};
        INERT_CALLS.store(0,Relaxed);
        let g=geometry(&a,SCREEN,1.,None,Some([32,20])).unwrap();
        assert_eq!(g.overlay,inert.then_some([32,20]));
        assert_eq!(g.frame.left,if kind==2&&!inert{304}else{0});
        assert_eq!(g.buffer_size,[32,20]);
        assert_eq!(INERT_CALLS.load(Relaxed),1);
    }
}
''')
