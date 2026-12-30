"""Synthetic PackageInstaller records. No APK, Binder service or session directory."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function
from .constant_modules import pilot

ANDROID = ROOT / "src/subsystems/android"
SRC = (ANDROID / "activity/authority/package_installer.rs").read_text()
WIRE = (ANDROID / "binder/wire.rs").read_text()
BUNDLE = ((ANDROID / "binder/bundle/objects.rs").read_text()
          + (ANDROID / "binder/bundle/validation.rs").read_text().replace("pub(super) fn ", "fn "))


def region(text, start, stop):
    first = text.index(start)
    return text[first:text.index(stop, first)]


def method(text, name):
    first = text.index("fn " + name + "(")
    return text[first:text.index("\n    }", first) + 6]


WRITER = r'''
const TYPE_HANDLE:u32=0x7368_2a85;
const INTERFACE_HEADER:u32=0x5359_5354;
''' + region(WIRE, "#[derive(Default)]\npub(crate) struct Writer", "\n#[cfg(test)]")

SESSIONS = r'''
use std::collections::BTreeMap;
struct Params{app_package_name:Option<String>}
struct Session{id:i32,params:Params,status_receiver:Option<u64>}
struct Installer{sessions:BTreeMap<i32,Session>}
struct Authority{installer:Installer, sent:Vec<(Option<u64>,Option<Intent>)>}
fn example(receiver:Option<u64>,pkg:Option<&str>)->Authority{
 let params=Params{app_package_name:pkg.map(String::from)};
 let session=Session{id:31,params,status_receiver:receiver};
 Authority{installer:Installer{sessions:BTreeMap::from([(31,session)])},sent:Vec::with_capacity(4)}
}
impl Authority{
 fn send_status(&mut self,r:Option<u64>,f:Option<Intent>){self.sent.push((r,f))}
'''


class InstallerSnapshots(unittest.TestCase):
    def test_slice(self):
        pilot(FRESH_COUNTER + WRITER + r'''
struct Session{installer_package:String,id:i32}
impl Session{
''' + method((ANDROID / "activity/authority/package_installer/session.rs").read_text(), "belongs_to") + r'''
fn write_info(&self,w:&mut Writer){w.i32(self.id);}}
static PASSES:AtomicUsize=AtomicUsize::new(0);
struct Sessions(Vec<Session>);
impl Sessions{
 fn values(&self)->std::slice::Iter<'_,Session>{PASSES.fetch_add(1,Relaxed);self.0.iter()}
}
struct Installer{sessions:Sessions}
impl Installer{
''' + method((ANDROID / "activity/authority/package_installer/registry.rs").read_text(), "write_session_slice") + r'''
}
fn main(){
 let mut extra=0;
 for (n,filter) in [(0,0),(2,0),(3,1),(32,2),(32,1)]{
  let items=(1..=n).map(|id|Session{id,installer_package:
     if filter==0||id%filter!=0{"other"}else{"caller"}.to_owned()}).collect::<Vec<_>>();
  let mut expected=Writer::default();
  let count=if filter==0{0}else{n/filter};
  expected.i32(0).i32(1).i32(count);
  if count>0{
   expected.string("android.content.pm.PackageInstaller$SessionInfo");
   for id in 1..=count{expected.i32(1).i32(id*filter);}
  }
  let mut w=Writer::default();w.i32(0);
  let installer=Installer{sessions:Sessions(items)};
  FRESH.store(0,Relaxed);PASSES.store(0,Relaxed);
  installer.write_session_slice(&mut w,"caller");
  extra+=FRESH.load(Relaxed);
  assert_eq!(PASSES.load(Relaxed),1);
  assert_eq!(w.bytes,expected.bytes);
 }
 assert_eq!(extra,0);
}
''')

    def test_status(self):
        pilot(FRESH_COUNTER + WRITER + r'''
use std::io::{self,ErrorKind};
''' + function(WIRE,"invalid") +
        region(WIRE,"#[derive(Clone)]\npub(crate) struct Reader", "    /// " + chr(96) + "Parcel.writeString8") +
        method(WIRE,"i32") + r'''
}
mod android{pub mod binder{pub mod bundle{
 use super::super::super::*;
 const MAGIC:i32=0x4C44_4E42;
 pub struct PrivateExtras(pub Vec<u8>);
''' + region(BUNDLE,"pub(crate) fn envelope","/// The texts") + r'''
 impl PrivateExtras{
  fn from_field(r:&Reader,data:&[u8])->io::Result<Self>{
    assert!(r.objects.is_empty());
    if data.len()>1024{return Err(invalid())}
    Ok(Self(data.to_vec()))
  }
  pub(crate) ''' + method(BUNDLE,"read") +
        " pub(crate) " + method(BUNDLE,"from_body_with_objects") + r'''
 }
}}}
use android::binder::bundle::PrivateExtras;
#[derive(Default)]struct Intent{extras:Option<PrivateExtras>,other:bool}
''' + region(SRC,"const EXTRA_SESSION_ID","const PRE_APPROVAL_NOT_AVAILABLE") +
        function((ANDROID / "activity/authority/package_installer/protocol.rs").read_text().replace(
            "pub(in super::super) fn ", "fn "), "status_fill_intent") + r'''
fn main(){
 let mut extra=0;
 let large="x".repeat(1000);
 for msg in [None,Some(""),Some("π 🍃"),Some(large.as_str())]{
  for pkg in [None,Some("synthetic.app")]{
   for pre in [None,Some(-129)]{
    let mut reference=Writer::default();
    reference.i32(2+msg.is_some() as i32+pkg.is_some() as i32+2*pre.is_some() as i32)
      .string(EXTRA_SESSION_ID).i32(1).i32(5).string(EXTRA_STATUS).i32(1).i32(3);
    for (key,value) in [(EXTRA_STATUS_MESSAGE,msg),(EXTRA_PACKAGE_NAME,pkg)]{
     if let Some(text)=value{reference.string(key).i32(0).string(text);}
    }
    if let Some(code)=pre{reference.string(EXTRA_LEGACY_STATUS).i32(1).i32(code)
      .string(EXTRA_PRE_APPROVAL).i32(9).i32(1);}
    FRESH.store(0,Relaxed);
    let actual=status_fill_intent(5,3,msg,pkg,pre);
    let cost=FRESH.load(Relaxed);
    if reference.bytes.len()>1024{assert!(actual.is_none());extra+=cost.saturating_sub(1);}
    else{
     assert_eq!(actual.unwrap().extras.unwrap().0,reference.bytes);
     extra+=cost.saturating_sub(2);
    }
   }
  }
 }
 assert_eq!(extra,0);
}
''')

    def test_delivery(self):
        pilot(FRESH_COUNTER + r'''
#[derive(Debug,PartialEq)]struct Intent(i32);
fn status_fill_intent(id:i32,status:i32,msg:Option<&str>,pkg:Option<&str>,pre:Option<i32>)->Option<Intent>{
 assert_eq!((id,msg,pre),(31,Some("msg"),None));
 assert_eq!(pkg,if status==1{None}else{Some("caller")});
 (status!=3).then_some(Intent(status))
}
''' + "impl Session{\n" + method(SRC,"delivery") + "\n}" + SESSIONS + method(SRC,"deliver_status") + r'''
}
fn main(){
 let mut cost=0;
 for receiver in [None,Some(11)]{
  for status in [1,2,3]{
   let mut a=example(receiver,if status==1{None}else{Some("caller")});
   FRESH.store(0,Relaxed);
   a.deliver_status(32,status,Some("msg"));a.deliver_status(31,status,Some("msg"));
   cost+=FRESH.load(Relaxed);
   if receiver.is_none(){assert!(a.sent.is_empty());}
   else{assert_eq!(a.sent,[(receiver,(status!=3).then_some(Intent(status)))]);}
  }
 }
 assert_eq!(cost,0);
}
''')

    def test_question(self):
        pilot(FRESH_COUNTER + WRITER + r'''
static BUILT:AtomicUsize=AtomicUsize::new(0);
const EXTRA_SESSION_ID:&str="id"; const CONFIRM_INSTALL:&str="confirm";const INSTALLER_PACKAGE:&str="installer";
struct Reader<'a>(&'a[u8]);impl<'a>Reader<'a>{fn new(b:&'a[u8])->Self{Self(b)}}
struct PrivateExtras(i32);
impl PrivateExtras{fn read(r:&mut Reader)->std::io::Result<Option<Self>>{
 Ok(Some(Self(i32::from_le_bytes(r.0.try_into().unwrap()))))
}}
enum Reply{Integer(i32)}
mod bundle{use super::*;pub fn write(w:&mut Writer,pairs:Vec<(&str,Reply)>){
 BUILT.fetch_add(1,Relaxed);assert_eq!(pairs.len(),1);
 let (key,Reply::Integer(id))=pairs[0];assert_eq!(key,"id");w.i32(id);
}}
#[derive(Default)]struct Intent{action:Option<String>,package:Option<String>,extras:Option<PrivateExtras>}
fn question_fill_intent(id:i32,q:&Intent)->Option<Intent>{
 assert!(matches!(id,31|32));assert_eq!(q.action.as_deref(),Some("confirm"));
 assert_eq!(q.package.as_deref(),Some("installer"));assert_eq!(q.extras.as_ref().unwrap().0,id);
 Some(Intent::default())
}
''' + SESSIONS + method(SRC,"deliver_question") + r'''
}
fn main(){
 for receiver in [None,Some(11)]{
  let mut a=example(receiver,None);
  a.deliver_question(32);a.deliver_question(31);
  assert_eq!(a.sent.len(),2);
  assert!(a.sent[0].0.is_none());
  assert_eq!(a.sent[1].0,receiver);
  if receiver.is_some(){assert!(a.sent[1].1.is_some())}
 }
 assert_eq!(BUILT.load(Relaxed),1);
}
''')

    def test_staging(self):
        pilot(FRESH_COUNTER + r'''
use std::{io,path::{Path,PathBuf},collections::BTreeMap};
const STAGING_PREFIX:&str="aether-pi-";const FIRST_SESSION_NODE:u64=100;
static FAIL:AtomicUsize=AtomicUsize::new(0);
static CREATED:AtomicUsize=AtomicUsize::new(0);
fn now_millis()->i64{12}
mod platforms{pub mod process{use super::super::*;
 pub fn entropy(bytes:&mut [u8])->io::Result<()>{
  if FAIL.load(Relaxed)==1{return Err(io::ErrorKind::Interrupted.into())}
  bytes.copy_from_slice(&[0,1,9,10,15,16,99,128,175,196,240,255]);Ok(())
 }
}}
struct DirBuilder;
impl DirBuilder{
 fn new()->Self{Self}
 fn mode(self,mode:u32)->Self{assert_eq!(mode,0o700);self}
 fn create(self,p:&Path)->io::Result<()>{
  CREATED.fetch_add(1,Relaxed);
  assert_eq!(p,Path::new("inert/aether-pi-17-0001090a0f106380afc4f0ff"));
  if FAIL.load(Relaxed)==2{return Err(io::ErrorKind::AlreadyExists.into())}
  Ok(())
 }
}
struct SessionParams;struct FileBridge;
''' + region(SRC,"struct Session {","impl Session {") + "impl Session{\n" +
        method(SRC,"create") + r'''
}
fn main(){
 let make=||Session::create(17,String::new(),None,2,SessionParams,Path::new("inert"));
 FAIL.store(1,Relaxed);assert_eq!(make().err().unwrap().kind(),io::ErrorKind::Interrupted);
 assert_eq!(CREATED.load(Relaxed),0);
 FAIL.store(2,Relaxed);assert_eq!(make().err().unwrap().kind(),io::ErrorKind::AlreadyExists);
 FAIL.store(0,Relaxed);FRESH.store(0,Relaxed);
 let session=make().unwrap();let cost=FRESH.load(Relaxed);
 assert_eq!(CREATED.load(Relaxed),2);assert_eq!(session.node,117);
 assert!(cost<=3,"fresh allocations: {cost}");
}
''')
