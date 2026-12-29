"""Run Metal's CPU-side boundaries only. No device, window or framework."""
import unittest

from .selecao import ROOT, function, pilot

METAL = ROOT / "src/platforms/macos/metal"
CORE = (METAL / "mod.rs").read_text()


def between(source, start, stop):
    left = source.index(start)
    return source[left:source.index(stop, left)]


class MetalHost(unittest.TestCase):
    def test_view_layout(self):
        screen = (METAL / "screen.rs").read_text()
        prefix = between(screen, "        let invalid =", "        let options =")
        helper = ""
        if "fn validate_size(" in CORE:
            helper = between(CORE, "    fn validate_size(", "    fn make(")
        pilot(r"""
use std::{cell::Cell, io::{self, ErrorKind::*}};
struct File(u64, Cell<usize>);
impl File {
    fn metadata(&self) -> io::Result<&Self> {
        self.1.set(self.1.get()+1);
        if self.0 == 0 { Err(PermissionDenied.into()) } else { Ok(self) }
    }
    fn len(&self) -> u64 { self.0 }
}
struct Capabilities { max_side: usize }
struct Gpu { capabilities: Capabilities }
""" + between(screen, "const PAGE:", "impl Gpu") + "impl Gpu {\n" + helper + r"""
    fn view(&self, memory: &File, [width,height]: [usize; 2]) -> io::Result<(usize, usize)> {
""" + prefix + r"""
        Ok((row, bytes))
    }
}
fn main() {
    for side in [16384,32768] {
        let gpu = Gpu { capabilities: Capabilities { max_side: side } };
        let check = |size, len, expected, calls| {
            let file = File(len, Cell::new(0));
            let result = gpu.view(&file, size).map_err(|e| e.kind());
            assert_eq!(result,expected,"{size:?}");
            assert_eq!(file.1.get(),calls,"{size:?}");
        };
        for (size,row,len) in [([1,1],16,16384),([5,513],32,32768),
                               ([side,side],side*4,side*side*4)] {
            check(size,len as u64,Ok((row,len)),1);
            check(size,len as u64-1,Err(InvalidInput),1);
            check(size,0,Err(PermissionDenied),1);
        }
        for size in [[0,1],[1,0],[usize::MAX,1],[1<<62,1],[side+1,1],[1,side+1]] {
            check(size,u64::MAX,Err(InvalidInput),0);
            check(size,0,Err(InvalidInput),0);
        }
    }
}
""")

    def test_slot_addresses(self):
        # Keep both loops, including the unsafe writes. Replace only the native
        # encoder setup between them and omit the post-encoding submission.
        types = between(CORE, "#[repr(C)]", "/// The memory of all textures")
        types += between(CORE, "/// A picture in GPU", "/// What was on the target")
        write = between(CORE, "        if rects.len() > RECORDS", "        autoreleasepool(")
        emit = between(CORE, "            let mut last =", "            encoder.endEncoding();")
        pilot(r"""
#![allow(non_snake_case)]
use std::{cell::{Cell,RefCell,UnsafeCell},io::{self,ErrorKind::*},rc::Rc,ptr::NonNull};
""" + between(CORE, "const RECORDS:", "const FORMAT:") + types + r"""
struct Budget;
struct Resource {
    size: [usize; 2], bottom_up: bool, budget: Rc<Budget>, texture: Id,
}
struct Id(u64);
impl Id { fn gpuResourceID(&self) -> u64 { self.0 } }
struct Target<'a> { size:[usize;2], own:Option<&'a Texture>, bottom_up:bool }
struct Buffer {
    data: UnsafeCell<[Record; RECORDS]>,
    cpu: Cell<usize>, gpu: Cell<usize>,
}
impl Buffer {
    fn contents(&self) -> NonNull<()> {
        self.cpu.set(self.cpu.get()+1);
        NonNull::new(self.data.get().cast()).unwrap()
    }
    fn gpuAddress(&self)->u64 { self.gpu.set(self.gpu.get()+1); 1024 }
}
#[derive(Default)]
struct Calls {
    addresses: RefCell<Vec<u64>>, textures: RefCell<Vec<u64>>,
    pipes: RefCell<Vec<u8>>, draws: Cell<usize>,
}
enum MTLPrimitiveType { TriangleStrip }
impl Calls {
    fn setRenderPipelineState(&self,p:&u8) { self.pipes.borrow_mut().push(*p) }
    unsafe fn setAddress_atIndex(&self,a:u64,i:usize) {
        assert_eq!(i,0); self.addresses.borrow_mut().push(a)
    }
    unsafe fn setTexture_atIndex(&self,t:u64,i:usize) {
        assert_eq!(i,0); self.textures.borrow_mut().push(t)
    }
    unsafe fn drawPrimitives_vertexStart_vertexCount(&self,_:MTLPrimitiveType,s:usize,n:usize) {
        assert_eq!((s,n),(0,4)); self.draws.set(self.draws.get()+1)
    }
}
struct Done;
impl Done { fn signaledValue(&self)->u64 { 0 } }
struct Slot { ticket:u64,records:Buffer,held:Vec<Texture>,arguments:Calls }
struct Gpu { budget:Rc<Budget>,slots:[Slot;1],done:Done,pipelines:[u8;2] }
""" + function(CORE, "record") + "impl Gpu {\n" + between(
            CORE, "    fn owns(", "    /// Whether the GPU is done") + r"""
    fn check(&mut self, target:Target<'_>, rects:&[Rect<'_>]) -> io::Result<()> {
""" + write + "        let encoder = &slot.arguments;\n" + emit + r"""
        Ok(())
    }
}
fn main() {
    let budget = Rc::new(Budget);
    let tex = |id,budget| Texture(Rc::new(Resource {
        size:[8;2],bottom_up:false,budget,texture:Id(id)
    }));
    let a = tex(7,budget.clone());
    let b = tex(9,budget.clone());
    let other = tex(11,Rc::new(Budget));
    let dest = tex(13,budget.clone());
    let target = || Target { size:[8;2],own:Some(&dest),bottom_up:false };
    let mut gpu = Gpu { budget, slots:[Slot {
        ticket:0, records:Buffer {data:UnsafeCell::new([Record {
            area:[0.;4], from:[0.;4], inside:[0.;4], color:[0.;4], opaque:0., _end:[0.;3]
        };RECORDS]),
            cpu:Cell::new(0),gpu:Cell::new(0)},
        held:Vec::new(), arguments:Calls::default()
    }], done:Done, pipelines:[0,1] };
    let all = [0.,0.,8.,8.];
    let color = Rect {frame:all,clip:all,alpha:1.,source:Source::Color([0.5;4])};
    let image = |texture| Rect {source: Source::Texture {texture,crop:all,opaque:false},..color};
    let hidden = Rect {alpha:0.,..image(&b)};
    let held = |g:&Gpu| g.slots[0].held.iter().map(|t| t.0.texture.0).collect::<Vec<_>>();
    let counts = |g:&Gpu| {
        let s=&g.slots[0]; (s.records.cpu.get(),s.records.gpu.get(),s.arguments.draws.get())
    };
    gpu.check(target(),&[]).unwrap();
    gpu.check(target(),&[hidden]).unwrap();
    assert_eq!(held(&gpu),[13,9]);
    let bad = |g:&mut Gpu,rects:&[Rect<'_>]| g.check(target(),rects).unwrap_err().kind();
    gpu.slots[0].ticket=1;
    assert_eq!(bad(&mut gpu,&[color;RECORDS+1]),InvalidInput);
    assert_eq!(bad(&mut gpu,&[image(&other)]),WouldBlock);
    gpu.slots[0].ticket=0;
    for t in [&other,&dest] {
        assert_eq!(bad(&mut gpu,&[Rect {alpha:0.,..image(t)}]),InvalidInput);
    }
    assert_eq!(counts(&gpu),(0,0,0));
    assert_eq!(bad(&mut gpu,&[color,Rect {alpha:f32::NAN,..color}]),InvalidInput);
    assert_eq!(counts(&gpu),(1,0,0));
    assert_eq!(held(&gpu),[13,9]);
    gpu.check(target(),&[color]).unwrap();
    assert_eq!(counts(&gpu),(2,1,1));
    gpu.check(target(),&[image(&a),hidden,color,image(&b),image(&a)]).unwrap();
    assert_eq!(held(&gpu),[13,7,9,9,7]);
    let s=&gpu.slots[0];
    assert_eq!(*s.arguments.textures.borrow(),[7,9,7]);
    assert_eq!(*s.arguments.pipes.borrow(),[0,1,0,1]);
    assert_eq!(*s.arguments.addresses.borrow(),[1024,1024,1104,1184,1264]);
    // No active writer. Zero-initialized slots expose missed writes safely.
    for (i,c) in [1.,0.5,1.,1.].into_iter().enumerate() {
        assert_eq!(unsafe { (*s.records.data.get())[i] }.color,[c;4]);
    }
    assert_eq!(counts(&gpu),(3,2,5));
    gpu.check(target(),&[color;RECORDS]).unwrap();
    assert_eq!(counts(&gpu),(4,3,5+RECORDS));
    assert_eq!(gpu.slots[0].arguments.addresses.borrow().last(),Some(&(1024+255*80)));
}
""")
