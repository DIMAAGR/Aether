"""No APK, account, verification service, signature material or real policy data."""
from pathlib import Path
import subprocess
import tempfile
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot

CORE = ROOT / "src/core/app"
ADMIT = (CORE / "admission_check.rs").read_text()
OTHER = (CORE / "activity/visual/neighbors/mod.rs").read_text()


class AdmissionNeighbors(unittest.TestCase):
    def test_sdk(self):
        pilot(FRESH_COUNTER + function(ADMIT, "sdk_level") + r'''
fn main(){
 let mut cost=0;
 for n in 0..=u16::MAX{
  let s=n.to_string();
  FRESH.store(0,Relaxed);
  let answer=sdk_level(&s);
  cost+=FRESH.load(Relaxed);
  assert_eq!(answer,(n!=0).then_some(n));
  assert_eq!(sdk_level(&format!("+{n}")),None);
  assert_eq!(sdk_level(&format!("0{n}")),None);
 }
 for bad in ["","0","-1"," 35","35 ","35\n","3_5","3.5","３５","٣٥","65536","1\0","99999999999"]{
  assert_eq!(sdk_level(bad),None);
 }
 assert_eq!(cost,0);
}
''')

    def test_reserved(self):
        pilot(FRESH_COUNTER + r'''
struct AdmittedApp;
impl AdmittedApp{
 fn all()->impl Iterator<Item=Self>{std::iter::once(Self)}
 fn package(&self)->&str{"local.app"} fn stem(&self)->&str{"local"}
}
static CALLS:AtomicUsize=AtomicUsize::new(0);
mod android{pub mod package{pub mod microg{
 use super::super::super::*;
 pub fn is_official_microg_companion(p:&str,s:&str)->bool{
  CALLS.fetch_add(1,Relaxed);p=="com.android.mock"&&s=="first"
 }
 pub fn is_play_store(p:&str,s:&str)->bool{
  CALLS.fetch_add(10,Relaxed);p=="com.android.mock"&&s=="second"
 }
}}}
''' + function(ADMIT,"reserved_install_package_for").replace("pub(super) ","") + r'''
fn main(){
 let mut cost=0;
 for p in ["android","ANDROID","aNdroId.","android.x","androidx","com.android",
  "COM.ANDROID.X","com.androidÉ","com.android.mock","dev.aether","DEV.AETHER.",
  "dev.aetherx","dev.aether.X","dev.æther","a🍃a🍃","loCAL","LOCAL.APP","LOCAL.APP.X",""]{
  for s in [None,Some("first"),Some("second"),Some("ignored")]{
   let special=p=="com.android.mock"&&matches!(s,Some("first"|"second"));
   let folded=p.to_ascii_lowercase();
   let expected=!special&&(["dev.aether","android","com.android"].iter().any(|x|
    folded==*x||folded.starts_with(&format!("{x}.")))||matches!(folded.as_str(),"local"|"local.app"));
   CALLS.store(0,Relaxed);FRESH.store(0,Relaxed);
   let got=reserved_install_package_for(p,s);
   cost+=FRESH.load(Relaxed);
   assert_eq!(got,expected,"{p:?} {s:?}");
   assert_eq!(CALLS.load(Relaxed),if s.is_none(){0}else if special&&s==Some("first"){1}else{11});
  }
 }
 assert_eq!(cost,0);
}
''')

    def test_identity(self):
        source = r'''
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static EQ:AtomicUsize=AtomicUsize::new(0);
static MARK:AtomicUsize=AtomicUsize::new(0);
static BLOCK:AtomicUsize=AtomicUsize::new(0);
static STAGE:AtomicUsize=AtomicUsize::new(0);
struct Tag(u8);
impl PartialEq for Tag{fn eq(&self,o:&Self)->bool{EQ.fetch_add(1,Relaxed);self.0==o.0}}
mod signature{pub struct VerifiedSignature{pub sha256:super::Tag}}
struct Inventory{sha256:Tag}
#[derive(Debug,PartialEq)]enum FailureClass{Rejected,Host}
#[derive(Debug,PartialEq)]struct Preflight(u8);
mod platforms{pub mod stages{pub fn timed_bytes<T>(n:&str,b:u64,f:impl FnOnce()->T)->T{
 assert_eq!((n,b),("select.inspect",1));
 super::super::STAGE.fetch_add(1,super::super::Relaxed);f()
}}}
mod doctor{
 use super::*;
 pub type Finding = u8;
 pub fn check_bytes_with_digest(b:&[u8],hint:Option<&str>)->Result<(Inventory,Vec<u8>),&'static str>{
  assert_eq!(hint,Some("hint"));
  if b[0]==0{return Err("inspect")}
  Ok((Inventory{sha256:Tag(b[0])},if b[0]==2{vec![1]}else{vec![]}))
 }
}
// These doubles are intentionally unused in the no-cache build.
#[cfg_attr(not(feature="keystore"),allow(dead_code))]
fn blocking(v:&[u8])->impl Iterator<Item=&u8>{BLOCK.fetch_add(1,Relaxed);v.iter()}
mod package{pub mod contents{use super::super::*;
#[cfg_attr(not(feature="keystore"),allow(dead_code))]
pub fn remember(tag:&Tag){
 assert_eq!(tag.0,3);MARK.fetch_add(1,Relaxed);
}}}
fn report(i:Inventory,c:Vec<u8>,s:signature::VerifiedSignature)->Preflight{
 assert_eq!(i.sha256.0,s.sha256.0);assert_eq!(c.is_empty(),s.sha256.0==3);Preflight(i.sha256.0)
}
''' + function(ADMIT,"inspect_verified") + "\n" + function(ADMIT,"verified_profile_with_digest") + r'''
fn main(){
 for n in 0..=3{
  let sig=signature::VerifiedSignature{sha256:Tag(n.max(2))};
  let res=verified_profile_with_digest(&[n],sig,Some("hint"));
  match n{
   0=>assert_eq!(res,Err((FailureClass::Rejected,"inspect".into()))),
   1=>assert_eq!(res,Err((FailureClass::Host,"digests do inventário e da assinatura divergentes".into()))),
   _=>assert_eq!(res,Ok(Preflight(n))),
  }
 }
 let enabled=usize::from(cfg!(feature="keystore"));
 assert_eq!(MARK.load(Relaxed),enabled);assert_eq!(STAGE.load(Relaxed),4);
 assert_eq!((EQ.load(Relaxed),BLOCK.load(Relaxed)),(3,enabled*2));
}
'''
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "pilot.rs").write_text(source)
            for feature in [[], ["--cfg", 'feature="keystore"']]:
                with self.subTest(feature=feature):
                    subprocess.run(["rustc", "--edition", "2024", *feature, "pilot.rs"],
                                   cwd=tmp, check=True)
                    subprocess.run(["./pilot"], cwd=tmp, check=True)

    def test_opening(self):
        pilot(r'''
use std::{io,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static CLONES:AtomicUsize=AtomicUsize::new(0);
static FAIL:AtomicUsize=AtomicUsize::new(0);
static CACHE:AtomicUsize=AtomicUsize::new(0);
static ORDER:AtomicUsize=AtomicUsize::new(0);
fn step(n:usize)->Result<(),&'static str>{
 ORDER.store(ORDER.load(Relaxed)*10+n,Relaxed);
 if FAIL.load(Relaxed)==n{Err("stage")}else{Ok(())}
}
mod visual{pub const SOURCE_LIMIT:u64=4;}
mod platforms{pub mod stages{
 pub fn timed_bytes<T>(name:&str,size:u64,f:impl FnOnce()->T)->T{
  assert_eq!((name,size),("select.signature",3));f()
 }
 pub fn timed<T>(name:&str,f:impl FnOnce()->T)->T{
  assert!(matches!(name,"select.outline"|"select.contents"));f()
 }
}}
mod signature{
 #[derive(Debug)]pub struct VerifiedSignature(pub u8);
 impl Clone for VerifiedSignature{fn clone(&self)->Self{
  super::CLONES.fetch_add(1,super::Relaxed);Self(self.0)
 }}
 pub fn verify_bytes_with_digest(b:&[u8],d:&str)->Result<VerifiedSignature,&'static str>{
  assert_eq!((b,d),(&b"abc"[..],"synthetic"));super::step(1)?;Ok(VerifiedSignature(9))
 }
}
#[derive(Debug)]struct Outline{manifest:u8}
mod package{
 pub fn outline(_: &[u8],_:&str)->Result<super::Outline,&'static str>{
  super::step(2)?;Ok(super::Outline{manifest:7})
 }
 pub mod contents{use super::super::*;pub fn examined(_: &str)->bool{
  step(3).unwrap();CACHE.load(Relaxed)!=0
 }}
}
struct Preflight{signature:signature::VerifiedSignature}
fn verified_profile_with_digest(_: &[u8],s:signature::VerifiedSignature,d:Option<&str>)->Result<Preflight,((),String)>{
 assert_eq!(d,Some("synthetic"));step(4).map_err(|m|((),m.to_string()))?;
 Ok(Preflight{signature:s})
}
fn install_profile(r:&Preflight)->io::Result<()>{assert_eq!(r.signature.0,9);step(5).map_err(io::Error::other)}
fn static_profile(o:&Outline,s:&signature::VerifiedSignature)->Result<(),&'static str>{
 assert_eq!((o.manifest,s.0),(7,9));step(6)
}
fn install_rules(m:&u8,s:&signature::VerifiedSignature)->io::Result<()>{
 assert_eq!((*m,s.0),(7,9));step(7).map_err(io::Error::other)
}
''' + function(ADMIT,"inspection_size") + "\n" + function(ADMIT,"opening_profile").replace("pub(super) ","") + r'''
fn main(){
 assert!(opening_profile(b"abcde","synthetic").is_err());assert_eq!(ORDER.load(Relaxed),0);
 for cached in [0,1]{
  CACHE.store(cached,Relaxed);
  for failed in [0,1,2,4,5,6,7]{
   FAIL.store(failed,Relaxed);ORDER.store(0,Relaxed);
   let got=opening_profile(b"abc","synthetic");
   let mut expected=0;
   for n in [1,2,3,4,5,6,7]{
    if cached==1&&matches!(n,4|5){continue}
    expected=expected*10+n;if failed==n{break}
   }
   assert_eq!(ORDER.load(Relaxed),expected);
   if failed==0||cached==1&&matches!(failed,4|5){
    let (o,s)=got.unwrap();assert_eq!((o.manifest,s.0),(7,9))
   }else{
    let err=got.unwrap_err();assert_eq!(err.to_string(),"stage");
    assert_eq!(err.kind(),if failed==6{io::ErrorKind::InvalidInput}else{io::ErrorKind::Other});
   }
  }
 }
 assert_eq!(CLONES.load(Relaxed),0);
}
''')

    def test_visibility(self):
        start = OTHER.index("fn visible_packages(")
        method = OTHER[start:OTHER.index("\n    }",start)+6]
        pilot(r'''
use std::{io,collections::{BTreeSet,BTreeMap},cell::RefCell};
thread_local!{static TRACE:RefCell<Vec<String>>=RefCell::new(vec![]);}
fn record(s:String){TRACE.with(|t|t.borrow_mut().push(s))}
macro_rules! eprintln {($($x:tt)*)=>{record(format!($($x)*))}}
struct Manifest{names:Option<Vec<String>>}
struct Known{manifest:Manifest,package:String}
struct Shared{known:BTreeMap<String,bool>,callers:BTreeSet<String>,enabled:bool,all:bool}
impl Shared{
 fn own(&self)->io::Result<Known>{
  Ok(Known{manifest:Manifest{names:(!self.all).then(||container::names().map(String::from).collect())},package:"me".into()})
 }
 fn google_provider(&self)->bool{self.enabled}
 fn state(&self)->&Self{self}
}
mod package{
 use super::*;
 pub mod microg{pub const GMS_PACKAGE:&str="g";pub const COMPANION_PACKAGE:&str="p";}
 pub fn in_sight(m:&Manifest)->io::Result<Option<&[String]>>{Ok(m.names.as_deref())}
 pub fn unverified_manifest_light(f:&String)->io::Result<String>{
  record(format!("parse:{f}"));
  if matches!(f.as_str(),"bad"|"p"){return Err(io::ErrorKind::InvalidData.into())}
  Ok(f.clone())
 }
 pub fn sees(_: &Manifest,m:&String)->io::Result<bool>{
  record(format!("hint:{m}"));
  if m=="unknown"{return Err(io::ErrorKind::Unsupported.into())}
  Ok(m!="hidden")
 }
}
mod container{
 use super::*;
 pub fn names()->impl Iterator<Item=&'static str>{
  ["known","bad","hidden","unknown","me","err","guest","lost","p","g","p"].into_iter()
 }
 pub fn container_states()->io::Result<Vec<(String,())>>{
  Ok(names().map(|x|(x.to_owned(),())).collect())
 }
 pub fn base_file(name:&str)->io::Result<String>{
  record(format!("fd:{name}"));
  if matches!(name,"g"|"lost"){return Err(io::ErrorKind::NotFound.into())}
  Ok(name.into())
 }
}
struct Neighbors{shared:Shared}
impl Neighbors{
 fn visible(&self,name:&str)->io::Result<Option<()>>{
  record(format!("authorize:{name}"));
  match name{
   "err"|"p"=>Err(io::Error::other("denied")),
   "lost"|"g" if !self.shared.enabled||name=="lost"=>Ok(None),
   _=>Ok(Some(()))
  }
 }
''' + method + r'''
}
fn main(){
 let mut discarded=0;
 for enabled in [false,true]{for all in [false,true]{for hot in [false,true]{
  let mut n=Neighbors{shared:Shared{enabled,all,known:BTreeMap::from([("known".into(),false)]),
      callers:BTreeSet::from(["caller".into()])}};
  if hot{n.shared.known.insert("g".into(),true);n.shared.callers.insert("p".into());}
  let result=n.visible_packages().unwrap();
  let mut expected=vec!["bad","caller","guest","known","unknown"];
  if enabled{expected.insert(2,"g");}
  assert_eq!(result,expected);
  let mut log=TRACE.with(|t|t.take());
  let before=log.len();
  log.retain(|x|!matches!(x.as_str(),"fd:p"|"parse:p"|"fd:g"|"parse:g"));
  discarded+=before-log.len();
  assert_eq!(log,["fd:bad","parse:bad","authorize:bad","authorize:caller",
    "fd:err","parse:err","hint:err","authorize:err","neighbors: visibility of err: denied",
    "authorize:g","fd:guest","parse:guest","hint:guest","authorize:guest",
    "fd:hidden","parse:hidden","hint:hidden","authorize:known","fd:lost","authorize:lost",
    "authorize:p","neighbors: visibility of p: denied",
    "fd:unknown","parse:unknown","hint:unknown","authorize:unknown"]);
 }}}
 assert_eq!(discarded,0);
}
''')
