"""AET-249. Isolated wire, publication, and permission ownership controls."""
import unittest

from .account_choice import part
from .properties_area import METER
from .selecao import ROOT
from .constant_modules import pilot


ANDROID = ROOT / "src/subsystems/android"
SERVICE = (ANDROID / "properties/service.rs").read_text()
IMPORTS = part(SERVICE, "use std::{", "pub(crate) struct SessionAreas") + "const VALUE_CAPACITY:usize=92;\n"


def transport(main):
    pilot(METER + IMPORTS + "use std::net::Shutdown;\n" + part(SERVICE, "fn read(socket:", "/// A private control stream")
          + part(SERVICE, "pub(crate) struct PropertyClient", "    pub(crate) fn connect(")
          + "fn connect(&mut self)->io::Result<UnixStream>{self.0.try_clone()}\n"
          + part(SERVICE, "    /// Set a property as Bionic does.", "\n#[cfg(test)]") + main)


def permissions(main):
    directory = ANDROID / "permissions"
    authority = part((directory / "mod.rs").read_text(), "pub(crate) const PERMISSION_GRANTED:", "\n#[cfg(test)]")
    requests = (directory / "requests.rs").read_text()
    marker = next(line for line in requests.splitlines() if line.strip().startswith("fn members"))
    assert marker.endswith("{")
    requests = requests.replace(marker, marker + " crate::MEMBERS.fetch_add(1,crate::Relaxed);")
    definitions = (ANDROID / "package/permission_decl.rs").read_text()
    pilot(METER + r"""
use std::{collections::{BTreeMap,BTreeSet},io::{self,ErrorKind},sync::Arc};
static MEMBERS:AtomicUsize=AtomicUsize::new(0);
static ORIGINAL:AtomicUsize=AtomicUsize::new(0);
fn package_name(name:&str)->bool{name.starts_with("android.permission.") || name.starts_with("dev.")}
mod decisions{
    #[derive(PartialEq,Clone,Copy,Debug)]pub enum Decision{Allow,Deny,DenyOnce}
    pub struct Decisions;
    impl Decisions{pub fn get(&self,_:&str)->Option<Decision>{None}}
}
struct SplitPermission;
struct SystemFeatures;
#[derive(Default)]struct Manifest{package:String,defs:Vec<Definition>,asked:Vec<String>}
mod app_info{pub fn target_sdk(_:&super::Manifest)->std::io::Result<i32>{Ok(35)}}
mod permission_decl{
    use super::*;
""" + part(definitions, "pub(crate) const PROTECTION_MASK_BASE:", "fn unsupported(") + r"""
    #[derive(Clone)]pub struct Definition{pub name:String,pub package:String,pub protection_level:i32}
    impl Definition{pub fn base(&self)->i32{self.protection_level&PROTECTION_MASK_BASE}}
    #[derive(Clone)]pub struct PermissionTree{pub name:String}
    pub fn definitions(m:&Manifest)->io::Result<Vec<Definition>>{Ok(m.defs.clone())}
    pub fn permission_trees(_:&Manifest)->io::Result<Vec<PermissionTree>>{Ok(Vec::new())}
    pub struct Request{pub name:String,pub implicit:bool,pub flags:i32}
    pub fn requested(m:&Manifest,_:i32,_:Option<&SystemFeatures>,
        _:impl FnOnce()->io::Result<Vec<SplitPermission>>)->io::Result<Vec<Request>>{
        Ok(m.asked.iter().enumerate().map(|(i,v)|{
            let name=v.clone();
            if i==0{ORIGINAL.store(name.as_ptr() as usize,Relaxed);}
            Request{name,implicit:i==0,flags:NEVER_FOR_LOCATION}
        }).collect())
    }
}
use permission_decl::*;
use crate::core::constants::android::permission as permission_names;
use crate::core::constants::android::identity::{PER_USER_RANGE, SYSTEM_UID, PLATFORM_PACKAGE};
""" + authority + "mod requests{\n" + requests + "}\n" + main)


class PropertyService(unittest.TestCase):
    def test_publication(self):
        pilot(METER + IMPORTS + r"""
struct Area;
struct Publisher;
struct Persistent;
struct PropertyInfo;
const CONTEXT:&str="u:object_r:fixture:s0";
static LOOKUPS:AtomicUsize=AtomicUsize::new(0);
static MAPS:AtomicUsize=AtomicUsize::new(0);
static UPDATES:AtomicUsize=AtomicUsize::new(0);
static SAVES:AtomicUsize=AtomicUsize::new(0);
mod readiness{pub const NAME:&str="servicemanager.ready";}
impl PropertyInfo{
    fn new(_:Vec<u8>)->io::Result<Self>{Ok(Self)}
    fn resolve(&self,name:&str)->Option<(&str,&str)>{
        LOOKUPS.fetch_add(1,Relaxed);(name!="unknown").then_some((CONTEXT,"string"))
    }
}
impl Area{
    fn snapshot(&self)->Vec<u8>{vec![]}
    fn add(&self,_:&[u8],_:&str,_:&str)->io::Result<()>{panic!("unexpected add")}
}
fn find_property(_:&[u8],_:&str)->Option<usize>{Some(44)}
impl Publisher{
    fn map_context(&self,_:&File)->io::Result<Area>{MAPS.fetch_add(1,Relaxed);Ok(Area)}
    fn notify_global(&self)->io::Result<bool>{unreachable!()}
    fn update(&self,_:&Area,i:usize,v:&str)->io::Result<(bool,bool)>{
        assert_eq!(i,44);UPDATES.fetch_add(1,Relaxed);
        if v=="fail"{Err(io::ErrorKind::Other.into())}else{Ok((false,false))}
    }
}
impl Persistent{
    fn open(_:PathBuf)->io::Result<Self>{Ok(Self)}
    fn boot_records(&self)->std::iter::Empty<(&str,&str)>{std::iter::empty()}
    fn complete_boot(&mut self){}
    fn set(&mut self,_:&str,_:&str)->io::Result<()>{SAVES.fetch_add(1,Relaxed);Ok(())}
}
fn open(_:&std::path::Path,_:&str,_:bool)->io::Result<File>{File::open("pilot.rs")}
fn double(_:&str)->bool{unreachable!()}
const PROPERTY_INFO_LIMIT:u64=4*crate::core::constants::units::MIB;
mod service{
fn note(message:std::fmt::Arguments){eprintln!("{message}")}
use super::*;
""" + part(SERVICE, "pub(crate) struct SessionAreas", "pub(super) fn open(root: &std::path::Path")
          + part(SERVICE, "fn legal_name(", "fn double(") + r"""
pub fn run(){
    let mut service=SessionAreas::open(".".into()).unwrap();
    service.persistent=Some(Persistent);
    let ok=|context:&str|{assert_eq!(context,CONTEXT);Ok(true)};
    let name=b"persist.a";
    assert_eq!(service.set(&Publisher,b"ctl.a",b"x",true,|_|unreachable!()),CONTROL);
    assert_eq!(service.set(&Publisher,b"unknown",b"x",true,|_|unreachable!()),DENIED);
    assert_eq!(service.set(&Publisher,b"servicemanager.ready",b"x",true,|_|unreachable!()),DENIED);
    assert_eq!(service.set(&Publisher,name,b"x",true,|_|Ok(false)),DENIED);
    assert_eq!(service.set(&Publisher,name,b"a\0",true,ok),INVALID_VALUE);
    assert_eq!(MAPS.load(Relaxed),0);
    assert_eq!(service.set(&Publisher,name,b"one",false,ok),0);
    assert_eq!(SAVES.load(Relaxed),0);assert_eq!(MAPS.load(Relaxed),1);
    LOOKUPS.store(0,Relaxed);
    let (status,cost)=measured(||service.set(&Publisher,name,b"two",true,ok));
    assert_eq!(status,0);assert_eq!(SAVES.load(Relaxed),1);
    assert_eq!(service.set(&Publisher,name,b"x",true,|_|Ok(false)),DENIED);
    assert_eq!(service.set(&Publisher,b"ro.a",b"y",true,ok),READ_ONLY);
    assert_eq!(service.set(&Publisher,name,b"fail",true,ok),SET_FAILED);
    assert_eq!(service.request_power(&Publisher,b"reboot",|_|Ok(false)),DENIED);
    assert_eq!(LOOKUPS.load(Relaxed),5);
    assert_eq!(UPDATES.load(Relaxed),3);assert_eq!(SAVES.load(Relaxed),1);
    assert_eq!(MAPS.load(Relaxed),1);assert_eq!(cost,(0,0));
}}
fn main(){service::run()}
""")

    def test_request(self):
        transport(r"""
fn main(){
    let mut observed=(0,0);
    for length in 0..=5{
        let (a,mut peer)=UnixStream::pair().unwrap();
        let mut client=PropertyClient::new(a).unwrap();
        let status=if length==5{DENIED}else{0u32};
        peer.write_all(&status.to_le_bytes()[..length.min(4)]).unwrap();peer.shutdown(Shutdown::Write).unwrap();
        let (done,cost)=measured(||client.set("a.b","é🙂"));
        match length{
            4=>{done.unwrap();observed=cost;}
            5=>assert_eq!(done.unwrap_err().kind(),PermissionDenied),
            _=>assert_eq!(done.unwrap_err().kind(),io::ErrorKind::UnexpectedEof)
        }
        drop(client);
        let mut frame=Vec::new();peer.read_to_end(&mut frame).unwrap();
        assert_eq!(frame,b"\x01\0\x02\0\x03\0\0\0a.b\x06\0\0\0\xc3\xa9\xf0\x9f\x99\x82");
    }
    assert_eq!(observed,(1,0));
}
""")

    def test_fields(self):
        transport(r"""
fn frame(name:&[u8],value:&[u8])->Vec<u8>{
    let mut out=SET.to_le_bytes().to_vec();
    for s in [name,value]{out.extend((s.len() as u32).to_le_bytes());out.extend(s);}
    out
}
fn run(bytes:&[u8],status:Option<u32>,expected:Option<(&[u8],&[u8],bool)>)->(usize,usize){
    let (mut owner,mut peer)=UnixStream::pair().unwrap();
    let seen=std::cell::Cell::new(0);
    let call=|key:&[u8],value:&[u8],durable:bool|{
        assert_eq!(expected,Some((key,value,durable)));seen.set(seen.get()+1);DENIED
    };
    let (done,cost)=if bytes.len()>4096{
        std::thread::scope(|scope|{
            scope.spawn(||{peer.write_all(bytes).unwrap();peer.shutdown(Shutdown::Write).unwrap();});
            (serve(&mut owner,&call),(0,0))
        })
    }else{
        peer.write_all(bytes).unwrap();peer.shutdown(Shutdown::Write).unwrap();
        measured(||serve(&mut owner,&call))
    };
    done.unwrap();drop(owner);
    let mut answer=Vec::new();peer.read_to_end(&mut answer).unwrap();
    assert_eq!(answer,status.map(|n|n.to_le_bytes().to_vec()).unwrap_or_default());
    assert_eq!(seen.get(),usize::from(expected.is_some()));cost
}
fn main(){
    let bytes=frame(b"a.b",b"yes");
    let cost=run(&bytes,Some(DENIED),Some((b"a.b",b"yes",true)));
    run(&bytes[..bytes.len()-1],Some(READ_DATA),None);
    run(&[0,1],Some(READ_CMD),None);run(&9u32.to_le_bytes(),Some(INVALID_CMD),None);
    run(&[SET.to_le_bytes(),65536u32.to_le_bytes()].concat(),Some(READ_DATA),None);
    let large=vec![b'a';65535];let long=vec![b'y';129];
    run(&frame(&large,&long),Some(DENIED),Some((&large,&long,true)));
    let mut legacy=vec![0;4+32+92];legacy[0]=1;legacy[4]=b'x';legacy[36]=b'y';
    run(&legacy,None,Some((b"x",b"y",false)));
    assert_eq!(cost,(0,0));
}
""")

    def test_groups(self):
        permissions(r"""
fn main(){
    use decisions::Decision;
    let [images,video,selected,background,post,fine,coarse,storage]=[
        "READ_MEDIA_IMAGES","READ_MEDIA_VIDEO","READ_MEDIA_VISUAL_USER_SELECTED","ACCESS_BACKGROUND_LOCATION",
        "POST_NOTIFICATIONS","ACCESS_FINE_LOCATION","ACCESS_COARSE_LOCATION","READ_EXTERNAL_STORAGE"
    ].map(|name|format!("android.permission.{name}"));
    let mut auth=Permissions::default();
    let mut app=AppState{target_sdk:35,..Default::default()};
    app.runtime.extend([images.clone(),video.clone(),selected.clone(),background.clone(),
        post.clone(),fine.clone(),coarse.clone(),storage.clone()]);
    let owner=10123;
    auth.apps.insert(owner,app);
    let names=[post.clone(),video.clone(),post.clone(),images.clone(),background.clone()];
    assert!(auth.plan(10007,&names).0.is_empty());
    let (prompts,extended)=auth.plan(owner,&names);
    let scans=MEMBERS.load(Relaxed);
    assert!(extended.is_empty());assert_eq!(prompts.len(),2);
    assert_eq!(prompts[0].permissions,[post.clone(),post.clone()]);
    assert_eq!(prompts[1].permissions,[video.clone(),images.clone()]);
    assert_eq!(auth.answer(owner,&prompts[0],false),Decision::DenyOnce);
    assert!(auth.rationale(owner,&post));
    assert_eq!(auth.answer(owner,&prompts[0],false),Decision::Deny);
    assert!(auth.plan(owner,std::slice::from_ref(&post)).0.is_empty());
    assert!(auth.plan(owner,std::slice::from_ref(&selected)).0.is_empty());
    assert!(auth.plan(owner,std::slice::from_ref(&fine)).0.is_empty());
    auth.apps.get_mut(&owner).unwrap().granted.insert(coarse.clone());
    assert_eq!(auth.plan(owner,&[fine,coarse]).0.len(),1);
    auth.apps.get_mut(&owner).unwrap().granted.insert(selected.clone());
    assert_eq!(auth.plan(owner,std::slice::from_ref(&images)).0.len(),1);
    auth.apps.get_mut(&owner).unwrap().granted.insert(video.clone());
    assert_eq!(auth.plan(owner,std::slice::from_ref(&images)),(vec![],vec![images.clone()]));
    auth.apps.get_mut(&owner).unwrap().target_sdk=32;
    auth.apps.get_mut(&owner).unwrap().granted.clear();
    let prompt=auth.plan(owner,std::slice::from_ref(&storage)).0.pop().unwrap();
    assert!(prompt.permissions.contains(&images) && prompt.permissions.contains(&storage));
    auth.apps.get_mut(&owner).unwrap().denied.insert(video,true);
    assert!(auth.plan(owner,&[storage]).0.is_empty());
    assert_eq!(scans,2);
}
""")

    def test_install(self):
        permissions(r"""
fn main(){
    let def=|name:&str,owner:&str,level:i32|Definition{
        name:name.into(),package:owner.into(),protection_level:level
    };
    let normal=requests::BATTERY_OPTIMIZATIONS;
    let mut p=Permissions::new(&Manifest{
        package:"android".into(),
        defs:vec![def(normal,"android",0),def("dev.bad","other",2),def("dev.camera","android",1)],
        ..Default::default()
    }).unwrap();
    let mut app=Manifest{package:"dev.app".into(),defs:vec![
        def(normal,"dev.app",1),def("dev.app.self","dev.app",2)],
        asked:[normal,"dev.app.self","dev.camera","dev.unknown","dev.bad"].map(String::from).to_vec()};
    let id=10099;
    assert!(p.install(id,&app,None,||unreachable!()).is_err());
    assert!(p.apps.is_empty());assert!(p.definition("dev.app.self").is_none());
    app.asked.pop();p.install(id,&app,None,||unreachable!()).unwrap();
    assert_eq!(p.definition(normal).unwrap().package,"android");
    assert_eq!(p.battery_optimization(id),Some(false));
    assert_eq!(p.check(Some(normal),id,0,id).unwrap(),PERMISSION_GRANTED);
    assert_eq!(p.check(Some("dev.app.self"),id,0,id).unwrap(),PERMISSION_GRANTED);
    for name in ["dev.unknown","dev.camera"]{
        assert_eq!(p.check(Some(name),id,0,id).unwrap(),PERMISSION_DENIED);
    }
    assert!(p.install(id,&app,None,||unreachable!()).is_err());
    let rows=p.requested(id);
    assert_eq!(rows.iter().map(|(_,f)|*f).collect::<Vec<_>>(),[65543,65539,65537,65537]);
    let state=&p.apps[&id];
    let stored=state.granted.get(normal).unwrap().as_ptr() as usize;
    assert_ne!(state.requested[0].0.as_ptr() as usize,stored);
    assert!(stored==ORIGINAL.load(Relaxed),"normal name was cloned again");
}
""")
