"""R250-DT: isolated production methods with private transport and counters."""
import os
from pathlib import Path
import socket
import struct
import subprocess
import tempfile
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function
from .constant_modules import CORE, pilot
from .switch_cost import method

DISPLAY = ROOT / "src/subsystems/android/display"
PACKET = ROOT / "src/platforms/macos/window/packet.rs"
WIRE = (DISPLAY.parent / "binder/wire.rs").read_text().split("#[cfg(test)]")[0]
BINDER = FRESH_COUNTER + "const TYPE_FD:u32=0;mod wire {\n" + WIRE + "\n}\nuse wire::{Reader,Writer};\n"


def definition(source, name):
    start = source.index("pub(crate) struct " + name + " {")
    return source[source.rindex("#[derive(", 0, start):source.index("\n}", start)+2]


def drawing(sync):
    scene = "\n".join((DISPLAY / "scene_wire" / name).read_text().replace("pub(super) fn", "fn")
                      for name in ("values.rs", "display.rs"))
    draw = (DISPLAY / "scene_wire/drawing.rs").read_text()
    end = draw[draw.index("enum End {"):draw.index("pub(in", draw.index("enum End {"))]
    reader = r'''
use std::io::{self,ErrorKind};
type LayerId=u64;
const FLAGS:u64=1;
fn layer_header(_: &mut Reader<'_>)->io::Result<(LayerId,u64)>{unreachable!()}
fn drawing_fields(_: &mut Reader<'_>)->io::Result<()>{unreachable!()}
fn frame_rects(_: &mut Reader<'_>)->io::Result<()>{unreachable!()}
''' + ''.join(function(scene, n) for n in ["invalid","unsupported","empty","blob_with_size"])
    reader += function(draw,"expect").replace("pub(super) ", "") + "#[derive(Clone,Copy)]" + end
    if sync:
        reader += draw[draw.index("enum Synchronous"):draw.index("fn drawing_fields")].replace(
            "pub(in crate::subsystems::android::display) ", "")
        reader += r'''
fn parse(r:&mut Reader<'_>)->io::Result<()> {
    assert!(matches!(synchronous(r)?,Synchronous::Empty));
    Ok(())
}
fn prefix(w:&mut Writer,offsets:&mut Vec<u64>){
    w.i32(44).i64(-1).i32(0).i64(0).i32(0).i64(-1).i64(0);
    w.i32(0).i32(0).i32(0).handle(offsets,7);
    w.i32(0).i32(0).i64(0).i32(1).i32(0).i32(0).i32(0).i64(123);
}
'''
    else:
        reader += r'''
fn parse(r:&mut Reader<'_>)->io::Result<()> {transaction_end(r,End::Frame)}
fn prefix(w:&mut Writer,offsets:&mut Vec<u64>){
    w.i32(1).i32(16).i64(0).i32(0).i32(1);
    w.i32(0x73622a85).i32(0).i64(0).i64(0).i32(0);
    w.i32(0).f32(1.).i64(0).i32(0).i32(0).handle(offsets,7);
    w.i32(0).i32(0).i64(0).i32(1).i32(0).i32(1).i32(0).i64(123);
}
'''
    pilot(BINDER + reader + r'''
fn main(){
    let mut w=Writer::default();
    let mut offsets=vec![];
    prefix(&mut w,&mut offsets);
    let start=w.bytes.len();
    let mut cost=0;
    for count in [0,1,64] {
        w.bytes.truncate(start);
        w.i32(count);
        for i in 0..count {w.i64(if i%2==0 {-1} else {i64::MAX});}
        let mut r=Reader::with_objects(&w.bytes,&offsets);
        FRESH.store(0,Relaxed);
        parse(&mut r).unwrap();
        cost=cost.max(FRESH.load(Relaxed));
        assert!(r.is_empty());
        assert!(parse(&mut Reader::with_objects(&w.bytes,&[])).is_err());
        if count>0 {
            let cut=w.bytes.len()-1;
            let mut r=Reader::with_objects(&w.bytes[..cut],&offsets);
            assert_eq!(parse(&mut r).unwrap_err().kind(),ErrorKind::InvalidData);
            assert_eq!(r.position() as usize,cut-7);
        }
        w.i32(0);
        assert!(parse(&mut Reader::with_objects(&w.bytes,&offsets)).is_err());
    }
    w.bytes.truncate(start);
    w.i32(-1);
    assert!(parse(&mut Reader::with_objects(&w.bytes,&offsets)).is_err());
''' + ('' if sync else r'''
    w.bytes.truncate(start);
    w.i32(1).i64(8);
    transaction_end(&mut Reader::with_objects(&w.bytes,&offsets),End::Opacity).unwrap();
    let flags=offsets[0] as usize-4;
    w.bytes[flags..flags+4].copy_from_slice(&32i32.to_le_bytes());
    assert!(transaction_end(&mut Reader::with_objects(&w.bytes,&offsets),End::Setup).is_err());
    w.bytes.truncate(start);w.i32(0);
    transaction_end(&mut Reader::with_objects(&w.bytes,&offsets),End::Setup).unwrap();
''') + 'assert_eq!(cost,0);\n}')


class DisplayTiming(unittest.TestCase):
    def test_layout(self):
        config = (DISPLAY.parent / "activity/configuration.rs").read_text()
        display = (DISPLAY / "mod.rs").read_text()
        geometry = (DISPLAY / "geometry.rs").read_text()
        full = (DISPLAY / "fullscreen.rs").read_text()
        pilot(FRESH_COUNTER + "use crate::core::constants::android::window::MAX_BUFFER_EDGE;\nuse std::io;\n" + '\n'.join(
            definition(config,n) for n in ["Rect","WindowConfiguration","Configuration"])
              + r'''
const LAYOUT_DIRECTION:i32=0xc0;
struct ActivityWindowInfo {embedded:bool,task_bounds:Rect,task_fragment_bounds:Rect}
mod vsync {#[derive(Clone,Copy,PartialEq,Eq,Debug)]pub struct Refresh;
impl Refresh{pub const DEFAULT:Self=Self;}}
''' + display[display.index("#[derive(", display.index("struct VsyncReceipt")):display.index("/// One startup")]
              + geometry[geometry.index("impl DisplayConfiguration"):].replace("pub(in super::super) ", "")
              + full[full.index("const WINDOWING"):full.index("#[cfg(test)]")].replace("pub(super) ", "") + r'''
fn main(){
    let mut costs=vec![];
    for initial in [None,Some([800,600])]{
        let mut display=DisplayConfiguration::new(1024,768,320).unwrap();
        display.initial_task=initial;
        let base=Configuration{locales:"ar,en".into(),seq:91,screen_layout:0x80,..Default::default()};
        FRESH.store(0,Relaxed);
        let layout=display.initial_layout(base,73).unwrap();
        let cost=FRESH.load(Relaxed);
        costs.push(cost);
        let (g,a)=(&layout.global,&layout.activity);
        assert_eq!((g.seq,a.seq,a.window.activity_type,a.window.max_bounds),(91,73,1,g.window.bounds));
        assert_eq!(g.locales,a.locales);
        assert_eq!(a.screen_layout & LAYOUT_DIRECTION,0x80);
        assert_eq!(a.screen_width_dp,if initial.is_some(){400}else{512});
        for half in [false,true] {
            FRESH.store(0,Relaxed);
            let resized=task_configuration(g,[480,960],7,half).unwrap();
            let cost=FRESH.load(Relaxed);
            costs.push(cost);
            assert_eq!((resized.orientation,resized.seq,resized.window.max_bounds),(1,7,g.window.bounds));
            assert_eq!(resized.density_dpi,if half{160}else{320});
            assert_eq!(resized.screen_height_dp,if half{960}else{480});
            assert_eq!(resized.locales,"ar,en");
        }
        assert!(task_configuration(g,[0,800],1,false).is_err());
        assert!(task_configuration(g,[16385,2],1,false).is_err());
    }
    assert!(DisplayConfiguration::new(1,1,1280).unwrap().initial_layout(Configuration::default(),0).is_err());
    assert_eq!(costs,[1;6]);
}
''')

    def test_callbacks(self):
        manager = (DISPLAY / "display_manager/callbacks.rs").read_text()
        pilot(BINDER + r'''
use std::cell::RefCell;
const EVENT_FLAG_DISPLAY_CHANGED:i64=4;
const DEFAULT_DISPLAY:i32=0;
const EVENT_DISPLAY_CHANGED:i32=2;
const ON_DISPLAY_EVENT:u32=1;
const CALLBACK_DESCRIPTOR:&str="android.hardware.display.IDisplayManagerCallback";
struct Parcel(Vec<u8>);
impl Parcel{fn new(bytes:Vec<u8>,offsets:Vec<u64>)->Self{assert!(offsets.is_empty());Self(bytes)}}
struct Callback{handle:u32,events:i64}
#[derive(Default)]
struct App(RefCell<Vec<(u32,Parcel)>>);
impl App {
    fn send(&self,h:u32,c:u32,p:Parcel)->std::io::Result<()>{
        assert_eq!(c,1);
        self.0.borrow_mut().push((h,p));
        if h==3{Err(std::io::ErrorKind::BrokenPipe.into())}else{Ok(())}
    }
}
static ENCODE:AtomicUsize=AtomicUsize::new(0);
struct Manager{callbacks:Vec<Callback>,app_size:[i32;2],info:Option<u8>,app:App}
impl Manager{
''' + method(manager,"resize").replace("Writer::default()", "{ENCODE.fetch_add(1,Relaxed); Writer::default()}") + r'''
}
fn main(){
    let mut m=Manager{callbacks:vec![Callback{handle:1,events:2}],app_size:[1,1],info:Some(1),app:App::default()};
    m.resize([1,1]); assert_eq!(m.info,Some(1));
    m.resize([2,2]); assert_eq!(m.info,None);
    assert_eq!(ENCODE.load(Relaxed),0);
    for h in [2,3,4]{m.callbacks.push(Callback{handle:h,events:5});}
    m.resize([3,3]);m.resize([3,3]);
    let sent=m.app.0.borrow();
    assert_eq!(sent.iter().map(|t|t.0).collect::<Vec<_>>(),[2,3,4]);
    for (i,(_,p)) in sent.iter().enumerate(){
        assert!(sent[..i].iter().all(|(_,q)|q.0.as_ptr()!=p.0.as_ptr()));
        let mut r=Reader::with_objects(&p.0,&[]);
        r.interface(CALLBACK_DESCRIPTOR).unwrap();
        assert_eq!((r.i32().unwrap(),r.i32().unwrap()),(0,2));
        assert!(r.is_empty());
    }
    assert_eq!(ENCODE.load(Relaxed),1);
}
''')

    def test_sync(self):
        drawing(True)

    def test_end(self):
        drawing(False)

    def test_panel(self):
        folder = DISPLAY / "surface_flinger/presentation/panel"
        panel = (folder / "mod.rs").read_text() + (folder / "overlays.rs").read_text()
        packet = PACKET.read_text()
        overlays = panel.index("self.serial += 1;")
        popup = panel.index("self.serial += 1;",overlays+1)
        helper = function(panel,"write_panel").replace("&mut UnixStream","&mut Sink") if "fn write_panel(" in panel else ""
        recv = packet[packet.index("pub(super) struct Panel {"):packet.index("/// The next packet")].replace("pub(super) ","")
        body = r'''
use std::{io::{self,Read,Write},time::{Instant,Duration},fs::File,os::{fd::{AsFd,FromRawFd},unix::net::UnixStream}};
mod fd_events{
    use super::*;
    pub struct Interest<'a>{pub fd:std::os::fd::BorrowedFd<'a>,pub read:bool,pub write:bool}
    pub fn poll_one(i:Interest<'_>,_:Option<Duration>)->io::Result<Interest<'_>>{Ok(i)}
}
mod receiver {
use super::*;
const PANEL:i64=1<<62;
const MODAL:i64=PANEL|(1<<61);
const PANEL_BYTES:u64=4*4608*4608;
fn readonly_shm(f:&File,size:u64)->io::Result<bool>{Ok(f.metadata()?.len()==size)}
''' + recv + function(packet,"memory") + function(packet,"panel") + r'''
pub fn check(args:Vec<String>){
    // SAFETY: the fixture passes unique, live descriptors via pass_fds.
    // Transfer each exactly once, with no other owner in this child.
    let channel=unsafe{UnixStream::from_raw_fd(args[1].parse().unwrap())};
    let files:Vec<File>=args[3..].iter().map(|s|unsafe{File::from_raw_fd(s.parse().unwrap())}).collect();
    let mut body=Body{channel:&channel,until:Instant::now()+Duration::from_secs(1)};
    assert_eq!(body.word().unwrap(),17);
    let wire=body.long().unwrap() as i64;
    let mut files=files.into_iter();
    let result=panel(&mut body,wire,files.next(),files.next());
    if args[2]=="cut" {assert_eq!(result.err().unwrap().kind(),io::ErrorKind::UnexpectedEof);return;}
    let got=result.unwrap();
    assert_eq!(got.size,[2,3]);
    assert_eq!([got.pose.x,got.pose.y,got.pose.scale,got.pose.alpha],[1.,-2.,0.5,1.]);
    let read=|mut f:File|{let mut b=[0];f.read_exact(&mut b).unwrap();b[0]};
    assert_eq!(read(got.image.unwrap()),71);
    if let Some(m)=got.modal{
        assert_eq!((m.base_frame,m.dim),(33,0.25));
        assert_eq!(read(m.base.unwrap()),72);
    } else {assert!(wire<MODAL);}
}
}
#[derive(Default)]
struct Sink{data:Vec<u8>,calls:usize,chunk:usize,limit:usize}
impl Write for Sink{
    fn write(&mut self,bytes:&[u8])->io::Result<usize>{
        self.calls+=1;
        if self.data.len()==self.limit{return Err(io::ErrorKind::WouldBlock.into());}
        let n=bytes.len().min(self.chunk).min(self.limit-self.data.len());
        self.data.extend_from_slice(&bytes[..n]);
        Ok(n)
    }
    fn flush(&mut self)->io::Result<()>{Ok(())}
}
const TAG:i64=1<<62;
const MODAL_BIT:i64=1<<61;
const SLOT_SHIFT:u32=56;
type Geometry=(u32,[f32;4]);
''' + helper + r'''
#[derive(Default)]
struct Sender{serial:i64,flight:Option<(i64,Option<u32>)>,overlays:[Option<Geometry>;6],yielded:bool}
impl Sender{
 fn write(&mut self,endpoint:&mut Sink,overlay:bool)->io::Result<()>{
    let slot=2usize;let producer=17u32;let dims=[2i32,3];let geometry:Option<Geometry>=Some((7,[1.,-2.,0.5,1.]));
    let submitted=Some(7u32);let modal=Some(());let base_frame=33u32;let dim=0.25f32;
    if overlay {
''' + panel[overlays:panel.index("Ok(true)",overlays)] + r'''
    }else{
''' + panel[popup:panel.index("if let Some((base, _))",popup)] + r'''
        self.flight=Some((wire,submitted));
    }
    Ok(())
 }
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    if args.len()>1 {receiver::check(args);return;}
    let mut calls=vec![];
    for overlay in [true,false] {
        let mut reference=Vec::new();
        for chunk in [128,3]{
            let mut s=Sender::default();let mut tx=Sink{chunk,limit:128,..Default::default()};
            s.write(&mut tx,overlay).unwrap();
            assert!(s.flight.is_some());
            if chunk==128{
                reference=tx.data;
                std::fs::write(if overlay{"overlay"}else{"modal"},&reference).unwrap();
                calls.push(tx.calls);
            }else{assert_eq!(tx.data,reference)}
        }
        for limit in 0..reference.len(){
            let mut s=Sender::default();let mut tx=Sink{chunk:7,limit,..Default::default()};
            assert_eq!(s.write(&mut tx,overlay).unwrap_err().kind(),io::ErrorKind::WouldBlock);
            assert_eq!(tx.data,&reference[..limit]);assert!(s.flight.is_none());assert_eq!(s.serial,1);
        }
    }
    std::fs::write("calls",format!("{calls:?}")).unwrap();
}
'''
        with tempfile.TemporaryDirectory() as temp:
            cwd = Path(temp)
            (cwd/"main.rs").write_text("#![allow(dead_code)]\n" + CORE + body)
            subprocess.run(["rustc","--edition","2024","main.rs"],check=True,cwd=cwd)
            subprocess.run(["./main"],check=True,cwd=cwd)
            for name,tag,marker,count in [("overlay",3<<56,1,1),("modal",1<<61,3,2)]:
                payload = (cwd/name).read_bytes()
                expected = struct.pack("<Iqii4f",17,(1<<62)|tag|1,2,3,1,-2,0.5,1)
                if name=="modal":
                    expected += struct.pack("<IfI",33,0.25,0)
                self.assertEqual(payload,expected)
                for cut in (False,True):
                    self.transfer(cwd, payload[:-1] if cut else payload, marker, count, cut)
            self.assertEqual((cwd/"calls").read_text(),"[1, 1]")

    def transfer(self,cwd,payload,marker,count,cut):
        with tempfile.TemporaryDirectory(dir=cwd) as folder:
            paths=[Path(folder)/str(i) for i in range(count)]
            for i,p in enumerate(paths):
                p.write_bytes(bytes([71+i])+bytes(16383))
            tx,rx=socket.socketpair()
            with tx,rx:
                tx.setblocking(False)
                fds=[os.open(p,os.O_RDONLY) for p in paths]
                try:
                    self.assertEqual(socket.send_fds(tx,[bytes([marker])],fds),1)
                finally:
                    for fd in fds:
                        os.close(fd)
                tx.sendall(payload)
                tx.shutdown(socket.SHUT_WR)
                data,received,flags,_=socket.recv_fds(rx,1,count)
                try:
                    self.assertEqual((data,len(received),flags & socket.MSG_CTRUNC),(bytes([marker]),count,0))
                    subprocess.run(["./main",str(rx.fileno()),"cut" if cut else "ok",*map(str,received)],
                                   cwd=cwd,check=True,pass_fds=(rx.fileno(),*received),timeout=5)
                finally:
                    for fd in received:
                        os.close(fd)
