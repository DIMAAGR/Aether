"""Focused launcher, Settings record and host display contracts."""
import unittest

from .selecao import ROOT, function, pilot

APP = ROOT / "src/core/app"

ADMIT = r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
static PASSES:AtomicUsize=AtomicUsize::new(0);
#[derive(Clone,Copy)]
struct AdmittedApp;
impl AdmittedApp {
    fn digest(self)->&'static str{"hash"}
    fn package(self)->&'static str{"sample"}
    fn version(self)->i64{7}
    fn target_sdk(self)->i32{35}
    fn launcher(self)->&'static str{"sample.Main"}
}
mod android {pub mod package {
    use super::super::*;
    pub struct ActivityDeclaration{pub name:String,pub enabled:bool,pub is_alias:bool,pub target_activity:Option<String>}
    pub struct Declarations(pub Vec<ActivityDeclaration>);
    impl Declarations {
        pub fn iter(&self)->std::slice::Iter<'_,ActivityDeclaration>{
            PASSES.fetch_add(1,Relaxed); self.0.iter()
        }
    }
    pub struct Manifest{
        pub activity_declarations:Declarations,pub launcher_activity:Option<String>,pub package:String,
        pub version_code:Option<i64>,pub target_sdk:Option<String>,pub shared_user_id:Option<String>,
        pub bad_process:bool,
    }
    pub trait Declares {
        fn manifest(&self)->&Manifest;
        fn sha256(&self)->&str;
        fn has_native(&self,abi:Option<&str>)->bool;
    }
    pub mod app_info {
        pub fn declared_processes(m:&super::Manifest)->Result<(),&'static str>{
            if m.bad_process {Err("processo inválido")}else{Ok(())}
        }
    }
}}
use android::package::{ActivityDeclaration,Manifest,Declarations};
struct Apk(Manifest,&'static str,bool);
impl android::package::Declares for Apk{
    fn manifest(&self)->&Manifest{LOOKUPS.fetch_add(1,Relaxed);&self.0}
    fn sha256(&self)->&str{self.1}
    fn has_native(&self,abi:Option<&str>)->bool{self.2 && abi.is_none()}
}
fn declaration(name:&str)->ActivityDeclaration{
    ActivityDeclaration{name:name.into(),enabled:true,is_alias:false,target_activity:None}
}
fn fixture()->Apk{
    Apk(Manifest{activity_declarations:Declarations(vec![declaration("sample.Main")]),
        launcher_activity:Some("sample.Main".into()),package:"sample".into(),version_code:Some(7),
        target_sdk:Some("35".into()),shared_user_id:None,bad_process:false},"hash",false)
}
fn main(){
    let mut apk=fixture();
    apk.0.activity_declarations.0[0].enabled=false;
    apk.0.activity_declarations.0.push(declaration("sample.Main"));
    assert_eq!(visual_profile(&apk),Err("launcher MAIN/LAUNCHER habilitado ausente"));
    assert_eq!(admit(AdmittedApp,&apk),Err("launcher diferente do registro"));
    apk.0.target_sdk=Some("035".into());
    assert_eq!(admit(AdmittedApp,&apk),Err("targetSdkVersion diferente do registro"));
    apk.0.version_code=None;
    assert_eq!(admit(AdmittedApp,&apk),Err("versionCode diferente do registro"));
    apk.0.package="outro".into();
    assert_eq!(admit(AdmittedApp,&apk),Err("pacote diferente do registro"));
    apk.1="bad";
    PASSES.store(0,Relaxed);
    assert_eq!(admit(AdmittedApp,&apk),Err("digest fora do registro"));
    let denied=PASSES.swap(0,Relaxed);
    LOOKUPS.store(0,Relaxed);
    let mut apk=fixture();
    assert_eq!(admit(AdmittedApp,&apk),Ok(()));
    assert_eq!(PASSES.swap(0,Relaxed),1,"repeated launcher lookup");
    assert_eq!(denied,0);
    assert_eq!(LOOKUPS.load(Relaxed),1);
    apk.0.activity_declarations.0[0].is_alias=true;
    let bad=Err("alias do launcher sem Activity alvo declarada");
    assert_eq!(admit(AdmittedApp,&apk),bad);
    apk.0.activity_declarations.0[0].target_activity=Some("sample.Target".into());
    assert_eq!(admit(AdmittedApp,&apk),bad);
    apk.0.activity_declarations.0.push(declaration("sample.Target"));
    PASSES.store(0,Relaxed);
    assert_eq!(admit(AdmittedApp,&apk),Ok(()));
    assert_eq!(PASSES.load(Relaxed),2);
    assert_eq!(visual_profile(&apk),Ok("sample.Main"));
    apk.0.shared_user_id=Some("shared".into());
    apk.0.bad_process=true;apk.2=true;
    assert_eq!(admit(AdmittedApp,&apk),Err("sharedUserId"));
    apk.0.shared_user_id=None;
    assert_eq!(admit(AdmittedApp,&apk),Err("processo inválido"));
    apk.0.bad_process=false;
    assert_eq!(admit(AdmittedApp,&apk),Err("código nativo sem arm64-v8a"));
}
"""

RECORD = r"""
use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
static VECTORS:AtomicUsize=AtomicUsize::new(0);
struct Vec<T>(std::vec::Vec<T>);
impl<T> FromIterator<T> for Vec<T> {
    fn from_iter<I:IntoIterator<Item=T>>(iter:I)->Self{
        VECTORS.fetch_add(1,Relaxed);Self(iter.into_iter().collect())
    }
}
impl<T> std::ops::Deref for Vec<T> {
    type Target=[T];fn deref(&self)->&Self::Target{&self.0}
}
impl<'a,T> IntoIterator for &'a Vec<T> {
    type Item=&'a T;type IntoIter=std::slice::Iter<'a,T>;
    fn into_iter(self)->Self::IntoIter{self.0.iter()}
}
fn reference(stored:&[u8],expected:&str)->bool{
    let Some(a)=std::str::from_utf8(stored).ok().and_then(|s|s.strip_suffix('\n')) else{return false};
    let Some(b)=expected.strip_suffix('\n') else{return false};
    let (a,b)=(a.split(' ').collect::<std::vec::Vec<_>>(),b.split(' ').collect::<std::vec::Vec<_>>());
    a.len()==b.len() && a.len()>3 && a[2].parse::<u64>().is_ok()
        && a.iter().zip(&b).enumerate().all(|(i,(x,y))|i==2||x==y)
}
fn main(){
    let expected="AET1 owner 1 99 hash signer pkg Main 1\n";
    for device in ["0","+123","0009","18446744073709551615","18446744073709551616","-1","１２","x",""]{
        let row=format!("AET1 owner {device} 99 hash signer pkg Main 1\n");
        assert_eq!(same_record(row.as_bytes(),expected),reference(row.as_bytes(),expected));
    }
    let rows=[expected,"AET1 owner 1 99 hash signer pkg Main 1","AET1  owner 1 99 hash signer pkg Main 1\n",
        "AET1 owner 1 99 hash signer pkg Main 1 \n","AET1 owner 1 99 hash signer pkg Main 1\r\n",
        "AET1 owner 1 99 hash signer pkg Máin 1\n","a b 3 c\n","a b 3\n","a b 3 \n",
        "a\tb 3 4 5\n","a b 3 c d\n","a b 3  c\n","a b 3 c\n\n","\n",""];
    for a in rows {for b in rows {
        assert_eq!(same_record(a.as_bytes(),b),reference(a.as_bytes(),b),"{a:?} {b:?}");
    }}
    assert!(!same_record(b"\xff",expected));
    assert_eq!(VECTORS.load(Relaxed),0,"collected launcher fields");
}
"""


REBIND = r"""
use std::{io::{self,ErrorKind},sync::atomic::{AtomicUsize,Ordering::Relaxed},cell::RefCell};
static COPIES:AtomicUsize=AtomicUsize::new(0);
static WRITES:AtomicUsize=AtomicUsize::new(0);
static PREFIXES:AtomicUsize=AtomicUsize::new(0);
static READS:AtomicUsize=AtomicUsize::new(0);
const DENIED:ErrorKind=ErrorKind::PermissionDenied;
thread_local!{static OLD:RefCell<Option<Vec<u8>>>=RefCell::new(None);}
struct Descriptor(bool);
type File = Descriptor;
const FILE:File=Descriptor(false);
mod catalog{pub struct Entry(pub bool);}
mod private_files {
    use super::*;
    pub fn read_object(dir:&File,name:&[u8],limit:usize)->io::Result<(Vec<u8>,u64)>{
        READS.fetch_add(1,Relaxed);
        assert_eq!(name,b"native-settings-v1");
        assert_eq!(limit,160);
        if dir.0{return Err(ErrorKind::InvalidData.into())}
        OLD.with(|v|v.take().map(|row|(row,42)).ok_or_else(||ErrorKind::NotFound.into()))
    }
    pub fn publish(_:&File,_:&[u8],value:&[u8],replace:bool)->io::Result<()>{
        assert!(replace);assert_eq!(value,b"AETN1 owner 88 new\n");
        WRITES.fetch_add(1,Relaxed);Ok(())
    }
}
fn copy_prefix(bytes:&[u8])->Vec<u8>{COPIES.fetch_add(1,Relaxed);bytes.to_vec()}
struct Proof;
impl Proof {
    const ORIGIN:&'static [u8]=b"native-settings-v1";
    fn launcher_record(entry:catalog::Entry,_:&File)->io::Result<(Self,String)>{
        if !entry.0{return Err(DENIED.into())}
        Ok((Proof,"AETN1 owner 88 new\n".into()))
    }
    BODY
}
fn main(){
    let run=|row:&str,allowed|{
        OLD.with(|v|v.replace(Some(row.as_bytes().to_vec())));
        Proof::rebind(&FILE,&FILE,catalog::Entry(allowed)).map_err(|e|e.kind())
    };
    Proof::rebind(&FILE,&FILE,catalog::Entry(false)).unwrap();
    assert!(Proof::reopen(&FILE,&FILE,catalog::Entry(false)).unwrap().is_none());
    let bad=Descriptor(true);
    assert_eq!(Proof::reopen(&bad,&FILE,catalog::Entry(true)).err().unwrap().kind(),ErrorKind::InvalidData);
    assert_eq!(Proof::rebind(&bad,&FILE,catalog::Entry(true)).unwrap_err().kind(),ErrorKind::InvalidData);
    assert_eq!(READS.load(Relaxed),4);
    for (record,valid) in [("AETN1 owner 88 new\n",true),("AETN1 owner 88 old\n",false),
                           ("AETN1 other 88 new\n",false),("AETN1 owner 88 new",false)] {
        OLD.with(|v|v.replace(Some(record.as_bytes().to_vec())));
        let result=Proof::reopen(&FILE,&FILE,catalog::Entry(true));
        if valid {assert!(result.unwrap().is_some())}
        else {assert_eq!(result.err().unwrap().kind(),DENIED)}
    }
    assert_eq!(run("AETN1 owner 88 old\n",false),Err(DENIED));
    for bad in ["","garbage","AETN1 owner 89 old\n","AETN1 other 88 old\n",
        "AETN1  owner 88 old\n","AETN1 owner 88  old\n","AETN1 ownér 88 old\n"]{
        assert_eq!(run(bad,true),Err(DENIED));
    }
    PREFIXES.store(0,Relaxed);
    assert_eq!(run("AETN1 owner 88 new\n",true),Ok(()));
    assert_eq!(PREFIXES.load(Relaxed),0,"unchanged record split again");
    assert_eq!(WRITES.load(Relaxed),0);
    assert_eq!(run("AETN1 owner 88 old\n",true),Ok(()));
    assert_eq!(PREFIXES.load(Relaxed),2);
    assert_eq!(WRITES.load(Relaxed),1);
    assert_eq!(COPIES.load(Relaxed),0,"copied the owner prefix");
}
"""

SCREEN = r"""
fn main(){
    use WindowShape::{Tall,Wide};
    assert_eq!(opening(Wide,1,Some([700,500]),Some([1470,956])),[700,500]);
    assert_eq!(opening(Wide,1,None,Some([1470,956])),[391,696]);
    assert_eq!(opening(Tall,6,None,Some([1470,956])),[980,551]);
    for w in [120,640,853,1080,1470,3999,1<<29,u32::MAX] {
        for h in [120,480,956,1920,u32::MAX]{
            let screen=Some([w,h]);
            let (x,y)=(u128::from(w),u128::from(h.saturating_sub(TITLE)));
            let width=(x*2/3).min(y*3/4*16/9).clamp(432,1280) as u32;
            let height=(y*3/4).min(x*16/9).clamp(432,800) as u32;
            assert_eq!(opening(Wide,-1,None,screen),[width,width*9/16]);
            assert_eq!(opening(Tall,-1,None,screen),[height*9/16,height]);
        }
    }
}
"""


class DisplayCatalog(unittest.TestCase):
    def test_launcher_selection(self):
        source = (APP / "activity/catalog.rs").read_text()
        methods = source[source.index("pub(in crate::core::app) fn admit("):source.index("/// Whether a stored")]
        apk = (ROOT / "src/core/constants/android/apk.rs").read_text()
        abi = "\n".join(line for line in apk.splitlines() if "const ARM64_ABI:" in line)
        pilot(ADMIT + abi + "\n" + methods.replace("pub(in crate::core::app) ", ""))

    def test_launcher_record(self):
        source = (APP / "activity/catalog.rs").read_text()
        pilot(RECORD + function(source, "same_record"))

    def test_rebind_prefix(self):
        source = (APP / "activity/visual/installation_identity.rs").read_text()
        start = source.index("    pub(super) fn rebind(")
        method = source[start:source.index("    pub(in crate::core::app::activity) fn check_volume", start)]
        method = method.replace("record.rsplitn(", "PREFIXES.fetch_add(1,Relaxed);record.rsplitn(")
        method = method.replace("pub(super) ", "").replace("<[u8]>::to_vec", "copy_prefix")
        helper = function((APP / "activity/mod.rs").read_text(), "read_optional_record")
        pilot(REBIND.replace("BODY", method) + "\n" + helper)

    def test_screen_arithmetic(self):
        source = (APP / "display.rs").read_text()
        shape = source[source.index("#[derive("):source.index("impl WindowShape")]
        title = next(line for line in source.splitlines() if line.startswith("const TITLE:"))
        pilot(shape + title + function(source, "opening") + SCREEN)
