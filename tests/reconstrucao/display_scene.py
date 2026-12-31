"""Scene and Parcel controls with synthetic ownership. No compositor or app."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function
from .constant_modules import pilot


ANDROID = ROOT / "src/subsystems/android"
DISPLAY = ANDROID / "display"


def exercise(case, *, wire=False):
    def setup(directory):
        scene = DISPLAY / "scene"
        target = directory / "scene"
        target.mkdir()
        source = (scene / "mod.rs").read_text().split("#[cfg(test)]")[0]
        order = "PartialOrd, Ord)]\npub(super) struct LayerId"
        assert source.count(order) == 1
        source = source.replace(order, "PartialOrd)]\npub(super) struct LayerId")
        for name in ("geometry.rs", "channels.rs", "transaction.rs", "layers.rs"):
            (target / name).write_text((scene / name).read_text())
        producer = (scene / "producer.rs").read_text()
        submit = "pub(in super::super) fn may_submit(&self, id: LayerId, uid: u32, pid: u32) -> bool {"
        assert producer.count(submit) == 1
        producer = producer.replace(submit, submit + "\nSUBMITS.fetch_add(1, Relaxed);")
        (target / "producer.rs").write_text(producer)
        source += SCENE
        (target / "mod.rs").write_text(source + ("" if wire else case))
        if wire:
            raw = (ANDROID / "binder/wire.rs").read_text().split("#[cfg(test)]")[0]
            marker = "pub(crate) fn null_binder(&mut self) {"
            assert raw.count(marker) == 1
            raw = raw.replace(marker, marker + "\ncrate::NULLS.fetch_add(1,crate::Relaxed);")
            (directory / "wire.rs").write_text(raw)
            wire_dir = DISPLAY / "scene_wire"
            output = directory / "scene_wire"
            output.mkdir()
            for name in ("transaction.rs", "display.rs", "values.rs", "layer.rs", "window.rs"):
                (output / name).write_text((wire_dir / name).read_text())
            body = (DISPLAY / "scene_wire.rs").read_text().split("#[cfg(test)]\nmod tests")[0]
            body = body.replace("pub(super) mod app_layers;", "").replace("pub(super) mod drawing;", "")
            body = body[:body.index("#[test]")] + body[body.index("pub(super) struct Completion"):]
            (output / "mod.rs").write_text(body + case)

    source = FRESH_COUNTER + r'''
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct DisplayConfiguration {width:u32,height:u32}
const SCREEN:DisplayConfiguration=DisplayConfiguration{width:640,height:480};
static NULLS:AtomicUsize=AtomicUsize::new(0);
mod scene;
mod compatibility {pub const SCALES:[(i64,f32);1]=[(1,0.5)];}
mod window_authority {pub const AUTHORITY:u32=90;}
mod android {
    pub mod visual_fixture {
        pub enum VisualFixture {Input}
        impl VisualFixture {pub fn package(self)->&'static str {"org.synthetic"}}
    }
    pub mod admission {
        pub struct AdmittedApp;
        impl AdmittedApp {pub fn visual_package(_:&str)->bool{false}}
    }
}
'''
    if wire:
        source += r'''
const TYPE_FD:u32=0;
pub mod wire;
mod subsystems {pub mod android {pub mod binder {
    pub use crate::wire;
    pub struct Parcel;
    impl Parcel {pub fn new(_:Vec<u8>,_:Vec<u64>)->Self {Self}}
}}}
mod window_focus {pub struct Focus {pub token:Option<u32>,pub name:String,pub timestamp:i64}}
mod surface_flinger {pub const DISPLAY_TOKEN:u64=120;}
mod scene_wire;
fn main(){scene_wire::run()}
'''
    else:
        source += "fn main(){scene::run()}\n"
    pilot(source, setup)


SCENE = r'''
use crate::{FRESH,Relaxed,AtomicUsize,SCREEN};
static COMPS:AtomicUsize=AtomicUsize::new(0);
static SUBMITS:AtomicUsize=AtomicUsize::new(0);
impl Ord for LayerId {
    fn cmp(&self,other:&Self)->std::cmp::Ordering {
        COMPS.fetch_add(1,Relaxed);
        self.0.cmp(&other.0)
    }
}
fn add(scene:&mut Scene,parent:Option<LayerId>,flags:u32)->LayerId {
    scene.create(11,Creation{parent,flags,name:"synthetic".into(),
        metadata:BTreeMap::from([(1,20u32.to_le_bytes().to_vec()),(6,11u32.to_le_bytes().to_vec())])
    }).unwrap()
}
fn window(layer:LayerId,base:LayerId,crop:LayerId)->InputWindow {
    let panel=layer!=base;
    let channel=Channel{
        flags:0,extent:[640,480],panel,
        dialog:panel.then_some(Dialog{
            base,origin:[0;2],frame_origin:[0;2],dim:0.,managed_pose:None,overlay:None,
        }),home_application:false,managed_popup:None,
        package:"org.synthetic".into(),occlusion:0,handles:[0;3],application:"app".into(),crop,
    };
    InputWindow{inverse_scale:1.,layer,can_occlude:false,hidden:false,alpha:1.,region:[0,0,640,480],
        sink:InputSink{uid:20,endpoint:Endpoint::Channel(channel),name:"window".into(),pid:11,config:0,scale:1.}}
}
pub(super) fn consumer()->InputWindow {
    let mut scene=Scene::default();
    let id=add(&mut scene,None,CONTAINER);
    let mut value=window(id,id,id);
    value.sink.endpoint=Endpoint::Consumer;
    value
}
'''


class DisplayScene(unittest.TestCase):
    def test_dialog(self):
        exercise(r'''
pub fn run(){
    let mut s=Scene::default();
    let root=add(&mut s,None,CONTAINER);
    let base=add(&mut s,Some(root),BUFFER_STATE);
    let main=window(base,base,root);
    let ids:Vec<_>=(0..6).map(|_|add(&mut s,Some(root),BUFFER_STATE)).collect();
    let mut all:Vec<_>=ids.iter().map(|&id|window(id,base,root)).collect();
    all[0].hidden=true;
    all[1].alpha=0.;
    let Endpoint::Channel(c)=&mut all[2].sink.endpoint else {panic!()};
    c.dialog.as_mut().unwrap().overlay=Some([0,1]);
    all.push(main.clone());
    s.windows=all.into();
    assert!(s.dialog(&main).is_none());
    s.latched=Some(base);
    SUBMITS.store(0,Relaxed);
    FRESH.store(0,Relaxed);
    let first=s.dialog(&main).unwrap().0.layer;
    let budget=(FRESH.load(Relaxed),SUBMITS.load(Relaxed));
    assert_eq!(first,ids[3]);
    let stack=|s:&Scene|s.dialogs(&main).iter().map(|(w,_)|w.layer).collect::<Vec<_>>();
    assert_eq!(stack(&s),ids[3..]);
    std::sync::Arc::make_mut(&mut s.windows)[4].sink.pid=12;
    assert_eq!(stack(&s),[ids[3]]);
    std::sync::Arc::make_mut(&mut s.windows)[3].hidden=true;
    assert!(s.dialog(&main).is_none());
    std::sync::Arc::make_mut(&mut s.windows)[4].alpha=0.;
    assert_eq!(s.dialog(&main).unwrap().0.layer,ids[5]);
    s.retire_producer(ids[5]);
    assert!(s.dialog(&main).is_none());
    assert!(stack(&s).is_empty());
    assert_eq!(budget,(0,2));
}
''')

    def test_window_paths(self):
        exercise(r'''
pub fn run(){
    let mut s=Scene::default();
    let mut ids=Vec::new();
    for i in 0..32 {
        let root=add(&mut s,None,CONTAINER);
        let base=add(&mut s,Some(root),BUFFER_STATE);
        let p=&mut s.layers.get_mut(&root).unwrap().placement;
        p.layer_stack=0;
        p.attached_to_display=true;
        p.z=i;
        s.layers.get_mut(&base).unwrap().placement.sink=Some(window(base,base,root).sink);
        ids.push((root,base));
    }
    let changes=BTreeMap::new();
    FRESH.store(0,Relaxed);
    let shown=s.input_windows(&changes,SCREEN).unwrap();
    let visible=FRESH.load(Relaxed);
    assert_eq!(shown.len(),32);
    FRESH.store(0,Relaxed);
    let copy=shown[0].sink.clone();
    let per_sink=FRESH.load(Relaxed);
    std::hint::black_box(copy);
    for (w,&(_,base)) in shown.iter().zip(ids.iter().rev()) {assert_eq!(w.layer,base);}
    for &(root,_) in &ids {s.layers.get_mut(&root).unwrap().placement.attached_to_display=false;}
    FRESH.store(0,Relaxed);
    assert!(s.input_windows(&changes,SCREEN).unwrap().is_empty());
    let detached=FRESH.load(Relaxed);
    let (root,base)=ids[31];
    s.layers.get_mut(&ids[0].0).unwrap().placement.attached_to_display=true;
    s.layers.get_mut(&root).unwrap().placement.attached_to_display=true;
    let mixed=s.input_windows(&changes,SCREEN).unwrap();
    assert_eq!(mixed.len(),2);
    assert_eq!((mixed[0].layer,mixed[1].layer),(base,ids[0].1));
    s.layers.get_mut(&base).unwrap().placement.sink=Some(window(base,base,ids[0].0).sink);
    assert!(matches!(s.input_windows(&changes,SCREEN),Err(Error::Owner)));
    println!("window paths visible={visible} detached={detached} per_sink={per_sink}");
    assert!(detached<=1 && visible<=per_sink*ids.len()+3);
}
''')

    def test_windows(self):
        exercise(r'''
pub fn run(){
    let mut s=Scene::default();
    for _ in 0..128 {add(&mut s,None,CONTAINER);}
    let changes=BTreeMap::new();
    COMPS.store(0,Relaxed);
    assert!(s.input_windows(&changes,SCREEN).unwrap().is_empty());
    let count=COMPS.load(Relaxed);
    let root=add(&mut s,None,CONTAINER);
    let base=add(&mut s,Some(root),BUFFER_STATE);
    let w=window(base,base,root);
    s.apply(11,vec![
        (root,Update{layer_stack:Some(0),..Update::default()}),
        (base,Update{sink:Some(w.sink.clone()),..Update::default()}),
    ],SCREEN).unwrap();
    s.latch(base,SCREEN).unwrap();
    assert_eq!(s.windows[0].region,[0,0,640,480]);
    s.apply(11,vec![(root,Update{hidden:Some(true),..Update::default()})],SCREEN).unwrap();
    assert!(s.windows[0].hidden);
    let before=s.windows.clone();
    let mut bad=w.sink;
    bad.pid=77;
    assert_eq!(s.apply(11,vec![
        (root,Update{hidden:Some(false),..Update::default()}),
        (base,Update{sink:Some(bad),..Update::default()}),
    ],SCREEN),Err(Error::Owner));
    assert_eq!(s.apply(11,vec![(root,Update{parent:Some(Some(base)),..Update::default()})],SCREEN),Err(Error::Invalid));
    assert!(s.layers[&root].placement.hidden);
    assert!(std::sync::Arc::ptr_eq(&s.windows,&before));
    assert_eq!(s.latched,Some(base));
    assert_eq!(count,0);
}
''')

    def test_merged(self):
        exercise(r'''
pub fn run(){
    use crate::{FRESH,Relaxed,SCREEN};
    let mut w=Writer::default();
    w.i32(44);
    w.bytes.extend([0u8;40]);
    w.i32(0).i32(0).i32(0);
    w.null_binder();
    w.i32(0).i32(0).i64(0).i32(1).i32(0).i32(0).i32(0).i64(99);
    let count_at=w.bytes.len();
    let mut decode=|n:i32,tail:&[u8],expected:Option<usize>| {
        w.bytes.truncate(count_at);
        w.i32(n);
        w.bytes.extend_from_slice(tail);
        let mut reader=Reader::new(&w.bytes);
        FRESH.store(0,Relaxed);
        let result=transaction(&mut reader,SCREEN,false,false);
        let cost=FRESH.load(Relaxed);
        if let Some(consumed)=expected {
            assert_eq!(result.err().unwrap().kind(),ErrorKind::InvalidData);
            assert_eq!(reader.position() as usize,count_at+4+consumed);
        } else {
            let tx=result.unwrap();
            assert!(reader.is_empty() && tx.layers.is_empty() && tx.focus.is_none() && tx.completion.is_none());
        }
        cost
    };
    assert_eq!(decode(0,&[],None),0);
    let many=decode(2048,&[0xaa;16384],None);
    decode(-1,&[],Some(0));
    decode(i32::MAX,&[0;8],Some(0));
    for len in 0..24{
        let taken=if len<12 {0} else {len/8*8};
        decode(3,&vec![1;len],Some(taken));
    }
    decode(2,&[0;20],Some(16));
    assert_eq!(many,0);
}
''', wire=True)

    def test_null(self):
        exercise(r'''
pub fn run(){
    use crate::{NULLS,Relaxed};
    let mut w=Writer::default();
    w.i32(17);
    NULLS.store(0,Relaxed);
    w.null_binder();
    let mut expected=17i32.to_le_bytes().to_vec();
    expected.extend_from_slice(&0x73622a85i32.to_le_bytes());
    expected.extend([0;24]);
    assert_eq!(w.bytes,expected);
    let mut r=Reader::new(&w.bytes[4..]);
    assert_eq!(r.nullable_local_binder().unwrap(),None);
    assert!(r.is_empty());
    assert_eq!(NULLS.load(Relaxed),1);
}
''', wire=True)

    def test_null_routes(self):
        exercise(r'''
pub fn run(){
    use crate::{NULLS,Relaxed};
    NULLS.store(0,Relaxed);
    Focus{token:None,name:String::new(),timestamp:17}.parcel();
    assert_eq!(NULLS.load(Relaxed),1);
    Focus{token:Some(7),name:String::new(),timestamp:19}.parcel();
    assert_eq!(NULLS.load(Relaxed),1);
    let mut w=Writer::default();
    let mut offsets=Vec::new();
    NULLS.store(0,Relaxed);
    write_window(&mut w,&mut offsets,&crate::scene::consumer());
    assert_eq!(NULLS.load(Relaxed),5);
    assert!(offsets.is_empty());
    let mut null=0x73622a85i32.to_le_bytes().to_vec();
    null.extend([0;24]);
    assert_eq!(w.bytes.windows(28).filter(|s| *s==null.as_slice()).count(),5);
}
''', wire=True)
        root = DISPLAY / "scene_wire"
        window = (root / "window.rs").read_text()
        self.assertIn("#[cfg(test)]\npub(super) fn null_binder(", window)
        self.assertNotIn("null_binder(w)", window.split("fn write_window(", 1)[1])
        self.assertIn("None => w.null_binder()", (root / "transaction.rs").read_text())
