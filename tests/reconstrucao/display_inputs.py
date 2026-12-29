"""R250-DI. Exercise actual paint, text and decision code with synthetic inputs."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot
from .switch_cost import method

ANDROID = ROOT / "src/subsystems/android"
DISPLAY = ANDROID / "display"
LAYER_DIR = DISPLAY / "surface_flinger/app_layers"
TYPES = (LAYER_DIR / "mod.rs").read_text()
MATERIAL = TYPES[TYPES.index("enum Source<"):TYPES.index("#[cfg(test)]", TYPES.index("enum Source<"))]
LAYERS = (LAYER_DIR / "pixels.rs").read_text().replace("pub(super) fn ", "fn ")

PIXELS = r'''
use std::io;
const BLACK:u32=0xff000000;
static WORDS:AtomicUsize=AtomicUsize::new(0);
static CALLS:AtomicUsize=AtomicUsize::new(0);
struct Pixels([u32; 24]);
impl Pixels {
    fn source(data:&[u32;24],_:u64)->io::Result<Self>{ Ok(Self(*data)) }
    fn read(&self,at:usize,out:&mut [u32]){
        WORDS.fetch_add(out.len(),Relaxed);
        CALLS.fetch_add(1,Relaxed);
        out.copy_from_slice(&self.0[at..at+out.len()]);
    }
}
struct Image {size:[i32;2],stride:i32,data:[u32;24]}
impl Image {
    fn rows(&self)->io::Result<&[u32;24]>{ Ok(&self.data) }
    fn bytes(&self)->u64{96}
}
fn tile()->Image{
    let mut data=[0xffffffff;24];
    for (i,row) in data.chunks_exact_mut(6).enumerate(){
        row[1]=BLACK | (i as u32)*40;
        row[2]=row[1]+80;
    }
    Image{size:[4,4],stride:6,data}
}
'''


def paint(case):
    pilot(FRESH_COUNTER + PIXELS + MATERIAL + '\n'.join(
        function(LAYERS, name) for name in ("blend", "sample", "paint")) + case)


class DisplayInputs(unittest.TestCase):
    def test_scaled(self):
        paint(r'''
fn main(){
    let image=tile();
    let item=Item{frame:[0.,0.,4.,8.],clip:[0,0,4,8],alpha:1.,opaque:true,
        source:Source::Image{image:&image,crop:[1,0,3,4],rows:None}};
    let mut out=[0;48];
    FRESH.store(0,Relaxed);
    paint(&mut out,[4,8],6,&item).unwrap();
    let count=FRESH.load(Relaxed);
    assert_eq!(CALLS.load(Relaxed),16);
    for (y,base) in [0,10,30,50,70,90,110,120].into_iter().enumerate(){
        for (x,add) in [0,20,60,80].into_iter().enumerate(){
            assert_eq!(out[y*6+x],BLACK+base+add);
        }
        assert_eq!(&out[y*6+4..y*6+6],&[0,0]);
    }
    assert!(count<=3,"fresh={count}");
}
''')

    def test_direct(self):
        paint(r'''
fn main(){
    let image=tile();
    let ranges=[1..3];
    let mut item=Item{frame:[0.,0.,4.,4.],clip:[1,0,3,4],alpha:1.,opaque:true,
        source:Source::Image{image:&image,crop:[0,0,4,4],rows:Some(&ranges)}};
    let mut out=[0;24];
    FRESH.store(0,Relaxed);
    paint(&mut out,[4,4],6,&item).unwrap();
    let image_cost=FRESH.load(Relaxed);
    assert_eq!(WORDS.load(Relaxed),4);
    let mut expected=[0;24];
    for i in [7,8,13,14]{expected[i]=image.data[i]}
    assert_eq!(out,expected);
    item.source=Source::Color(BLACK+80);
    FRESH.store(0,Relaxed);
    paint(&mut out,[4,4],6,&item).unwrap();
    let color_cost=FRESH.load(Relaxed);
    for row in out.chunks_exact(6){ assert_eq!(row,[0,BLACK+80,BLACK+80,0,0,0]); }
    item.alpha=0.5;
    out.fill(BLACK);
    paint(&mut out,[4,4],6,&item).unwrap();
    assert_eq!(out[1],BLACK+40);
    assert_eq!(out[3],BLACK);
    assert_eq!((image_cost,color_cost),(0,0));
}
''')

    def test_picture(self):
        pilot(FRESH_COUNTER + PIXELS + MATERIAL + r'''
type LayerId=u32;
struct Drawn{id:u32}
#[derive(Debug,PartialEq)]
enum Seen{Centered([i32;2]),Elsewhere}
struct Layer{image:Image,crop:[i32;4]}
impl Layer{
    fn latched(&self)->&Image{&self.image}
    fn item<'a>(&self,image:&'a Image,_:&Drawn,_:[i32;2])->Option<Item<'a>>{
        Some(Item{frame:[0.,0.,20.,20.],clip:[0,0,20,20],alpha:1.,opaque:true,
            source:Source::Image{image,crop:self.crop,rows:None}})
    }
}
struct AppLayers {layers:std::collections::BTreeMap<u32,Layer>}
impl AppLayers {
''' + method((LAYER_DIR / "picture.rs").read_text(), "picture") + r'''
}
fn main(){
    let mut layer=Layer{image:tile(),crop:[1,0,3,4]};
    layer.image.data[2]=BLACK;
    layer.image.data[19]=BLACK;
    layer.image.data[20]=BLACK;
    let mut app=AppLayers{layers:[(5,layer)].into()};
    let tree=[Drawn{id:5}];
    assert_eq!(app.picture(5,&tree,[20,20]).unwrap(),Seen::Elsewhere);
    assert_eq!(app.picture(0,&tree,[20,20]).unwrap(),Seen::Centered([20,10]));
    let words=WORDS.load(Relaxed);
    let layer=app.layers.get_mut(&5).unwrap();
    layer.image.data.fill(BLACK);
    assert_eq!(app.picture(0,&tree,[20,20]).unwrap(),Seen::Centered([20,20]));
    for bad in [[-1,0,3,4],[0,0,5,4],[1,0,3,i32::MAX]]{
        app.layers.get_mut(&5).unwrap().crop=bad;
        FRESH.store(0,Relaxed);
        let result=app.picture(0,&tree,[20,20]);
        let cost=FRESH.load(Relaxed);
        assert_eq!(result.unwrap_err().kind(),io::ErrorKind::InvalidData);
        assert_eq!(cost,0);
    }
    assert_eq!(words,8);
}
''')

    def test_text(self):
        text = (DISPLAY / "window_parcels/layout.rs").read_text().replace("pub(super) fn", "fn")
        wire = (ANDROID / "binder/wire.rs").read_text().split("#[cfg(test)]")[0]
        pilot(FRESH_COUNTER + "const TYPE_FD:u32=0; mod wire {\n" + wire + "\n}\nuse wire::Reader;use std::io;\n"
              + function(text,"bad") + function(text,"string8") + r'''
fn main(){
    for name in [None,Some(""),Some("a\0b"),Some("é🌊")]{
        let mut w=wire::Writer::default();
        w.string8(name).i32(11);
        let mut r=Reader::with_objects(&w.bytes,&[]);
        assert_eq!(string8(&mut r).unwrap().as_deref(),name);
        assert_eq!(r.i32().unwrap(),11);
    }
    let mut worst=0;
    for (n,tail,at) in [(-2i32,[0;4],4),(4,[0;4],4),(1,[65,1,0,0],8),(1,[0xff,0,0,0],8)] {
        let buf=[n.to_le_bytes(),tail].concat();
        let mut r=Reader::with_objects(&buf,&[]);
        FRESH.store(0,Relaxed);
        let result=string8(&mut r);
        worst=worst.max(FRESH.load(Relaxed));
        assert_eq!(result.unwrap_err().kind(),io::ErrorKind::InvalidData);
        assert_eq!(r.position(),at);
    }
    assert_eq!(worst,0);
}
''')

    def test_switch(self):
        source = (DISPLAY / "surface_flinger/endpoint.rs").read_text()
        start = source.index("let presented_base = self.offered.filter")
        decision = source[start:source.index("let before = self.offered;", start)]
        pilot(FRESH_COUNTER + r'''
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
static SCENES:AtomicUsize=AtomicUsize::new(0);
struct Queue(bool,bool);
impl Queue {
    fn presented_base(&self)->bool{self.0}
    fn can_switch(&self)->bool{self.presented_base() && self.1}
}
struct Pending(Option<Queue>);
impl Pending{fn get(&self,_:&u32)->Option<&Queue>{LOOKUPS.fetch_add(1,Relaxed);self.0.as_ref()}}
struct Window{layer:u32}
struct Windows{windows:Vec<Window>,modal:bool}
impl Windows {
    fn scene(&self)->&Self{SCENES.fetch_add(1,Relaxed);self}
    fn dialog(&self,_:&Window)->Option<()>{self.modal.then_some(())}
}
struct Panel(bool,bool);
impl Panel{
    fn idle_for_switch(&self)->bool{self.0}
    fn uses_base(&self,_:u32)->bool{self.1}
}
struct Session{
    offered:Option<u32>,preview:Option<((),(),Option<()>)>,pending:Pending,windows:Windows,panel:Panel
}
impl Session{
    fn presented(&self,transition:bool)->Option<u32>{
''' + decision + r'''
        presented_base
    }
}
fn main(){
    let mut excess=0;
    for n in 0..2048{
        let b=|i:u32| n & (1i32<<i) != 0;
        let s=Session{offered:b(0).then_some(7),preview:b(1).then_some(((),(),b(2).then_some(()))),
            pending:Pending(b(3).then_some(Queue(b(4),b(5)))),
            windows:Windows{windows:vec![Window{layer:if b(6){7}else{8}}],modal:b(7)},panel:Panel(b(8),b(9))};
        LOOKUPS.store(0,Relaxed);
        SCENES.store(0,Relaxed);
        let visible=b(0)&&b(1)&&b(2)&&b(3)&&b(4);
        let can=visible&&(!b(10)||(b(5)&&(b(8)||(b(9)&&b(6)&&!b(7)))));
        assert_eq!(s.presented(b(10)),can.then_some(7),"{n}");
        if LOOKUPS.load(Relaxed)>usize::from(b(0)&&b(1)&&b(2))
            || SCENES.load(Relaxed)>usize::from(visible&&b(10)&&b(5)&&!b(8)&&b(9)){excess+=1;}
    }
    assert_eq!(excess,0);
}
''')
