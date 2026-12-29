"""Inert data only. No image execution, host mapping or permission changes."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot

BASE = ROOT / "src/subsystems/execution"


def part(path, start, stop):
    text = (BASE / path).read_text()
    i = text.index(start)
    return text[i:text.index(stop, i)]


class ElfLoader(unittest.TestCase):
    def test_stack(self):
        src = (BASE / "process/initial_stack.rs").read_text()
        pilot(FRESH_COUNTER + r'''
use std::{ffi::CString,io};
const PAGE_SIZE:u64=16384;
const AT_AETHER_TEST_RETURN:usize=0x6a11;
struct ProcessImage<'a>{phdr:usize,phnum:u16,entry:usize,tag:&'a str}
struct Invocation<'a>{stack_pages:usize,argv:&'a [&'a str],env:&'a [&'a str]}
enum Protection{ReadWrite}
#[derive(Debug)]
struct Reservation(Vec<u8>);
impl Reservation{
 fn new(len:usize)->io::Result<Self>{assert_eq!(len,6*16384);Ok(Self(vec![]))}
 fn base(&self)->usize{0x20000}
 fn load(&mut self,r:std::ops::Range<usize>,at:usize,d:&[u8],_:Protection)->io::Result<()>{
   assert_eq!(r,16384..5*16384);assert_eq!(at%16,0);
   assert_eq!(at+d.len().next_multiple_of(16),r.end);
   self.0.extend_from_slice(d);Ok(())
 }
}
static ENTROPY:AtomicUsize=AtomicUsize::new(0);
mod platforms{pub mod process{
 pub fn entropy(b:&mut [u8])->std::io::Result<()>{super::super::ENTROPY.fetch_add(1,std::sync::atomic::Ordering::Relaxed);b.fill(9);Ok(())}
}}
''' + function(src,"build").replace("pub(super) ","") + r'''
fn run(argv:&[&str],env:&[&str],coop:bool)->io::Result<(Reservation,usize)>{
 build(&ProcessImage{phdr:12,phnum:4,entry:28,tag:""},100,200,&Invocation{stack_pages:4,argv,env},coop)
}
fn main(){
 let bad="π\0bad\0after";
 let err=run(&["valid"],&[bad],false).unwrap_err();
 let nul=err.into_inner().unwrap().downcast::<std::ffi::NulError>().unwrap();
 assert_eq!(nul.nul_position(),2);assert_eq!(nul.into_vec(),bad.as_bytes());
 assert_eq!(ENTROPY.load(Relaxed),0);
 let big="a".repeat(16384);
 assert_eq!(run(&[&big],&[],false).unwrap_err().to_string(),"argumentos excedem uma página");
 assert_eq!(ENTROPY.load(Relaxed),1);
 for coop in [true,false]{
    let (r,sp)=run(&["π",""],&["K=v"],coop).unwrap();
    let b=&r.0;
    let word=|i:usize|usize::from_le_bytes(b[i*8..i*8+8].try_into().unwrap());
    assert_eq!(word(0),2);assert_eq!(word(3),0);assert_eq!(word(5),0);
    let start=if coop{22*8}else{26*8};
    assert_eq!([word(1),word(2),word(4)],[sp+start,sp+start+3,sp+start+4]);
    assert_eq!(&b[start..start+8],"π\0\0K=v\0".as_bytes());
    if coop{assert_eq!(word(18),AT_AETHER_TEST_RETURN);assert_eq!(b.len(),start+8)}
    else{assert_eq!(word(22),25);assert_eq!(word(23),sp+start+8);assert_eq!(&b[start+8..],&[9;16])}
 }
 let cost=|n|{FRESH.store(0,Relaxed);run(&["abc";40][..n],&[],true).unwrap();FRESH.load(Relaxed)};
 assert_eq!(cost(40),cost(1));
}
''')

    def test_guards(self):
        src = part("process/mod.rs","for (label, regions)","let entry = ld.base()")
        pilot(FRESH_COUNTER + r'''
use std::io::Write;
const PAGE_SIZE:u64=16384;
static READS:AtomicUsize=AtomicUsize::new(0);
#[derive(Clone,Copy)]struct Bits{read:bool,write:bool,execute:bool}
impl Bits{fn violates_wx(self)->bool{self.write&&self.execute}}
impl std::fmt::Display for Bits{
 fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{
  write!(f,"{}{}{}",if self.read{"r"}else{"-"},if self.write{"w"}else{"-"},if self.execute{"x"}else{"-"})
 }
}
#[derive(Clone)]struct Region{range:std::ops::Range<usize>,flags:u8}
impl Region{fn effective_protection(&self)->Bits{
 READS.fetch_add(1,Relaxed);let f=self.flags;Bits{read:f&4!=0,write:f&2!=0,execute:f&1!=0}
}}
struct R(Vec<Region>);impl R{fn regions(self)->std::io::Result<Vec<Region>>{Ok(self.0)}}
struct Invocation{stack_pages:usize}
fn run(app:R,ld:R,stack:R)->Result<(),Box<dyn std::error::Error>>{
 let invocation=Invocation{stack_pages:4};
 let out=&mut std::io::sink();
''' + src + r'''
 Ok(())
}
fn main(){
 let region=|a,b,flags|Region{range:a*16384usize..b*16384usize,flags};
 let code=||R(vec![region(0,1,5)]);
 let ok=||vec![region(0,1,0),region(1,5,6),region(5,6,0)];
 let wrong=|s|assert_eq!(run(code(),code(),R(s)).unwrap_err().to_string(),"pilha ou guardas com proteção inesperada");
 for i in 0..3{
  for mode in 0..8{let mut s=ok();if mode!=s[i].flags{s[i].flags=mode;wrong(s)}}
  let mut s=ok();s[i].range.end+=1;wrong(s);
 }
 wrong(vec![]);wrong(ok()[..2].to_vec());
 for bad in [R(vec![]),R(vec![region(0,1,7)])]{
  assert_eq!(run(code(),bad,R(ok())).unwrap_err().to_string(),"proteções do processo incompatíveis");
 }
 let input=(code(),code(),R(ok()));
 READS.store(0,Relaxed);FRESH.store(0,Relaxed);
 run(input.0,input.1,input.2).unwrap();
 assert_eq!((READS.load(Relaxed),FRESH.load(Relaxed)),(5,0));
}
''')

    def test_binding(self):
        src = part("loader/mod.rs","pub fn load(", "\n    }") + "\n}"
        pilot(r'''
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static PROJECT:AtomicUsize=AtomicUsize::new(0);
static RELEASE:AtomicUsize=AtomicUsize::new(0);
struct ElfImage<'a>{name:Option<&'a str>,needed:Option<&'a str>,fail:u8}
impl ElfImage<'_>{
 fn needed(&self)->Option<&str>{self.needed}
 fn soname(&self)->Option<&str>{self.name}
 fn versioned_symbols(&self)->bool{false}
 fn initializers(&self)->&[u64]{&[1,2]}
 fn finalizers(&self)->&[u64]{&[5,7]}
}
mod binding{pub fn relocated_value(b:usize,_:u64,a:i64)->usize{
 super::PROJECT.fetch_add(1,super::Relaxed); b+a as usize
}}
#[derive(Debug)]enum LoadError{Binding(String),Host}
#[derive(Debug)]struct LoadedImage{first_page:u64,dependency:Option<Box<Self>>,initializers:Vec<usize>,finalizers:Vec<usize>,fail:u8}
impl LoadedImage{
 fn map(i:&ElfImage)->Result<Self,LoadError>{Ok(Self{first_page:0,dependency:None,initializers:vec![],finalizers:vec![],fail:i.fail})}
 fn base(&self)->usize{10}
 fn bind(&mut self,_:&ElfImage,_:Option<&ElfImage>)->Result<(),LoadError>{
  if self.fail==0{Ok(())}else{Err(LoadError::Binding("bad".into()))}
 }
 fn release(self)->Result<(usize,Option<usize>),LoadError>{
  RELEASE.fetch_add(1,Relaxed);
  if self.fail==2{return Err(LoadError::Host)}
  Ok((99,self.dependency.map(|_|88)))
 }
''' + src + r'''
}
fn main(){
 let p=ElfImage{name:Some("dep"),needed:None,fail:0};
 let main=|fail|ElfImage{name:None,needed:Some("dep"),fail};
 assert!(matches!(LoadedImage::load(&main(0),None),Err(LoadError::Binding(_))));
 let good=LoadedImage::load(&main(0),Some(&p)).unwrap();
 assert_eq!(good.initializers,[11,12]);assert_eq!(good.finalizers,[15,17]);
 assert_eq!(good.dependency.unwrap().initializers,[11,12]);
 assert_eq!(PROJECT.swap(0,Relaxed),8);
 let Err(LoadError::Binding(e))=LoadedImage::load(&main(1),Some(&p)) else{panic!()};
 assert_eq!(e,"bad; rollback confirmado pelo kernel (consumidor 99 bytes, provedor 88 bytes)");
 assert!(matches!(LoadedImage::load(&main(2),Some(&p)),Err(LoadError::Host)));
 assert_eq!(RELEASE.load(Relaxed),2);
 assert_eq!(PROJECT.load(Relaxed),8);
}
''')

    def test_pages(self):
        src = part("loader/binding.rs","fn finalize_compat_4k_protections","\n    }") + "\n}"
        pilot(r'''
use std::{ops::Range,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
mod subsystems{pub mod execution{pub mod elf{pub const PAGE_SIZE:u64=16384;}}}
const P:u64=16384;
static FLAGS:AtomicUsize=AtomicUsize::new(0);
struct Segment(u64,u64,bool,bool);
struct Flags{execute:bool,write:bool}
impl Segment{
 fn flags(&self)->Flags{FLAGS.fetch_add(1,Relaxed);Flags{execute:self.2,write:self.3}}
 fn vaddr(&self)->u64{self.0} fn end(&self)->u64{self.1}
 fn page_range(&self)->(u64,u64){(self.0/P*P,self.1.next_multiple_of(P))}
}
struct ElfImage<'a>(&'a [Segment],Option<Segment>);
impl ElfImage<'_>{
 fn segments(&self)->&[Segment]{self.0}
 fn relro(&self)->Option<&Segment>{self.1.as_ref()}
}
#[derive(Debug)]enum LoadError{Host{step:&'static str,source:usize}}
struct Log(Vec<(Range<usize>,bool)>,usize);
impl Log{
 fn record(&mut self,r:Range<usize>,rx:bool)->Result<(),usize>{
  self.0.push((r,rx));if self.0.len()==self.1{Err(self.1)}else{Ok(())}
 }
 fn make_read_only(&mut self,r:Range<usize>)->Result<(),usize>{self.record(r,false)}
 fn make_executable(&mut self,r:Range<usize>)->Result<(),usize>{self.record(r,true)}
}
struct LoadedImage{first_page:u64,reservation:Log}
impl LoadedImage{
''' + src + r'''
}
fn main(){
 let list=[Segment(P,P+4096,true,false),Segment(2*P,4*P,false,true),Segment(5*P,6*P,true,false)];
 let mut extra=0;
 for relro in [None,Some((2*P,4*P)),Some((2*P,3*P)),Some((3*P,4*P)),Some((2*P+4096,4*P-4096))]{
  let image=ElfImage(&list,relro.map(|(a,b)|Segment(a,b,false,false)));
  let mut expected=vec![];
  for i in 1..6{
   let at=i*P;
   let rx=list.iter().any(|s|s.2&&s.0<at+P&&s.1>at);
   let rw=list.iter().any(|s|s.3&&(at..at+P).step_by(4096).any(|n|s.0<=n&&n<s.1&&!relro.is_some_and(|(a,b)|a<=n&&n<b)));
   if !rw{expected.push((((i-1)*P) as usize..(i*P) as usize,rx))}
  }
  for fail in 0..=expected.len(){
   let mut loaded=LoadedImage{first_page:P,reservation:Log(vec![],fail)};
   FLAGS.store(0,Relaxed);
   let result=loaded.finalize_compat_4k_protections(&image);
   if fail==0{
    result.unwrap();assert_eq!(loaded.reservation.0,expected);
    extra+=FLAGS.load(Relaxed).saturating_sub(5*list.len());
   }else{
    let LoadError::Host{step,source}=result.unwrap_err();
    assert_eq!(source,fail);assert_eq!(loaded.reservation.0,expected[..fail]);
    assert_eq!(step,if expected[fail-1].1{"proteção RX (4 KiB compat)"}else{"proteção RO/RELRO (4 KiB compat)"});
   }
  }
 }
 let conflict=[Segment(P,P+4096,true,false),Segment(P+4096,2*P,false,true)];
 let bad=ElfImage(&conflict,None);
 let mut loaded=LoadedImage{first_page:P,reservation:Log(vec![],0)};
 assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||loaded.finalize_compat_4k_protections(&bad))).is_err());
 assert!(loaded.reservation.0.is_empty());
 assert_eq!(extra,0);
}
''')
