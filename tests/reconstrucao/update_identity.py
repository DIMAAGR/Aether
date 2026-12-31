"""Run the installation decision on invented receipts, with no APK, OS lock or disk I/O."""
import unittest

from .container_source import FACADE, container_package_source, container_source
from .constant_modules import CORE
from .selecao import pilot


def fragment(text, start, end):
    at = text.index(start)
    return text[at:text.index(end, at)]


def decision():
    source = container_source("publication") + "\n" + FACADE.read_text()
    # Retain both route choices and all admission/locking decisions under review.
    # Constructors stand in for parsing and the unrelated launcher side effects.
    approval = container_source("approval")
    silent = approval[approval.index("pub(super) fn silent_update_from_store("):]
    silent = silent.replace("pub(super) fn", "fn")
    install = fragment(source, "pub fn install_with_options(", "    let admitted =")
    install += r'''
    let identity = (vec!["test".into()], Vec::new());
    assert!(signature.is_some());
    assert_eq!(inventory.manifest.package,"app");
    event("profile");
'''
    install += fragment(source, "    let home = home()?;\n    let undone", '    println!(\n        "Pasta instalada')
    install += 'event("post"); Ok(true)\n}\n'
    update = fragment(source, "fn update_in_place(", "    let next_gen =")
    update += r'''
    assert_eq!(apks.bytes, &[1]);
    assert_eq!(apks.splits,&[2,3]);
    assert_eq!(apks.inventory.sha256,"1");
    assert_eq!(parent.0,0);
    assert_eq!(dir.0.0,10);
    assert_eq!(new_source,Some(store()));
    event("publish");
    if case("publish-error"){return Err(ErrorKind::Other.into())}
    Ok(())
}
'''
    ordinary = fragment(source, "fn publish_with_options(", "    let installed_at = std")
    ordinary += 'assert_eq!(apks.inventory.sha256,"1"); let _ = &mut step; event("create"); Ok(())\n}\n'
    special = ""
    if "struct SilentTarget {" in source:
        special = fragment(source, "struct SilentTarget {", "fn update_in_place(")
    return (CORE + "use crate::core::constants::paths::APPLICATION_SUPPORT;\n"
            + MOCK + container_package_source() + special + update + ordinary + silent + install)


MOCK = r'''
use std::{cell::RefCell,io::{self,ErrorKind},path::Path};
const PLACE:&str="test";
struct Step;
type Lineage=Vec<(String,u32)>;
type Metadata=u64;
mod android{pub mod activity{pub mod authority{
 #[derive(Debug,PartialEq)]
 pub enum SilentUpdateOutcome{Updated{package:String},NeedsUserAction,Incompatible(String)}
}}}
use android::activity::authority::SilentUpdateOutcome as Outcome;
#[derive(Clone,Debug,PartialEq,Eq)]
struct ManifestInstallSource{initiating:Option<String>,originating:Option<String>,
 installing:Option<String>,update_owner:Option<String>,package_source:i32}
fn store()->ManifestInstallSource{
 ManifestInstallSource{initiating:Some("store".into()),originating:None,
 installing:Some("store".into()),update_owner:Some("store".into()),package_source:2}
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Details{instance:u64,generation:u32,version_code:i64,install_source:Option<ManifestInstallSource>}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Manifest{details:Option<Details>,content:u8}
#[derive(Default)]
pub struct InstallOptions{confirmed:Option<String>,allow_update:bool,install_source:Option<ManifestInstallSource>}
struct Info {package:String,version_code:Option<i64>}
struct Inventory {manifest:Info,sha256:String}
struct Signature;
struct Signers<'a>{current:&'a [String],lineage:&'a Lineage}
impl Signature{fn who(&self)->Self{Self} fn may_update(&self,_:())->bool{!case("signer")}}
impl Signers<'_>{fn may_update(&self,_:())->bool{!case("signer")}}
fn installed_signers(_:&Details){}
struct Received{bytes:Vec<u8>,inventory:Inventory,signature:Option<Signature>,splits:Vec<u8>}
impl Received{
 fn read(_:&Path)->io::Result<Self>{
  event("read");
  Ok(Self{bytes:vec![1],splits:vec![2,3],signature:(!case("unsigned")).then_some(Signature),
   inventory:Inventory{manifest:Info{package:"app".into(),version_code:Some(2)},sha256:"1".into()}})
 }
 fn complete(&self)->io::Result<()>{event("complete");Ok(())}
 fn digest(&self)->String{"set".into()}
}
#[derive(Clone,Copy)]
struct Apks<'a>{inventory:&'a Inventory,bytes:&'a [u8],splits:&'a [u8]}
impl Apks<'_>{fn are(&self,s:&Manifest)->bool{s.content==1}}
thread_local!{
 static MODE:RefCell<String>=RefCell::new(String::new());
 static TRACE:RefCell<Vec<&'static str>>=RefCell::new(Vec::new());
}
fn event(e:&'static str){TRACE.with(|v|v.borrow_mut().push(e))}
fn trace()->Vec<&'static str>{TRACE.with(|v|v.borrow().clone())}
fn count(e:&str)->usize{trace().into_iter().filter(|x|*x==e).count()}
fn reset(c:&str){MODE.with(|v|*v.borrow_mut()=c.into());TRACE.with(|v|v.borrow_mut().clear())}
fn case(c:&str)->bool{MODE.with(|v|v.borrow().trim_start_matches("same-")==c)}
fn same()->bool{MODE.with(|v|v.borrow().starts_with("same-"))}
fn package_name(p:&str)->bool{p=="app"}
fn sha256_hex(b:&[u8])->String{assert_eq!(b,[1]);"1".into()}
fn home()->io::Result<()>{Ok(())}
#[derive(Debug)]struct File(u64);
impl File{fn metadata(&self)->io::Result<Metadata>{Ok(self.0)}}
fn root(_:&(),create:bool)->io::Result<File>{
 event(if create{"root-create"}else{"root"});
 if case("no-root"){return Err(ErrorKind::NotFound.into())}Ok(File(0))
}
fn located(_:&str)->io::Result<File>{
 event("initial");
 if case("absent"){Err(ErrorKind::NotFound.into())}else{Ok(File(10))}
}
fn locate(_:&File,_:&str)->io::Result<File>{
 event("locate");
 if case("missing"){return Err(ErrorKind::NotFound.into())}
 if case("denied"){return Err(ErrorKind::PermissionDenied.into())}
 Ok(File(if case("other-dir"){20}else{10}))
}
fn versioned_receipt(_:&File,_:&str)->io::Result<(Manifest,Metadata)>{
 let first=count("receipt")==0 && count("initial")==1;
 event("receipt");
 if !first && case("parse"){return Err(ErrorKind::InvalidData.into())}
 let mut src=store();
 if case("installer"){src.update_owner=None}
 if case("owner"){src.installing=None}
 if case("foreign")||(!first&&case("revoked")){src.update_owner=None;src.installing=None}
 let details=Details{instance:if !first&&case("instance"){2}else{1},
  generation:if !first&&case("generation"){2}else{1},
  version_code:if case("older"){3}else{1},install_source:Some(src)};
 Ok((Manifest{details:(!case("legacy")).then_some(details),content:if !first&&case("content"){3}else if same(){1}else{0}},
 if !first&&case("version"){8}else{7}))
}
fn receipt(f:&File,p:&str)->io::Result<Manifest>{versioned_receipt(f,p).map(|x|x.0)}
fn busy(e:io::Error)->io::Error{e}
fn recover(_:&File){event("recover")}
fn check_stored(_:&File,_:&Manifest)->io::Result<()>{event("check");Ok(())}
fn remember(_:&File,_:&str,_:&File)->io::Result<()>{event("remember");Ok(())}
mod files{
 use super::*;
 pub fn same_directory(a:&Metadata,b:&Metadata)->bool{event("directory");a==b}
 pub fn same_version(a:&Metadata,b:&Metadata)->io::Result<()>{
  event("version");if a!=b{Err(ErrorKind::InvalidData.into())}else{Ok(())}
 }
}
struct Held(File);
impl Held{
 fn exclusive(f:File)->io::Result<Self>{event("exclusive");if case("busy"){return Err(ErrorKind::WouldBlock.into())}Ok(Self(f))}
 fn shared(f:File)->io::Result<Self>{event("shared");Ok(Self(f))}
}
impl Drop for Held{fn drop(&mut self){event("unlock")}}
mod environment{
 use super::*;
 pub struct Volume;
 impl Drop for Volume{fn drop(&mut self){event("unvolume")}}
 pub fn hold_app(_:&File)->io::Result<Volume>{
  event("volume");if case("volume-error"){return Err(ErrorKind::WouldBlock.into())}Ok(Volume)
 }
}
fn invoke(mode:&str)->io::Result<Outcome>{reset(mode);silent_update_from_store(Path::new("invented"),"store",2)}
fn ok(result:io::Result<Outcome>){assert_eq!(result.unwrap(),Outcome::Updated{package:"app".into()})}
fn stopped(){
 for action in ["publish","create","remember","post"]{assert_eq!(count(action),0,"{action} in {:?}",trace())}
}
'''


class UpdateIdentity(unittest.TestCase):
    def test_received_once(self):
        pilot(decision() + r'''
fn main(){
 for mode in ["foreign","absent","legacy"]{assert_eq!(invoke(mode).unwrap(),Outcome::NeedsUserAction);stopped()}
 for mode in ["unsigned","older","signer"]{assert!(matches!(invoke(mode),Ok(Outcome::Incompatible(_))));stopped()}
 for mode in ["owner","installer","ok"]{
  ok(invoke(mode));assert_eq!(count("complete"),1);assert_eq!(count("publish"),1);
  assert_eq!(count("read"),1,"received was reconstructed");
 }
}
''')

    def test_existing_only(self):
        pilot(decision() + r'''
fn main(){
 for mode in ["missing","other-dir","same-other-dir","same-missing","no-root"]{
  assert_eq!(invoke(mode).unwrap(),Outcome::NeedsUserAction,"{mode} {:?}",trace());stopped();
  assert_eq!(count("root-create"),0);
 }
 for (case,kind) in [("parse",ErrorKind::InvalidData),("denied",ErrorKind::PermissionDenied)]{
  assert_eq!(invoke(case).unwrap_err().kind(),kind);stopped();
 }
}
''')

    def test_receipt_identity(self):
        pilot(decision() + r'''
fn main(){
 for mode in ["revoked","generation","instance","version","content"]{
  for prefix in ["","same-"]{
   let m=format!("{prefix}{mode}");
   assert_eq!(invoke(&m).unwrap(),Outcome::NeedsUserAction,"{m} {:?}",trace());stopped();
   assert_eq!(count("unlock"),1);
  }
 }
}
''')

    def test_lock_lifetime(self):
        pilot(decision() + r'''
fn main(){
 for m in ["busy","volume-error"]{
  assert_eq!(invoke(m).unwrap_err().kind(),ErrorKind::WouldBlock);stopped();
  assert_eq!(count("unlock"),usize::from(m=="volume-error"));
 }
 assert_eq!(invoke("publish-error").unwrap_err().kind(),ErrorKind::Other);
 assert_eq!(count("publish"),1);assert_eq!(count("unlock"),1);assert_eq!(count("unvolume"),1);assert_eq!(count("post"),0);
 for mode in ["same-ok","ok"]{
  ok(invoke(mode));
  let actual=trace().into_iter().filter(|e|!matches!(*e,"read"|"initial"|"complete"|"profile"|"root"|"recover")).collect::<Vec<_>>();
  let want=if same(){vec!["receipt","shared","locate","directory","receipt","version","check","remember","unlock","post"]}
   else{vec!["receipt","exclusive","locate","directory","volume","receipt","version","publish","unvolume","unlock","post"]};
  assert_eq!(actual,want);
 }
}
''')

    def test_explicit_routes(self):
        pilot(decision() + r'''
fn main(){
 for (mode,action) in [("missing","create"),("ok","publish"),("same-ok","remember")]{
  reset(mode);
  let options=InstallOptions{confirmed:Some("set".into()),allow_update:true,install_source:Some(store())};
  assert!(install_with_options(Path::new("invented"),options).unwrap());
  assert_eq!(count(action),1);assert_eq!(count("post"),1);assert_eq!(count("read"),1);
 }
 reset("ok");
 let options=InstallOptions{confirmed:Some("other".into()),..Default::default()};
 assert_eq!(install_with_options(Path::new("invented"),options).unwrap_err().kind(),ErrorKind::InvalidData);
 assert_eq!(count("complete"),0);stopped();
}
''')
