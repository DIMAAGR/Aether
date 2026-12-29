"""AET-250. Verify physical owners without activating the graphics backend."""
import re
import unittest

from .display_scene import DISPLAY
from .selecao import ROOT, pilot


HOST = ROOT / "src/platforms/macos"
SF = DISPLAY / "surface_flinger"
LAYERS = SF / "app_layers"
PANEL = SF / "presentation/panel"


class DisplayOwners(unittest.TestCase):
    def owners(self, folder, **groups):
        self.assertFalse(folder.with_suffix(".rs").exists(), f"unsplit {folder.name}")
        facade = (folder / "mod.rs").read_text()
        for name, symbols in groups.items():
            self.assertEqual(facade.count(f"mod {name};"), 1)
            source = (folder / (name + ".rs")).read_text()
            for symbol in symbols.split():
                signature = rf"\bfn {symbol}\b"
                self.assertRegex(source, signature)
                self.assertNotRegex(facade, signature)
        for file in ("mod", *groups):
            source = (folder / (file + ".rs")).read_text()
            for path in re.findall(r'include(?:_str|_bytes)?!\("([^"]+)"\)', source):
                self.assertTrue((folder / path).is_file(), path)
            for child in re.findall(r"^\s*(?:pub(?:\([^)]*\))? )?mod (\w+);", source, re.M):
                parent = folder if file == "mod" else folder / file
                self.assertEqual(sum(p.is_file() for p in (
                    parent / (child + ".rs"), parent / child / "mod.rs")), 1, child)

    def test_display(self):
        self.owners(DISPLAY, geometry="desktop opening density_dpi",
                    session="connect_vsync revoke alive owns")

    def test_mixing(self):
        self.owners(LAYERS / "mixer", composition="opening_result suspend rest_at",
                    gpu="on_gpu texture")

    def test_window(self):
        self.owners(HOST / "window/state", panels="accept_panel image",
                    presentation="settle signal shown_again")

    def test_hub(self):
        self.owners(HOST / "iosurface_hub", relay="registered relay_loop register",
                    publication="resolve publish parse_tag")

    def test_layers(self):
        self.owners(LAYERS, pixels="sample paint place", cache="latch enqueue displayed",
                    picture="whole compose next_is_picture")

    def test_endpoint(self):
        self.owners(SF, endpoint="answer event_source idle",
                    submission="app_transaction apply_transaction submit",
                    dispatch="event_call dispatch", query="display_query read_creation")
        # Moving submission one level must still reach Android's allocator.
        source = (SF / "submission.rs").read_text()
        prefixes = re.findall(r"((?:super::)+)graphics_allocator::authorized_producer\(", source)
        self.assertEqual(len(prefixes), 4)
        for prefix in prefixes:
            owner = SF / "submission"
            for _ in range(prefix.count("super::")):
                owner = owner.parent
            self.assertEqual(owner, DISPLAY.parent)

    def test_panel(self):
        self.owners(PANEL, visibility="anchor confirm idle_for_switch",
                    overlays="update_overlays update modal_base")

    def test_slot(self):
        source = (PANEL / "overlays.rs").read_text()
        start = source.index("let held =")
        held = source[start:source.index("if let Some((f, file))", start)]
        start = source.index("held.or", start)
        choose = source[start:source.index(" else", start)].strip()
        self.assertEqual(choose.count("Option::is_none"), 1)
        choose = choose.replace("Option::is_none", "|v| { visits += 1; v.is_none() }")
        pilot(r'''
struct Panel{overlays:[Option<(u32,u32)>;6]}
impl Panel{
    fn choose(&self,id:u32)->(Option<usize>,usize){
        let mut visits=0;
''' + held + "let found=" + choose + r''';
        (found,visits)
    }
}
fn main(){
    let mut p=Panel{overlays:[None;6]};
    assert_eq!(p.choose(1),(Some(0),1));
    p.overlays[4]=Some((8,0));
    let with_gap=p.choose(8);
    for i in [0,1,2,3,5]{p.overlays[i]=Some((i as u32,1));}
    assert_eq!(p.choose(9),(None,6));
    let full=p.choose(8);
    p.overlays[2]=None;
    assert_eq!(p.choose(9),(Some(2),3));
    assert_eq!([with_gap,full],[(Some(4),0);2]);
}
''')

    def test_preparation(self):
        # Actual selection and fallback code. Only resources and data ports
        # are synthetic. Count materialisation separately from initial work.
        source = (LAYERS / "picture.rs").read_text()
        start = source.index("    pub(in super::super) fn whole(")
        render = source[start:source.index("    /// Reads a new image", start)]
        render = render.replace("pub(in super::super) ", "").replace(
            'all(target_os = "macos", feature = "zephyr-core")', "all()")
        pilot(r'''
use std::{io,sync::{Arc,atomic::{AtomicUsize,Ordering::Relaxed}},collections::HashMap};
static ITEMS:AtomicUsize=AtomicUsize::new(0);
static ALONE:AtomicUsize=AtomicUsize::new(0);
static ROWS:AtomicUsize=AtomicUsize::new(0);
static SCENES:AtomicUsize=AtomicUsize::new(0);
type LayerId=u32;
const BLACK:u32=0;
struct Drawn{id:u32}
#[derive(Clone)]
struct Image{size:[i32;2],stride:i32,format:i32,buffer:u64,number:i64,
    slot:Option<u32>,file:Arc<u32>,memory:Option<Arc<u32>>}
impl Image{fn rows(&self)->io::Result<Arc<u32>>{
    ROWS.fetch_add(1,Relaxed);Ok(self.file.clone())
}}
enum Whole{Image(Image),Mixed(Image),Scene([i32;2],Vec<u8>)}
struct Layer{shown:Option<(Image,())>}
impl Layer{fn latched(&self)->Option<&Image>{None}}
struct Base{memory:Option<Arc<u32>>}
struct Canvas{pixels:Pixels,reader:Arc<u32>,size:[i32;2]}
struct Pixels([u32;4]);
impl Pixels{
    fn canvas(_: &u32,n:u64)->io::Result<Self>{assert_eq!(n,16384);Ok(Self([0;4]))}
    fn pixels(&mut self)->&mut[u32]{&mut self.0}
}
fn shared_memory(_:u64,_:bool)->io::Result<(u32,Option<u32>)>{Ok((0,33.into()))}
enum Source<'a>{Image{image:&'a Image},Color(u32)}
struct Item<'a>{source:Source<'a>}
impl Item<'_>{fn covers(&self,_:[i32;2])->bool{true}}
fn alone<'a>(items:&[Item<'a>],_:[i32;2])->Option<&'a Image>{
    ALONE.fetch_add(1,Relaxed);
    let Source::Image{image}=items[0].source else{unreachable!()};
    (image.number==1).then_some(image)
}
fn paint(data:&mut[u32],_:[i32;2],stride:i32,_:&Item)->io::Result<()>{
    assert_eq!(stride,4);data[0]=55;Ok(())
}
mod remote{
    use super::*;
    pub fn scene(items:&[Item],_:[i32;2])->Option<Vec<u8>>{
        SCENES.fetch_add(1,Relaxed);
        let Source::Image{image}=items[0].source else{unreachable!()};
        image.slot.map(|_|vec![7,8])
    }
}
mod mixer{pub fn on_gpu(_: &[super::Item])->bool{true}}
struct Mixing(bool);
impl Mixing{
    fn mix(&mut self,_:&[Item],_:[i32;2])->io::Result<Option<u32>>{
        Ok(self.0.then_some(23))
    }
    fn mixed_in_memory(&mut self,_:std::time::Duration){}
}
struct AppLayers{
    in_window:bool,base:Option<Base>,layers:HashMap<u32,Layer>,mixing:Option<Mixing>,
    canvases:Vec<Canvas>,refreshes:usize
}
impl AppLayers{
    fn refresh(&mut self,_:LayerId,_:&[Drawn],image:&Image)->io::Result<()>{
        self.refreshes+=1;
        if image.number<0{return Err(io::ErrorKind::InvalidData.into())}
        Ok(())
    }
    fn items<'a>(_: &'a HashMap<u32,Layer>,_:Option<&'a Base>,_:u32,_:&[Drawn],
                 image:&'a Image,_:fn(&Layer)->Option<&Image>)->Vec<Item<'a>>{
        ITEMS.fetch_add(1,Relaxed);
        vec![Item{source:Source::Image{image}}]
    }
''' + render + r'''
}
fn main(){
    let mut counts=vec![];
    for (n,window,ready,gpu) in [
        (1,true,true,true),(2,true,true,true),(2,true,false,true),
        (2,true,false,false),(3,true,true,false),(2,false,true,true),
        (4,true,true,true),(-1,true,true,true)
    ]{
        let image=Image{size:[1,1],stride:4,format:2,buffer:9,number:n,
                        slot:(n!=3).then_some(9),file:Arc::new(12),memory:None};
        let mut layers=AppLayers{in_window:window,base:Some(Base{memory:None}),
            layers:HashMap::new(),mixing:Some(Mixing(gpu)),canvases:vec![],refreshes:0};
        let result=if n==4{layers.compose(7,&[],&image).map(Whole::Image)}
                   else{layers.whole(7,&[],&image,ready)};
        match result{
            Ok(Whole::Scene(size,data))=>{
                assert!(n==2 && ready && window);assert_eq!(size,[1,1]);assert_eq!(data,[7,8]);
            }
            Ok(v)=>{
                let mixed=n==2 && window && !ready;
                let out=match v{
                    Whole::Image(i)=>{assert!(!mixed && !(window && n==2));i}
                    Whole::Mixed(i)=>{assert!(mixed);i}
                    _=>unreachable!(),
                };
                if n==1{assert!(Arc::ptr_eq(&out.file,&image.file));assert_eq!(out.slot,Some(9))}
                else if gpu{assert_eq!(out.slot,Some(23))}
                else{assert_eq!(out.slot,None);assert_eq!(*out.file,33);
                     assert_eq!(layers.canvases[0].pixels.0[0],55)}
            }
            Err(e)=>{assert_eq!(n,-1);assert_eq!(e.kind(),io::ErrorKind::InvalidData);}
        }
        assert_eq!(ROWS.swap(0,Relaxed),usize::from(!gpu));
        assert_eq!(SCENES.swap(0,Relaxed),usize::from(window && (n==2||n==3)));
        counts.push((layers.refreshes,ITEMS.swap(0,Relaxed),ALONE.swap(0,Relaxed)));
    }
    assert_eq!(counts,[(1,1,1),(1,1,1),(1,1,1),(1,2,1),(1,2,1),(1,1,1),(1,1,1),(1,0,0)]);
}
''')
