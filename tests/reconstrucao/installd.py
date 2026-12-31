"""AET-241. installd unit pilots with synthetic callers and no mounted volume."""
import unittest

from .account_choice import counter, part
from .properties_area import METER
from .selecao import ROOT
from .constant_modules import pilot


BASE = ROOT / "src/subsystems/android/installd"
OWNER = (BASE / "mod.rs").read_text()
PATHS = (BASE / "app_data/paths.rs").read_text()
APP = (part((BASE / "app_data/mod.rs").read_text(), "pub(super) const STORAGE_DE", "pub(super) struct AppData")
       + PATHS.split("use super::*;")[1].replace("pub(super) fn ", "fn ").replace("pub(in super::super) fn", "pub(super) fn")
       + (BASE / "app_data/creation.rs").read_text().replace("pub(super) fn ", "fn "))
PROTOCOL = (BASE / "protocol.rs").read_text().split("use super::*;")[1].replace("pub(super) fn ", "fn ")
ENDPOINT = (BASE / "endpoint.rs").read_text()
STORAGE = (BASE / "storage.rs").read_text()
IDENTITY = part((BASE.parent / "inode.rs").read_text(), "#[derive(Clone, Debug, PartialEq)]", "impl Identity {")


def protocol(case):
    wire = (BASE.parent / "binder/wire.rs").read_text()
    # Only Writer::parcelable carries this receipt. Writer::sized also calls fields.
    body = part(wire, "fn parcelable(&mut self, fields:", "\n    }")
    measured = counter(body, "        fields(self);", "WRITTEN")
    wire = wire.replace(body, measured.replace("        fields(self);", "        fields(self); crate::LAST.store(self.bytes.as_ptr() as usize,crate::Relaxed);"))
    contract = part(OWNER, "pub(crate) struct DataRequest", '#[cfg(all(test, feature = "keystore"))]')
    contract = counter(contract.replace('#[cfg(feature = "keystore")]', ""),
                       "pub(crate) fn new(package: &str, uid: u32, target_sdk: i32, seinfo: &str) -> io::Result<Self> {",
                       "REBUILT")
    initial = (BASE / "initial.rs").read_text()
    pilot(METER + """

use crate::core::constants::{
    android::{
        binder::{INTERFACE, PING},
        identity::{APPLICATION_UIDS, SHELL_UID},
        parcel::{EX_BAD_PARCELABLE, EX_ILLEGAL_ARGUMENT, EX_SECURITY,
                 EX_SERVICE_SPECIFIC, EX_UNSUPPORTED_OPERATION},
    },
    units::KIB,
};
static LAST:AtomicUsize=AtomicUsize::new(0);
static WRITTEN:AtomicUsize=AtomicUsize::new(0);
static REBUILT:AtomicUsize=AtomicUsize::new(0);
static EFFECTS:AtomicUsize=AtomicUsize::new(0);
static OPENED:AtomicUsize=AtomicUsize::new(0);
mod wire{
""" + wire + r"""
}
use wire::{Reader,Writer};
use std::{io::{self,Read,Write},os::{fd::AsFd,unix::net::UnixStream}};
mod libc{pub const ELOOP:i32=62;}
mod app_data{
use super::*;
""" + part(APP, "pub(super) const STORAGE_DE", "const STORAGE_SDK")
          + part(APP, "use crate::core::constants::android::identity::PER_USER_RANGE as USER_RANGE", "use crate::core::constants::android::identity::SYSTEM_UID as AID_SYSTEM")
          + part(APP, "#[derive(Debug, Default, PartialEq)]", "/// The session has no adopted storage") + r"""
}
use app_data::{CreateArgs,Created};
mod layout{pub fn prepared_ce(_: &super::Root)->std::io::Result<bool>{Ok(true)}}
struct Root;
impl Root{
    fn walk(&self,_:&str)->io::Result<Self>{Ok(Root)}
    fn entries(&self)->io::Result<Vec<()>>{Ok(Vec::new())}
}
#[derive(Clone,Copy)]pub struct AdmittedApp;
impl AdmittedApp{
    fn target_sdk(self)->u16{35}
    fn package(self)->&'static str{"dev.fixture"}
}
enum FixturePrincipal{VisualProbe(AdmittedApp)}
impl FixturePrincipal{fn uid(self)->u32{10042}}
struct AppData<'a>{data:Root,_life:&'a ()}
fn effect()->Result<(),Failure>{EFFECTS.fetch_add(1,Relaxed);Ok(())}
impl AppData<'_>{
    fn installed_inodes(&self,_:AdmittedApp)->io::Result<(u64,u64)>{
        OPENED.fetch_add(1,Relaxed);Ok((55,77))
    }
    fn create_app_data(&self,a:&CreateArgs)->Created{
        let mut status=effect();
        if a.package=="bad"{status=Err(Failure::argument("bad"));}
        Created{ce_inode:55,de_inode:77,status}
    }
    fn remove_stage(&self,_:&str,_:&str)->Result<(),Failure>{effect()}
    fn cleanup_invalid_package_dirs(&self,_:&Option<String>,_:i32,_:i32)->Result<(),Failure>{effect()}
    fn fixup_app_data(&self,_:&Option<String>,_:i32)->Result<(),Failure>{effect()}
    fn migrate_app_data(&self,_:&Option<String>,_:&str,_:i32,_:i32)->Result<(),Failure>{effect()}
}
struct Parcel;
impl Parcel{fn new(_:Vec<u8>,_:Vec<u64>)->Self{Self}}
struct Call<'a>{code:u32,uid:u32,parcel:&'a [u8],objects:&'a [u64]}
enum HostEvent<'a>{Readable(std::os::fd::BorrowedFd<'a>)}
trait Service{
    fn answer(&mut self,call:&Call<'_>)->Parcel;
    fn event_source(&mut self)->io::Result<Option<HostEvent<'_>>>;
}
""" + contract + part(OWNER, "const DESCRIPTOR:", "\n#[cfg(test)]\nmod tests")
          + PROTOCOL + part(ENDPOINT, "impl Service for Installed", "/// Register with the original Service Manager")
          + "mod initial{\n" + part(initial, "use super::*;", "pub(crate) fn request_data(")
          .replace("\nfn ", "\npub(super) fn ") + r"""
}
fn data()->AppData<'static>{AppData{data:Root,_life:&()}}
fn args(package:&str)->CreateArgs{
    DataRequest::new(package,10042,35,"default").unwrap().0
}
fn item(w:&mut Writer,a:&CreateArgs,extension:bool){
    w.parcelable(|p|{
        if let Some(v)=&a.uuid{p.string(v);}else{p.i32(-1);}
        p.string(&a.package).i32(a.user).i32(a.flags).i32(a.app).i32(a.previous_app).string(&a.seinfo).i32(a.target_sdk);
        if extension{p.i32(123);}
    });
}
fn request()->Writer{let mut w=Writer::default();w.interface(DESCRIPTOR);w}
fn invoke(code:u32,uid:u32,p:&Writer,objects:&[u64])->Vec<u8>{
    answer(&mut None,&data(),&Call{code,uid,parcel:&p.bytes,objects})
}
""" + case)


class Installd(unittest.TestCase):
    def test_stage_arguments(self):
        from .constant_modules import CORE
        from .selecao import pilot as compile_pilot

        method = part(APP, "    pub(in super::super) fn remove_stage(", "    fn remove_stage_locked(")
        program = METER + CORE + r"""
use core::constants::android::storage as storage_paths;
use std::{cell::Cell, io};

#[derive(Debug, PartialEq)]
enum Failure { Argument, Storage }
impl Failure {
    fn argument(_: &str) -> Self { Self::Argument }
    fn io(_: &io::Error, _: &str) -> Self { Self::Storage }
}
struct AppData<'a> { expected: &'a str, calls: Cell<usize>, fail: bool }
impl AppData<'_> {
    fn remove_stage_locked(&self, name: &str) -> io::Result<()> {
        assert_eq!(name, self.expected);
        self.calls.set(self.calls.get() + 1);
        if self.fail { Err(PermissionDenied.into()) } else { Ok(()) }
    }
""" + method.replace("pub(in super::super) ", "") + r"""
}

fn main() {
    let mut total = (0, 0);
    for raw in ["1", "42", "2147483647", "2147483648", "0", "01", "+1", "-1", "",
                " 1", "1 ", "١", "1.tmp", "1/2", "1\0", "99999999999999999999999"] {
        let name = format!("vmdl{raw}.tmp");
        let path = format!("/data/app/{name}");
        let valid = matches!(raw, "1" | "42" | "2147483647");
        let data = AppData { expected: &name, calls: Cell::new(0), fail: false };
        let (result, (alloc, grow)) = measured(|| data.remove_stage(&name, &path));
        assert_eq!(result, if valid { Ok(()) } else { Err(Failure::Argument) });
        assert_eq!(data.calls.get(), usize::from(valid));
        total.0 += alloc;
        total.1 += grow;
    }
    let name = "vmdl42.tmp";
    let data = AppData { expected: name, calls: Cell::new(0), fail: true };
    for path in ["/data/app/../app/vmdl42.tmp", "/data/app/vmdl43.tmp", "/data/app//vmdl42.tmp",
                 "/data/app/vmdl42.tmp/", "/other/vmdl42.tmp", "vmdl42.tmp"] {
        assert_eq!(data.remove_stage(name, path), Err(Failure::Argument));
    }
    for invalid in ["vmdl42", "42.tmp", "VMDL42.tmp", "../vmdl42.tmp"] {
        assert_eq!(data.remove_stage(invalid, &format!("/data/app/{invalid}")), Err(Failure::Argument));
    }
    assert_eq!(data.calls.get(), 0);
    assert_eq!(data.remove_stage(name, "/data/app/vmdl42.tmp"), Err(Failure::Storage));
    assert_eq!(data.calls.get(), 1);
    assert_eq!(total, (0, 0), "name and path allocation and growth");
}
"""
        for features in [(), ("keystore",)]:
            with self.subTest(features=features):
                compile_pilot(program, features=features)

    def test_walk(self):
        pilot(METER + r"""
use std::io;
static DUPS:AtomicUsize=AtomicUsize::new(0);
static OPENS:AtomicUsize=AtomicUsize::new(0);
struct File(String);
impl File{fn try_clone(&self)->io::Result<Self>{
    DUPS.fetch_add(1,Relaxed);Ok(File(self.0.clone()))
}}
mod private_files{
    use super::*;
    pub fn open_directory(parent:&File,name:&[u8])->io::Result<File>{
        OPENS.fetch_add(1,Relaxed);
        match (parent.0.as_str(),name){
            ("root",b"misc")=>Ok(File("misc".into())),
            ("misc",b"profiles")=>Ok(File("profiles".into())),
            ("profiles",b"ref")=>Ok(File("ref".into())),
            _=>Err(io::ErrorKind::PermissionDenied.into())
        }
    }
}
mod storage{
use super::*;
pub(super) struct Directory(pub(super) File);
impl Directory{
""" + part(STORAGE, "    pub(super) fn open(", "    /// Create a directory.") + r"""
}}
fn main(){
    let root=storage::Directory(File("root".into()));
    assert_eq!(root.walk("misc/profiles/ref").unwrap().0.0,"ref");
    assert_eq!(OPENS.load(Relaxed),3);
    for invalid in ["","/misc","misc/","misc/..","misc//ref","Misc","misc/unknown"]{
        assert!(root.walk(invalid).is_err());
    }
    assert_eq!(root.0.0,"root");assert_eq!(DUPS.load(Relaxed),0);
}
""")

    def test_prepare(self):
        pilot(METER + IDENTITY + r"""
use std::io;
use crate::core::constants::android::identity::FIRST_APPLICATION_UID as FIRST_APP;
use crate::core::constants::android::identity::LAST_APPLICATION_UID as LAST_APP;
const EPERM:i32=1;
static OPENS:AtomicUsize=AtomicUsize::new(0);
static CREATES:AtomicUsize=AtomicUsize::new(0);
static AUTH:AtomicUsize=AtomicUsize::new(0);
static REPAIRS:AtomicUsize=AtomicUsize::new(0);
struct CreateArgs{seinfo:String,package:String,target_sdk:i32}
struct Directory{state:u32}
impl Directory{
    fn walk(&self,_:&str)->io::Result<Self>{Ok(Self{state:self.state})}
    fn open(&self,_:&str)->io::Result<Self>{
        OPENS.fetch_add(1,Relaxed);
        match self.state{
            0=>Err(io::ErrorKind::NotFound.into()),
            3=>Err(io::ErrorKind::PermissionDenied.into()),
            state=>Ok(Self{state})
        }
    }
    fn identity(&self)->io::Result<Identity>{
        Ok(Identity{uid:if self.state==2{222}else{10042},gid:10042,mode:0o700,label:"home".into()})
    }
    fn verify_identity(&self,expected:&Identity)->io::Result<()>{
        assert_eq!(self.identity()?,*expected);Ok(())
    }
    fn create(&self,name:&str,id:&Identity)->io::Result<Self>{
        assert_eq!(AUTH.load(Relaxed),2*CREATES.load(Relaxed)+2);
        if matches!(name,"cache"|"code_cache"){assert_eq!((id.mode,id.gid),(0o2771,20042));}
        CREATES.fetch_add(1,Relaxed);Ok(Self{state:self.state})
    }
    fn set_identity(&self,_:&Identity)->io::Result<()>{panic!("unexpected repair")}
}
struct Labels;
impl Labels{fn data_label(&self,_:u32,_:&str,_:&str)->io::Result<String>{Ok("home".into())}}
struct AppData{data:Directory,contexts:Labels,deny:bool}
""" + part(APP, "use crate::core::constants::android::identity::PER_USER_RANGE as USER_RANGE", "const INODE_CACHE")
          + part(APP, "use crate::core::constants::android::storage::PROFILE_DATA as PROFILE_LABEL", "#[derive(Debug, Default, PartialEq)]")
          + part(APP, "fn uid(", "fn ce_path(") + part(APP, "fn open_optional(", "/// Subdirectories.")
          + r"""
impl AppData{
    fn require(&self,_:&str,bits:u32)->io::Result<()>{
        let seq=AUTH.fetch_add(1,Relaxed);
        assert_eq!(bits,if seq%2==0{ADD_NAME}else{CREATE});
        if self.deny && bits==CREATE{return Err(PermissionDenied.into());}
        Ok(())
    }
    fn repair_cache(&self,_:&Directory,_:u32)->io::Result<()>{REPAIRS.fetch_add(1,Relaxed);Ok(())}
    fn relabel_tree(&self,_:&Directory,_:&str)->io::Result<()>{Ok(())}
    fn relabel(&self,_:&Directory,_:&str)->io::Result<()>{Ok(())}
""" + part(APP, "    /// " + chr(96) + "createAppDataDirs", "    /// " + chr(96) + "prepare_app_cache_dir")
          + part(APP, "    fn prepare_profiles(", "    /// Delete one directory") + r"""
}
fn reset(){
    for c in [&OPENS,&CREATES,&AUTH,&REPAIRS]{c.store(0,Relaxed);}
}
fn main(){
    let args=CreateArgs{package:"dev.fixture".into(),seinfo:"default".into(),target_sdk:35};
    let mut counts=Vec::new();
    for state in 0..4{
        reset();
        let data=AppData{data:Directory{state},contexts:Labels,deny:false};
        let result=data.create_data_directory("data",10042,&args);
        assert_eq!(result.is_ok(),state<=1);
        assert_eq!(CREATES.load(Relaxed),if state==0{3}else{0});
        assert_eq!(REPAIRS.load(Relaxed),if state==1{2}else{0});
        counts.push(OPENS.load(Relaxed));
    }
    reset();
    let mut data=AppData{data:Directory{state:0},contexts:Labels,deny:false};
    data.prepare_profiles("dev.fixture",0,10042).unwrap();
    counts.push(OPENS.load(Relaxed));assert_eq!(CREATES.load(Relaxed),2);
    reset();data.deny=true;
    assert!(data.create_data_directory("data",10042,&args).is_err());
    assert_eq!(CREATES.load(Relaxed),0);
    assert_eq!(counts,[3,3,1,1,2]);
}
""")

    def test_label(self):
        pilot(METER + f'#[path="{BASE}/seapp.rs"] mod seapp;\n' + r"""
fn main(){
    let mut counts=vec![];
    for (modifier,expected) in [
        ("levelFrom=none","s0"),("level=s0:c9","s0:c9"),("levelFrom=app","s0:c1,c257"),
        ("levelFrom=user","s0:c513,c768"),("levelFrom=all","s0:c1,c257,c513,c768")
    ]{
        let table=seapp::SeappContexts::parse(&format!("user=_app type=fixture {modifier}")).unwrap();
        let (result,cost)=measured(||table.data_label(110257,"default:targetSdkVersion=35:complete","dev.app"));
        assert_eq!(result.unwrap(),format!("u:object_r:fixture:{expected}"));
        counts.push(cost.0);
        assert!(table.data_label(9999,"default","dev.app").is_err());
        assert_eq!(table.data_label(1000,"platform","android").unwrap(),"u:object_r:system_data_file:s0");
        assert!(table.data_label(110257,&"x".repeat(256),"dev.app").is_err());
    }
    assert!(seapp::SeappContexts::parse("user=_app type=app name=dev.app").is_err());
    assert_eq!(counts,[1;5]);
}
""")

    def test_reply(self):
        protocol(r"""
fn main(){
    let mut w=request();w.i32(2);item(&mut w,&args("dev.fixture"),true);item(&mut w,&args("bad"),false);
    let code=transaction("createAppDataBatched");
    WRITTEN.store(0,Relaxed);
    let result=invoke(code,AID_SYSTEM,&w,&[]);
    let ptr=LAST.load(Relaxed);
    assert_eq!(WRITTEN.load(Relaxed),2);assert_eq!(EFFECTS.load(Relaxed),2);
    let mut expected=Writer::default();expected.i32(0).i32(2);
    for (e,m) in [(0,""),(EX_ILLEGAL_ARGUMENT,"bad")]{
        expected.parcelable(|p|{p.i64(55).i64(77).i32(e).string(m);});
    }
    assert_eq!(result,expected.bytes);
    assert!(invoke(PING,10042,&w,&[]).is_empty());
    assert_eq!(Reader::new(&invoke(INTERFACE,10042,&w,&[])).string().unwrap(),DESCRIPTOR);
    assert_eq!(Reader::new(&invoke(code,10042,&w,&[])).i32().unwrap(),EX_SECURITY);
    let mut invalid=request();invalid.i32(2);
    item(&mut invalid,&args("dev.one"),false);
    let mut bad=args("dev.two");bad.user=-1;item(&mut invalid,&bad,false);
    assert_eq!(Reader::new(&invoke(code,AID_ROOT,&invalid,&[])).i32().unwrap(),EX_SERVICE_SPECIFIC);
    assert_eq!(EFFECTS.load(Relaxed),2);
    assert!(ptr==result.as_ptr() as usize,"body copied into second writer");
}
""")

    def test_receipt(self):
        protocol(r"""
fn expected(tag:&[u8])->Vec<u8>{
    let mut bytes=tag.to_vec();
    bytes.extend(10042_i32.to_le_bytes());bytes.extend(35_i32.to_le_bytes());
    bytes.extend(55_u64.to_le_bytes());bytes.extend(77_u64.to_le_bytes());
    bytes.extend(b"dev.fixture");bytes
}
fn main(){
    let good=args("dev.fixture");let mut counts=vec![];
    let app=data();
    let (mut peer,channel)=UnixStream::pair().unwrap();
    let mut proof=Some((good.package.clone(),channel));
    create(&mut proof,&app,&args("dev.other"));assert!(proof.is_some());
    let (r,cost)=measured(||create(&mut proof,&app,&good));
    r.status.unwrap();assert!(proof.is_none());
    let mut b=vec![];peer.read_to_end(&mut b).unwrap();
    assert_eq!(b,expected(b"APP1"));counts.push(cost);
    let (mut peer,channel)=UnixStream::pair().unwrap();
    let mut proof=Some(("bad".to_owned(),channel));
    assert!(create(&mut proof,&app,&args("bad")).status.is_err());assert!(proof.is_none());
    b.clear();peer.read_to_end(&mut b).unwrap();assert!(b.is_empty());
    let (mut peer,channel)=UnixStream::pair().unwrap();channel.set_nonblocking(true).unwrap();
    let mut owner=Installed{data:app,app:AdmittedApp,pending:Some(channel)};
    assert!(matches!(owner.event_source().unwrap(),Some(HostEvent::Readable(_))));
    assert_eq!(OPENED.load(Relaxed),0);
    peer.write_all(b"O").unwrap();
    let (done,cost)=measured(||owner.event_source().unwrap().is_none());assert!(done);
    assert!(owner.event_source().unwrap().is_none());assert_eq!(OPENED.load(Relaxed),1);
    peer.read_to_end(&mut b).unwrap();assert_eq!(b,expected(b"OPN1"));counts.push(cost);
    assert_eq!(counts,[(1,0),(1,0)]);
}
""")

    def test_initial(self):
        protocol(r"""
fn main(){
    let volume=(41,65);
    let rows=[DataRequest(args("dev.one")),DataRequest(args("dev.two"))];
    let bytes=initial::encode(volume,&rows).unwrap();
    REBUILT.store(0,Relaxed);
    let result=initial::decode(&bytes,volume).unwrap();
    let count=REBUILT.load(Relaxed);
    assert_eq!(result,[args("dev.one"),args("dev.two")]);
    assert!(initial::decode(&bytes,(65,41)).is_err());
    for end in 0..bytes.len(){assert!(initial::decode(&bytes[..end],volume).is_err());}
    assert!(initial::decode(&[bytes.as_slice(),&[0]].concat(),volume).is_err());
    let mut duplicate=initial::header(volume,2).unwrap();
    for _ in 0..2{item(&mut duplicate,&rows[0].0,false);}
    assert!(initial::decode(&duplicate.bytes,volume).is_err());
    for field in 0..10{
        let mut a=args("dev.test");
        match field{
            0=>a.uuid=Some("x".into()),1=>a.user=1,2=>a.flags=2,3=>a.previous_app=1,
            4=>a.target_sdk=0,5=>a.app=-1,6=>a.seinfo="default".into(),7=>a.package="com.x-v".into(),
            8=>a.package="../x".into(),_=>()
        }
        let mut out=initial::header(volume,1).unwrap();item(&mut out,&a,field==9);
        assert!(initial::decode(&out.bytes,volume).is_err(),"field {field}");
    }
    let mut response=initial::header(volume,2).unwrap();
    for (i,DataRequest(a)) in rows.iter().enumerate(){
        response.string(&a.package).i32(a.app).i64(i as i64+1).i64(i as i64+4);
    }
    assert_eq!(initial::response(&response.bytes,volume,&rows).unwrap(),[[1,4],[2,5]]);
    let n=response.bytes.len();response.bytes[n-8..].copy_from_slice(&1i64.to_le_bytes());
    assert!(initial::response(&response.bytes,volume,&rows).is_err());
    assert_eq!(count,0);
}
""")

    def test_occupied(self):
        layout = (BASE / "layout.rs").read_text()
        pilot(METER.replace("static SYSTEM:", "static SYSTEM_METER:") + IDENTITY + r"""
use std::{fs::{self,File},io,os::unix::fs::{DirBuilderExt,MetadataExt}};
static WRITES:AtomicUsize=AtomicUsize::new(0);
mod storage{
use super::*;
""" + part(STORAGE, "pub(super) struct Directory", "    pub(super) fn open(") + r"""
    fn set_identity(&self,_:&Identity)->io::Result<()>{WRITES.fetch_add(1,Relaxed);Ok(())}
    pub(super) fn entries(&self)->io::Result<Vec<()>>{
        assert_eq!(self.0.metadata()?.ino(),fs::metadata("occupied")?.ino());
        Ok(fs::read_dir("occupied")?.map(|_|()).collect())
    }
    pub(super) fn create(&self,_:&str,_:&Identity)->io::Result<Self>{panic!("unexpected create")}
    pub(super) fn walk(&self,_:&str)->io::Result<Self>{panic!("unexpected walk")}
}}
use storage::Directory;
""" + part(layout,"const USER_DATA:","pub(super) fn prepared_ce(")
          + part(layout,"fn identity(","/// A reopened volume")
          + part(layout,"pub(super) fn prepare(","\n#[cfg(test)]").replace("pub(super) fn prepare","fn prepare") + r"""
fn main(){
    fs::DirBuilder::new().mode(0o700).create("occupied").unwrap();
    fs::write("occupied/sentinel",b"held").unwrap();
    let err=prepare(File::open("occupied").unwrap()).err().unwrap();
    assert_eq!(err.kind(),io::ErrorKind::DirectoryNotEmpty);
    assert_eq!(fs::read("occupied/sentinel").unwrap(),b"held");
    println!("occupied root: attempted identity writes before refusal={}",WRITES.load(Relaxed));
}
""")

    def test_tail(self):
        protocol(r"""
fn main(){
    for method in ["createAppData","createAppDataBatched","migrateAppData",
                   "fixupAppData","cleanupInvalidPackageDirs"]{
        let code=transaction(method);
        for variant in 0..3{
            let mut w=request();
            match method{
                "createAppData"=>item(&mut w,&args("dev.fixture"),true),
                "createAppDataBatched"=>{w.i32(1);item(&mut w,&args("dev.fixture"),false);}
                "migrateAppData"=>{w.i32(-1).string("dev.fixture").i32(0).i32(2);}
                "fixupAppData"=>{w.i32(-1).i32(0);}
                _=>{w.i32(-1).i32(0).i32(2);}
            }
            let objects:&[u64]=if variant==2{&[0]}else{&[]};
            if variant==1{w.i32(123);}
            EFFECTS.store(0,Relaxed);
            let status=Reader::new(&invoke(code,AID_SYSTEM,&w,objects)).i32().unwrap();
            let effects=EFFECTS.load(Relaxed);
            if variant==0{assert_eq!((status,effects),(0,1));}
            println!("{method} variant={variant} status={status} calls={effects}");
            assert_eq!(Reader::new(&invoke(code,10042,&w,objects)).i32().unwrap(),EX_SECURITY);
            assert_eq!(EFFECTS.load(Relaxed),effects);
        }
    }
}
""")
