"""Operation-local counters. No Binder, filesystem or live Android process."""
import unittest

from .private_directory import creation_helpers
from .allocations import FRESH_COUNTER
from .linux_memory import method
from .selecao import ROOT
from .constant_modules import pilot as compile_case
from .strict_bool import strict_reader


def pilot(body):
    compile_case(body + "\nuse crate::core::constants::{units::KIB,android::version::UPSIDE_DOWN_CAKE};")

ANDROID = ROOT / "src/subsystems/android"


def source(name):
    return (ANDROID / f"activity/authority/{name}.rs").read_text()


class AuthorityCalls(unittest.TestCase):
    def test_window(self):
        wire = (ANDROID / "binder/wire.rs").read_text()
        writer = wire[wire.index("#[derive(Default)]\npub(crate) struct Writer"):wire.index("#[cfg(test)]", wire.index("impl Writer {"))]
        src = source("cursor")
        body = src[src.index("pub(super) const CURSOR_NODE:"):].replace("pub(super)", "pub(crate)")
        body = body.replace("row.iter().fold", "MEASURES.fetch_add(1,Relaxed); row.iter().fold")
        pilot(FRESH_COUNTER + writer + body + r"""
const TYPE_HANDLE:u32=1; const INTERFACE_HEADER:u32=2;
const FIRST_FACADE_NODE:u64=256;const PING:u32=111;const INTERFACE:u32=222;const EX_SECURITY:i32=-1;
type Refusal=&'static str;
fn unanswered(v:Refusal)->Refusal{v}
fn push_binder(w:&mut Writer,o:&mut Vec<u64>,n:u64){o.push(w.bytes.len() as u64);w.i64(n as i64);}
struct Call<'a>{code:u32,node:u64,parcel:&'a i32,objects:()}
struct Reader(i32);
impl Reader{
    fn with_objects(p:&i32,_:())->Self{Self(*p)}
    fn interface(&mut self,name:&str)->Result<(),()>{assert_eq!(name,DESCRIPTOR);Ok(())}
    fn i32(&mut self)->Result<i32,()>{Ok(self.0)}
}
struct Parcel(Vec<u8>);
impl Parcel{fn new(b:Vec<u8>,_:Vec<u64>)->Self{Self(b)}}
enum Value {Null,Integer(i64),Real(f64),Text(String)}
static MEASURES:AtomicUsize=AtomicUsize::new(0);
fn main(){
    use Value::*;
    let mut c=Cursors::default();
    let mut w=Writer{bytes:Vec::with_capacity(WINDOW+256)};
    let mut offsets=Vec::with_capacity(1);
    let rows=vec![vec![Null,Integer(-7),Real(-0.5),Text("é".into()),Text("".into()),Text("a".into())]];
    FRESH.store(0,Relaxed);
    c.describe(&[],rows,&mut w,&mut offsets).unwrap();
    let fresh=FRESH.load(Relaxed);let visits=MEASURES.load(Relaxed);
    let mut want=Writer::default();
    want.i32(1).i64(CURSOR_NODE as i64).i32(0).i32(0).i32(1).i32(1)
        .i32(0).string8(Some("aether")).i32(1).i32(0).i32(104).i32(0);
    want.bytes.extend_from_slice(b"\xc3\xa9\0\0a\0\0\0");
    for (kind,bits) in [(3,(2i64<<32)|4),(3,(1<<32)|3),(3,3<<32),(2,(-0.5f64).to_bits() as i64),(1,-7),(0,0)]{
        want.i32(kind).i64(bits).i32(0);
    }
    assert_eq!(w.bytes,want.bytes);assert_eq!(offsets,[4]);assert!(c.open.is_empty());
    let full=||vec![Text("x".repeat(WINDOW-SLOT-1))];
    let mut bad=vec![full(),vec![Null],vec![Text("x".repeat(WINDOW-SLOT))]];
    assert!(c.describe(&[],std::mem::take(&mut bad),&mut w,&mut offsets).is_err());
    assert_eq!(w.bytes,want.bytes);assert_eq!(offsets,[4]);assert!(c.open.is_empty());
    w.bytes.clear();offsets.clear();
    c.describe(&["x".into()],vec![full(),vec![Integer(7)]],&mut w,&mut offsets).unwrap();
    assert_eq!(c.open.len(),1);
    let tail=w.bytes.len()-WINDOW;
    assert_eq!(&w.bytes[tail-16..tail-12],&1i32.to_le_bytes());
    assert_eq!(&w.bytes[tail-8..tail-4],&(WINDOW as i32).to_le_bytes());
    let call=Call{code:1,node:c.open[0].0,parcel:&1,objects:()};
    let mut next=Writer::default();
    next.i32(0).i32(1).i32(1).string8(Some("aether")).i32(1).i32(1).i32(16).i32(0).i32(1).i64(7).i32(0);
    assert_eq!(c.answer(&call).0,next.bytes);
    c.answer(&Call{code:CLOSE,..call});assert!(c.open.is_empty());
    w.bytes.clear();offsets.clear();
    c.describe(&[],vec![vec![Null],full(),vec![Null]],&mut w,&mut offsets).unwrap();
    let tail=w.bytes.len()-SLOT;
    assert_eq!(&w.bytes[tail-16..tail-12],&1i32.to_le_bytes());
    assert_eq!(&w.bytes[tail-8..tail-4],&16i32.to_le_bytes());
    assert_eq!((fresh,visits),(0,1));
}
""")

    def test_last_intent(self):
        src = source("senders")
        body = src[src.index("pub(crate) const FIRST_SENDER_NODE"):src.index("impl Senders {")]
        body += "impl Senders {" + method(src,"get") + "}"
        body = body.replace("pub(super)", "pub(crate)").replace("crate::android::binder::bundle::", "")
        pilot(FRESH_COUNTER + body + r"""
use std::io;
const EX_SECURITY:i32=9;const EX_ILLEGAL_ARGUMENT:i32=8;
#[derive(Debug,PartialEq)]
enum Refusal{Exception(i32,String)}
fn unanswered(s:&str)->Refusal{Refusal::Exception(6,s.into())}
fn malformed(_:io::Error)->Refusal{Refusal::Exception(7,String::new())}
fn envelope(_: &mut Reader)->io::Result<()>{Ok(())}
fn finish(r:&Reader)->Result<(),Refusal>{if r.words.is_empty(){Ok(())}else{Err(unanswered("tail"))}}
struct Reader<'a>{words:&'a [i32],package:Option<String>}
""" + strict_reader() + r"""
impl Reader<'_>{
    fn i32(&mut self)->io::Result<i32>{
        let (a,b)=self.words.split_first().ok_or(io::ErrorKind::UnexpectedEof)?;
        self.words=b;Ok(*a)
    }
    fn nullable_string(&mut self)->io::Result<Option<String>>{Ok(self.package.take())}
    fn nullable_local_binder(&mut self)->io::Result<Option<u64>>{Ok(None)}
}
#[derive(Clone,Default,PartialEq)]
struct Intent{
    flags:i32,extended_flags:i32,content_user_hint:i32,extras:Option<i32>,uri:Option<(i32,())>,
    component:Option<(String,String)>,package:Option<String>,
}
impl Intent{
    fn read_pending(r:&mut Reader)->io::Result<Self>{
        let n=r.i32()?;
        Ok(Self{flags:n,extras:Some(n),package:(n!=0).then(String::new),..Default::default()})
    }
}
fn main(){
    let mut s=Senders::default();
    let mut words=vec![1,8,64];
    for n in 0..64{words.extend([1,n]);}
    words.extend([-1,FLAG_NO_CREATE,0,0]);
    let mut r=Reader{words:&words,package:Some(String::new())};
    FRESH.store(0,Relaxed);
    assert_eq!(s.get("",34,&mut r),Ok(None));
    let cost=FRESH.load(Relaxed);
    assert!(r.words.is_empty());
    let mut run=|w:&[i32]|s.get("",34,&mut Reader{words:w,package:Some(String::new())});
    assert!(matches!(run(&[1,0,2,1,0,1,2,-1,FLAG_MUTABLE,0,0]),Err(Refusal::Exception(8,_))));
    assert!(matches!(run(&[1,0,2,1,0,1,2,-1,FLAG_MUTABLE,0,3]),Err(Refusal::Exception(9,_))));
    assert!(matches!(run(&[1,0,2,1,0,9]),Err(Refusal::Exception(7,_))));
    assert!(matches!(run(&[1,0,65]),Err(Refusal::Exception(7,_))));
    assert!(matches!(run(&[1,0,0]),Err(Refusal::Exception(8,_))));
    assert!(matches!(run(&[1,0,2,1,0,0,1]),Err(Refusal::Exception(8,_))));
    assert_eq!(run(&[1,0,2,1,7,0,-1,0,0,0]),Ok(Some(FIRST_SENDER_NODE)));
    assert_eq!(run(&[1,1,2,0,1,9,-1,0,0,0]),Ok(Some(FIRST_SENDER_NODE+1)));
    assert!(s.live[0].key.intent.is_none());
    assert_eq!(s.live[1].intent.extras,Some(9));assert_eq!(s.live[1].key.intent.as_ref().unwrap().extras,None);
    assert_eq!(cost,0);
}
""")

    def test_thresholds(self):
        src = source("sizes")
        body = src[src.index("const CONFIG_DENSITY"):src.index("impl Buckets {")]
        body += "impl Buckets {" + method(src,"filter") + "}impl Sizes {" + method(src,"changes") + "}"
        body = body.replace("pub(super)", "pub(crate)").replace("limits.iter()", "limits.iter().inspect(|_|{N.fetch_add(1,Relaxed);})")
        pilot(FRESH_COUNTER + body + r"""
use std::time::Instant;
const LAYOUT_DIRECTION:i32=0xc0;
static N:AtomicUsize=AtomicUsize::new(0);
#[derive(Default)]
struct Configuration{
    screen_layout:i32,screen_width_dp:i32,screen_height_dp:i32,
    smallest_screen_width_dp:i32,density_dpi:i32,orientation:i32
}
fn main(){
    let cuts=vec![9,2,2,7];
    let mut s=Sizes::default();
    s.buckets.push((1,Buckets{horizontal:cuts.clone(),vertical:cuts.clone(),
        smallest:cuts.clone(),layout_size:cuts.clone(),long:true}));
    for a in 0..12{for b in 0..12{
        let old=Configuration{screen_width_dp:a,smallest_screen_width_dp:a,screen_layout:a,..Default::default()};
        let new=Configuration{screen_width_dp:b,smallest_screen_width_dp:b,screen_layout:b,..Default::default()};
        let cross=[2,7,9].iter().any(|v|a.min(b)<*v && *v<=a.max(b));
        let expected=if cross{0xd00}else if b<a{0x100}else{0};
        assert_eq!(s.changes(1,&old,&new),expected);
        assert_eq!(s.changes(2,&old,&new),if a==b{0}else{0xd00});
    }}
    let a=Configuration::default();
    for (layout,result) in [(0x10,0x100),(0x100,0x100),(0x40,0)]{
        assert_eq!(s.changes(1,&a,&Configuration{screen_layout:layout,..Default::default()}),result);
    }
    let mut b=Configuration{density_dpi:1,..Default::default()};
    N.store(0,Relaxed);assert_eq!(s.changes(1,&a,&b),0x1000);let density=N.load(Relaxed);
    b.screen_height_dp=1;
    N.store(0,Relaxed);assert_eq!(s.changes(1,&a,&b),0x1000);
    assert_eq!((density,N.load(Relaxed)),(0,4));
}
""")

    def test_components(self):
        src = source("storage")
        body = src[src.index("fn own_directory"):src.index("#[cfg(test)]")]
        call = "make_all(root, &below)" if "make_all(root, &below)" in src else "make_all(root, below)"
        pilot(FRESH_COUNTER + body + r"""
use std::io;
type File=();
const EMULATED:&str="/storage/emulated/0";
mod private_files{
    use super::*;
""" + creation_helpers() + r"""
    pub static LOG:std::sync::Mutex<Vec<(u8,Vec<u8>)>>=std::sync::Mutex::new(Vec::new());
    pub fn open_directory(_: &File,n:&[u8])->io::Result<File>{
        LOG.lock().unwrap().push((0,n.to_vec()));Ok(())
    }
    pub fn make_directory(_: &File,n:&[u8])->io::Result<()>{
        LOG.lock().unwrap().push((1,n.to_vec()));
        match n{b"stop"=>Err(io::ErrorKind::PermissionDenied.into()),
            b"Android"=>Err(io::ErrorKind::AlreadyExists.into()),_=>Ok(())}
    }
}
fn checked(path:&str)->io::Result<bool>{
    let root=&();
    let Some(below)=own_directory(path,"pkg") else{return Ok(false)};
    CALL?;
    Ok(true)
}
fn main(){
    use private_files::LOG;
    for path in ["/storage/emulated/00/Android/data/pkg","/storage/emulated/0/Android/data/pkgx",
        "/storage/emulated/0/Android/media/pkg/ok/..","/storage/emulated/0/Android/obb/pkg//foo",
        "/storage/emulated/0/Android/other/pkg","/storage/emulated/0/Android/data/pkg/."]{
        assert!(!checked(path).unwrap());assert!(LOG.lock().unwrap().is_empty());
    }
    let path="/storage/emulated/0/Android/media/pkg/é///";
    FRESH.store(0,Relaxed);assert!(own_directory(path,"pkg").is_some());
    let cost=FRESH.load(Relaxed);
    assert!(checked(path).unwrap());
    let mut expected=vec![(0,b"0".to_vec())];
    for n in ["Android","media","pkg","é"]{
        expected.push((1,n.as_bytes().to_vec()));expected.push((0,n.as_bytes().to_vec()));
    }
    assert_eq!(*LOG.lock().unwrap(),expected);
    assert_eq!(checked("/storage/emulated/0/Android/obb/pkg/stop/no").unwrap_err().kind(),
               io::ErrorKind::PermissionDenied);
    assert_eq!(LOG.lock().unwrap().last().unwrap(),&(1,b"stop".to_vec()));
    assert_eq!(cost,0);
}
""".replace("CALL",call))
