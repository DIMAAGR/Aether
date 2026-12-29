"""Synthetic callbacks and argument vectors. No installed data or real workers."""
from pathlib import Path
import subprocess
import tempfile
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot

SRC = ROOT / "src"
ACTIVITY = SRC / "core/app/activity"

STORE = r'''
use std::{io, path::Path};
use std::cell::{Cell, RefCell};
thread_local!{
 static INPUT:RefCell<Option<io::Result<Vec<u8>>>>=RefCell::new(None);
 static EVENTS:Cell<usize>=const{Cell::new(0)};
 static FAIL:Cell<usize>=const{Cell::new(0)};
 static OUT:RefCell<Vec<u8>>=RefCell::new(vec![]);
}
fn stage(n:usize)->io::Result<()>{
 EVENTS.with(|v|v.set(v.get()*10+n));
 if FAIL.with(Cell::get)==n{return Err(io::ErrorKind::PermissionDenied.into())}
 Ok(())
}
struct AdmittedApp;
impl AdmittedApp{fn package(&self)->&str{"app"}}
type SaveComponents=Box<dyn Fn(&str)->io::Result<()>+Send>;
struct Documents(Vec<u8>,Box<dyn Fn(&[u8])->io::Result<()>+Send>);
impl Documents{fn new(data:&[u8],save:Box<dyn Fn(&[u8])->io::Result<()>+Send>)->Self{
 Self(data.to_vec(),save)
}}
mod volume{
 use super::*;
 #[derive(Clone,Copy)] pub struct Binding;
 pub struct Lease{pub root:usize,pub binding:Binding}
 impl Binding{
 pub fn checked(self,p:&Path)->io::Result<usize>{assert_eq!(p,Path::new("store"));stage(1)?;Ok(17)}
 }
}
fn verify_owner(p:&Path,root:&usize,owner:&[u8;16])->io::Result<()>{
 assert_eq!(p,Path::new("store"));assert_eq!(*root,17);assert_eq!(*owner,[5;16]);stage(2)
}
mod private_files{
 use super::*;
 pub fn read_object(r:&usize,n:&[u8],limit:usize)->io::Result<(Vec<u8>,())>{
  assert_eq!(*r,11);assert_eq!(n,EXPECTED);assert_eq!(limit,LIMIT);
  INPUT.with(|v|v.take().unwrap().map(|b|(b,())))
 }
 pub fn publish(r:&usize,n:&[u8],b:&[u8],replace:bool)->io::Result<usize>{
  assert_eq!(*r,17);assert_eq!(n,EXPECTED);assert!(replace);stage(3)?;
  OUT.with(|v|v.replace(b.to_vec()));Ok(b.len())
 }
}
macro_rules! load {($value:expr)=>{{
 INPUT.with(|v|v.replace(Some($value)));
 prepare(&volume::Lease{root:11,binding:volume::Binding},Path::new("store"),[5;16],AdmittedApp)
}}}
'''


def store_source(which, kib):
    src = (ACTIVITY / f"app_{which}.rs").read_text()
    return (FRESH_COUNTER + STORE +
            f'const EXPECTED:&[u8]=b"quickcore-{which}";const LIMIT:usize={kib}*1024;\n' +
            src[src.index("const RECORD:"):].replace("pub(super) fn prepare", "fn prepare"))


class CoreEdges(unittest.TestCase):
    def test_components(self):
        pilot(store_source("components", 80) + r'''
fn main(){
 let mut bytes=b"app\n".to_vec();bytes.extend_from_slice("Ö 1\n".repeat(1000).as_bytes());
 let ptr=bytes.as_ptr();
 let (states,save)=load!(Ok(bytes)).unwrap();
 assert_eq!(states,"Ö 1\n".repeat(1000));
 for v in [b"app2\nOther 1".as_slice(),b"app",b"app\n",b""]{
  assert!(load!(Ok(v.to_vec())).unwrap().0.is_empty());
 }
 assert!(load!(Err(io::ErrorKind::NotFound.into())).unwrap().0.is_empty());
 assert_eq!(load!(Err(io::ErrorKind::Other.into())).err().unwrap().kind(),io::ErrorKind::Other);
 for v in [b"app\n\xff".as_slice(),b"other\n\xff"]{
  assert_eq!(load!(Ok(v.to_vec())).err().unwrap().kind(),io::ErrorKind::InvalidData);
 }
 for fail in [1,2,3,0]{
  FAIL.with(|v|v.set(fail));
  assert_eq!(save("Ö 2").err().map(|e|e.kind()),(fail!=0).then_some(io::ErrorKind::PermissionDenied));
  assert_eq!(EVENTS.with(Cell::take),[123,1,12,123][fail]);
  if fail!=0{assert!(OUT.with(|v|v.borrow().is_empty()))}
 }
 assert_eq!(OUT.with(|v|v.take()),"app\nÖ 2".as_bytes());
 assert_eq!(states.as_ptr(),ptr,"component payload cloned");
}
''')

    def test_documents(self):
        pilot(store_source("documents", 256) + r'''
fn main(){
 let Documents(kept,save)=load!(Ok(b"app\nraw\xff".to_vec())).unwrap();
 assert_eq!(kept,b"raw\xff");
 assert!(load!(Ok(b"apps\nother".to_vec())).unwrap().0.is_empty());
 assert!(load!(Err(io::ErrorKind::NotFound.into())).unwrap().0.is_empty());
 assert_eq!(load!(Err(io::ErrorKind::Other.into())).err().unwrap().kind(),io::ErrorKind::Other);
 let data=vec![7;LIMIT-3];
 for fail in [1,2,3]{
  FAIL.with(|v|v.set(fail));
  let slice=if fail==3{&data[..1]}else{&data[..]};
  assert_eq!(save(slice).unwrap_err().kind(),io::ErrorKind::PermissionDenied);
  assert_eq!(EVENTS.with(Cell::take),[0,1,12,123][fail]);
 }
 FAIL.with(|v|v.set(0));
 FRESH.store(0,Relaxed);let result=save(&data);let cost=FRESH.load(Relaxed);
 assert_eq!(result.unwrap_err().kind(),io::ErrorKind::QuotaExceeded);
 assert_eq!(EVENTS.with(Cell::take),12);assert!(OUT.with(|v|v.borrow().is_empty()));
 for body in [&data[..LIMIT-4],&data[..0]]{
  save(body).unwrap();assert_eq!(EVENTS.with(Cell::take),123);
  assert_eq!(OUT.with(|v|v.take()),[b"app\n".as_slice(),body].concat());
 }
 assert_eq!(cost,0,"extra allocation on denied record");
}
''')

    def test_release(self):
        source = (SRC / "release.rs").read_text().split("#[cfg(test)]")[0]
        source = source[source.index("pub(crate) fn valid"):]
        pilot(FRESH_COUNTER + source + r'''
fn main(){
 let mut allocations=0;
 let mut check=|s:&str,want:bool|{
  FRESH.store(0,Relaxed);let ok=valid(s);allocations+=FRESH.load(Relaxed);
  assert_eq!(ok,want,"{s}");
 };
 for token in ["0","1","10","18446744073709551615","18446744073709551616","00","01",
     "","-1","+1","0.0"," 1","1 ","1\n","1\0","١","１"]{
  let canonical=token.parse::<u64>().is_ok_and(|n|n.to_string()==token);
  for at in 0..4{
   let mut fields=["1";4];fields[at]=token;
   check(&format!("{}.{}.{}+{}",fields[0],fields[1],fields[2],fields[3]),
    canonical&&(at!=3||token!="0"));
  }
 }
 for bad in ["1.2.3","1.2+1","1.2.3.4+1","1.2.3+1+1","++",""]{check(bad,false)}
 assert_eq!(label("0.0.0+42"),"0.0.0 (build 42)");
 let hook=std::panic::take_hook();
 std::panic::set_hook(Box::new(|_|{}));
 let p=std::panic::catch_unwind(||label("bad")).unwrap_err();
 std::panic::set_hook(hook);
 assert_eq!(p.downcast_ref::<&str>(),Some(&"invalid Aether release identifier"));
 assert_eq!(allocations,0,"canonical release check allocated");
}
''')

    def test_base_path(self):
        source = (SRC / "subsystems/environment/manifest.rs").read_text()
        pilot(FRESH_COUNTER + function(source, "base_path").replace("pub(super) ", "") + r'''
fn reference(path:&str)->bool{
 let p=path.split('/').collect::<Vec<_>>();
 (2..=3).contains(&p.len())&&p[0]=="package"&&p.last().unwrap().ends_with(".apk")
 &&p.iter().all(|s|(1..=64).contains(&s.len())&&!s.starts_with('.')&&!s.ends_with('.')
    &&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b"._-".contains(&b)))
}
fn main(){
 let mut cost=0;
 let mut check=|p:&str|{
  FRESH.store(0,Relaxed);let got=base_path(p);cost+=FRESH.load(Relaxed);
  assert_eq!(got,reference(p),"{p}");
 };
 let mut tokens=vec!["","package","a","a.apk","A.apk","é.apk","x...apk","-9_.apk",".apk",
  ".a","a.","..","/","a\\b","a\0.apk","e\n.apk"];
 let edges=[60,61,64,65].map(|n|"a".repeat(n));
 tokens.extend(edges.iter().map(String::as_str));
 for a in tokens.iter(){
  check(a);check(&format!("package/{a}.apk"));
  for b in tokens.iter(){
   check(&format!("{a}/{b}"));check(&format!("package/{a}/{b}"));
   check(&format!("package/{a}/{b}/extra.apk"));
  }
 }
 check(&"/".repeat(64000));
 assert_eq!(cost,0,"path component vector allocated");
}
''')

    def test_dispatch(self):
        src = function((SRC / "main.rs").read_text(), "main")
        src = src.replace("fn main(", "fn dispatch(").replace("std::env::args_os()", "inputs()")
        body = r'''
use std::ffi::OsString;
use std::cell::{Cell,RefCell};
use std::os::unix::ffi::OsStringExt;
type ExitCode=u8;
thread_local!{
 static ARGS:RefCell<Vec<OsString>>=RefCell::new(vec![]);
 static LOG:Cell<usize>=const{Cell::new(0)};
 static READS:Cell<usize>=const{Cell::new(0)};
}
fn inputs()->std::vec::IntoIter<OsString>{
 READS.with(|n|n.set(n.get()+1));ARGS.with(|v|v.borrow().clone().into_iter())
}
fn mark(i:usize){LOG.with(|n|n.set(n.get()*10+i));}
mod aether{
 use super::*;
 pub fn run_window(args:impl IntoIterator<Item=OsString>)->u8{
  assert_eq!(args.into_iter().collect::<Vec<_>>(),ARGS.with(|v|v.borrow()[2..].to_vec()));
  mark(2);2
 }
 pub mod alloc_profile{pub fn init(){crate::mark(1)}pub fn finish(){crate::mark(7)}}
 pub mod activity{
  pub mod startup{pub fn entry()->u8{crate::mark(3);11}}
  pub fn runtime_root(){crate::mark(4)}
 }
}
mod hosted{pub fn run()->u8{crate::mark(5);5}}
mod interfaces{pub mod cli{
 pub fn run(#[cfg(feature="keystore")] x:u8)->u8{
  #[cfg(feature="keystore")]assert_eq!(x,11);
  crate::mark(6);6
 }
}}
''' + src + r'''
fn main(){
 let window=cfg!(feature="rust-window");let keys=cfg!(feature="keystore");
 let mut extra=0;
 for mode in ["","__window","__hosted","__windowx","__hostedx"," ","foreign","absent"]{
  for long in [false,true]{
   let mut args=vec![OsString::from("program")];
   if mode!="absent"{
    args.push(if mode=="foreign"{OsString::from_vec(vec![255])}else{mode.into()});
    if long{args.extend(["__hosted".into(),OsString::from_vec(vec![255]),"".into()])}
   }
   ARGS.with(|v|v.replace(args));
   let (code,events)=if window&&mode=="__window"{(2,12)}
     else if keys&&mode=="__hosted"{(5,1345)}
     else if keys{(6,13467)}else{(6,167)};
   assert_eq!(dispatch(),code);assert_eq!(LOG.with(Cell::take),events);
   let n=READS.with(Cell::take);
   if window||keys{assert!(n>=1);extra+=n-1}else{assert_eq!(n,0)}
  }
 }
 assert_eq!(extra,0,"recreated argument iterator in dispatch");
}
'''
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            (directory / "dispatch.rs").write_text(body)
            for features in [(), ("keystore", "bundled-runtime"), ("rust-window",),
                             ("keystore", "bundled-runtime", "rust-window")]:
                command = ["rustc", "--edition", "2024", "-Adead_code", "dispatch.rs"]
                for feature in ("alloc-profile", *features):
                    command.extend(["--cfg", f'feature="{feature}"'])
                subprocess.run(command, cwd=directory, check=True)
                subprocess.run(["./dispatch"], cwd=directory, check=True)
