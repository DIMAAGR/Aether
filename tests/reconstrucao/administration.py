"""Control resource lifetimes without opening the host's application directories."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function, pilot

VISUAL = ROOT / "src/core/app/activity/visual"

USAGE = r"""
use std::{fs,io::{self,ErrorKind},path::{Path,PathBuf},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
static COPIES:AtomicUsize=AtomicUsize::new(0);
#[derive(Default)] struct Usage {bytes:u64,files:u64}
struct File {raw:fs::File,path:PathBuf}
impl File {
    fn open(path:PathBuf)->io::Result<Self>{Ok(Self{raw:fs::File::open(&path)?,path})}
    fn try_clone(&self)->io::Result<Self>{
        COPIES.fetch_add(1,Relaxed);
        Ok(Self{raw:self.raw.try_clone()?,path:self.path.clone()})
    }
}
mod files {
    use super::*;
    pub fn open_directory(dir:&File,name:&[u8])->io::Result<File>{
        assert!(dir.raw.metadata()?.is_dir());
        if name==b"denied" {return Err(ErrorKind::PermissionDenied.into())}
        File::open(dir.path.join(std::str::from_utf8(name).unwrap()))
    }
    pub fn entries(dir:&File)->io::Result<Vec<(Vec<u8>,bool)>> {
        fs::read_dir(&dir.path)?.map(|e|{
            let e=e?;
            Ok((e.file_name().as_encoded_bytes().to_vec(),e.file_type()?.is_dir()))
        }).collect()
    }
    pub struct Entry{pub metadata:fs::Metadata}
    pub fn entry(dir:&File,name:&[u8])->io::Result<Entry>{
        Ok(Entry{metadata:dir.path.join(std::str::from_utf8(name).unwrap()).symlink_metadata()?})
    }
}
mod container {
    use super::*;
    pub fn located(name:&str)->io::Result<File>{File::open(name.into())}
    pub fn storage_root()->io::Result<File>{File::open("shared".into())}
}
mod android {pub mod activity {pub mod authority {
    #[derive(Default)] pub struct Occupied {pub code:u64,pub data:u64,pub cache:u64,pub external_cache:u64}
}}}
mod administration {
    use super::*;
    METHODS
    pub fn check(name:&str)->io::Result<()>{
        let dir=container::located(name)?;
        let mut usage=Usage::default();
        assert!(!part(&dir,&["runtime","missing"],&mut usage)?);
        assert_eq!(part(&dir,&["package","denied"],&mut usage).unwrap_err().kind(),ErrorKind::PermissionDenied);
        assert_eq!(usage.files,0);
        assert!(part(&dir,&[],&mut usage)?);
        assert_eq!((usage.bytes,usage.files),(29,7));
        let data=data(&dir)?;
        assert_eq!((data.bytes,data.files),(18,6));
        assert!(dir.raw.metadata()?.is_dir());
        assert_eq!(COPIES.swap(0,Relaxed),0,"duplicate root for directory measurement");
        let stats=occupied(name)?;
        assert_eq!((stats.code,stats.data,stats.cache,stats.external_cache),(11,38,19,5));
        assert_eq!(COPIES.swap(0,Relaxed),0,"duplicate root for occupied");
        Ok(())
    }
}
fn put(dir:impl AsRef<Path>,count:usize)->io::Result<()>{
    fs::create_dir_all(&dir)?;
    fs::write(dir.as_ref().join("sample"),vec![1;count])
}
fn main()->io::Result<()>{
    for (name,area) in [("current","data"),("old","runtime")]{
        put(format!("{name}/package"),11)?;
        for home in ["data","user_de/0"] {
            let dir=PathBuf::from(format!("{name}/{area}/volume/data/{home}/{name}"));
            put(&dir,2)?;put(dir.join("cache"),3)?;put(dir.join("code_cache"),4)?;
        }
        let shared=PathBuf::from(format!("shared/0/Android/data/{name}"));
        put(&shared,15)?;put(shared.join("cache"),5)?;
        administration::check(name)?;
    }
    Ok(())
}
"""

COPY = r"""
use std::{io::{self,ErrorKind},path::Path,sync::atomic::{AtomicUsize,Ordering::Relaxed}};
const DENIED:ErrorKind=ErrorKind::PermissionDenied;
static READS:AtomicUsize=AtomicUsize::new(0);
static LIVE:AtomicUsize=AtomicUsize::new(0);
static DURING:AtomicUsize=AtomicUsize::new(0);
static FAIL:AtomicUsize=AtomicUsize::new(0);
struct CopyBytes(Vec<u8>);
impl PartialEq<&[u8]> for CopyBytes {
    fn eq(&self,rhs:&&[u8])->bool{self.0==*rhs}
}
impl Drop for CopyBytes {fn drop(&mut self){LIVE.fetch_sub(1,Relaxed);}}
struct App;
impl App {fn filename(&self)->&str{"sample.apk"}fn identity(&self){}}
struct Node;
impl Node {
    fn metadata(&self)->io::Result<&Self>{Ok(self)}
    fn dev(&self)->u8{7}
    fn checked(&self,_:&Path)->io::Result<Self>{Ok(Node)}
}
fn identity(_:&Node)->io::Result<u8>{Ok(9)}
mod private_files {
    use super::*;
    pub fn publish(_:&Node,name:&[u8],data:&[u8],replace:bool)->io::Result<()>{
        assert_eq!(name,b"sample.apk");assert_eq!(data,b"apk");assert!(!replace);Ok(())
    }
}
fn read_source_copy(_:&Node,_:&App)->io::Result<CopyBytes>{
    let call=READS.fetch_add(1,Relaxed)+1;
    LIVE.fetch_add(1,Relaxed);
    Ok(CopyBytes(if call==FAIL.load(Relaxed){b"old".to_vec()}else{b"apk".to_vec()}))
}
mod volume{
    use super::*;
    pub struct Lease{pub binding:Node}
    impl Lease{
        pub fn acquire(_:&Node,create:bool)->io::Result<Self>{
            assert!(create);assert_eq!(READS.load(Relaxed),1);
            DURING.store(LIVE.load(Relaxed),Relaxed);
            Ok(Self{binding:Node})
        }
    }
}
mod package_cache{
    use super::*;
    pub fn stage_application(_:&volume::Lease,_:&Path,_:())->io::Result<()>{Ok(())}
}
enum LaunchLogs{Off}
fn provision_native(_:&Path,_:&Path,_:&volume::Lease,_:(),_:(),_:LaunchLogs,_:&())->io::Result<()>{
    if FAIL.load(Relaxed)==3{return Err(ErrorKind::Interrupted.into())}
    Ok(())
}
fn install(bytes:&[u8])->io::Result<()>{
    let pinned=&Node;let app=App;let dir=Path::new(".");let root=dir;let application=();let system=();
    BODY
    assert_eq!(owner,9);
    assert_eq!(LIVE.load(Relaxed),0,"source copy retained after revalidation");
    Ok(())
}
fn main(){
    for failure in [1,2,3,0] {
        FAIL.store(failure,Relaxed);
        READS.store(0,Relaxed);
        let outcome=install(b"apk").map_err(|e|e.kind());
        assert_eq!(outcome,match failure {1|2=>Err(DENIED),3=>Err(ErrorKind::Interrupted),_=>Ok(())});
        assert_eq!(READS.load(Relaxed),if matches!(failure,1|3){1}else{2});
        assert_eq!(LIVE.load(Relaxed),0);
        assert_eq!(DURING.load(Relaxed),0,"source copy retained during provisioning");
    }
}
"""


METADATA = r"""
use std::{fs::File,io::{self,ErrorKind},sync::atomic::{AtomicUsize,Ordering::Relaxed}};
const DENIED:ErrorKind=ErrorKind::PermissionDenied;
static COPIES:AtomicUsize=AtomicUsize::new(0);
static PINS:AtomicUsize=AtomicUsize::new(0);
static SETTINGS:AtomicUsize=AtomicUsize::new(0);
static CHECKS:AtomicUsize=AtomicUsize::new(0);
static FAIL:AtomicUsize=AtomicUsize::new(0);
struct Package(u8);
impl Clone for Package {
    fn clone(&self)->Self{COPIES.fetch_add(1,Relaxed);Package(self.0)}
}
struct Pin(File);
impl Drop for Pin {
    fn drop(&mut self){assert!(self.0.metadata().unwrap().is_file());PINS.fetch_sub(1,Relaxed);}
}
struct State{package:Package}
struct Stopped{state:State,code:Pin}
struct Current{stopped:Stopped}
struct App{launcher:&'static str}
struct Lease;
impl Lease {
    fn native_fresh_settings(&self,_:&(),_:&())->io::Result<()>{
        assert_eq!(PINS.load(Relaxed),1);
        SETTINGS.fetch_add(1,Relaxed);Ok(())
    }
}
struct Manifest;
impl Manifest {fn has_requested_java_libraries(&self)->bool{false}}
struct Inventory{manifest:Manifest}
struct Report{inventory:Inventory}
mod system_profile {
    use super::*;
    pub fn installation_image()->io::Result<()>{panic!("unrequested libraries")}
    pub fn resolve_optional_libraries(_:&Manifest,_:&())->io::Result<Option<()>>{unreachable!()}
}
mod android {pub mod package {pub mod authority {
    use super::super::super::*;
    pub struct Installed{pub manifest:Manifest,pub state:Package,pub libraries:Option<()>,pub signing:Option<()>,pub install_source:()}
    pub struct Info{pub application_info:Option<u8>}
    impl Installed {
        pub fn application_info(&self,user:u8,now:u8)->io::Result<u8>{
            assert_eq!((user,now),(0,4));Ok(self.state.0)
        }
        pub fn package_info(&self,user:u8,now:u8)->io::Result<Info>{
            assert_eq!((user,now),(0,4));
            Ok(Info{application_info:Some(if FAIL.load(Relaxed)==1{0}else{7})})
        }
    }
}}}
mod regime {
    use super::*;
    pub fn uptime_millis()->io::Result<u8>{Ok(4)}
    pub struct SessionSettings;
    impl SessionSettings {
        pub fn prepare(_:(),info:&u8)->io::Result<()>{assert_eq!(*info,7);Ok(())}
    }
}
mod binding_check{
    use super::*;
    pub fn failures(_:&Manifest,info:&u8,launcher:&&str)->Vec<String>{
        assert_eq!((*info,*launcher),(7,"sample.Main"));
        if FAIL.load(Relaxed)>=2 {vec!["binding".into()]}else{vec![]}
    }
}
mod pending {
    use super::*;
    pub fn verify()->io::Result<App>{
        let app=App{launcher:"sample.Main"};
        let lease=Lease;let store=();let origin=();
        let report=Report{inventory:Inventory{manifest:Manifest}};
        let check_current=||->io::Result<Current>{
            let count=CHECKS.fetch_add(1,Relaxed);
            assert_eq!(PINS.load(Relaxed),count,"released code before final verification");
            if count==1 && FAIL.load(Relaxed)==3 {return Err(DENIED.into())}
            let file=File::open("pilot.rs")?;
            PINS.fetch_add(1,Relaxed);
            Ok(Current{stopped:Stopped{state:State{package:Package(7)},code:Pin(file)}})
        };
        BODY
    }
}
fn main(){
    for failure in [1,2,3,0] {
        FAIL.store(failure,Relaxed);
        let result=pending::verify().map(|a|a.launcher).map_err(|e|e.kind());
        assert_eq!(result,match failure {1|3=>Err(DENIED),2=>Err(ErrorKind::Unsupported),_=>Ok("sample.Main")});
        assert_eq!(PINS.load(Relaxed),0);
        assert_eq!(CHECKS.swap(0,Relaxed),if failure==1{1}else{2});
        assert_eq!(SETTINGS.swap(0,Relaxed),if matches!(failure,1|3){1}else{2});
    }
    assert_eq!(COPIES.load(Relaxed),0,"duplicate projected package state");
}
"""


class Administration(unittest.TestCase):
    def test_occupied_paths(self):
        source = (VISUAL / "administration.rs").read_text()
        pilot(FRESH_COUNTER + r"""
use std::io::{self, ErrorKind};
struct File;
#[derive(Default)] struct Usage { bytes: u64 }
mod files {
    use super::*;
    pub fn open_directory(_: &File, _: &[u8]) -> io::Result<File> { Ok(File) }
}
mod container {
    use super::*;
    pub fn located(_: &str) -> io::Result<File> { Ok(File) }
    pub fn storage_root() -> io::Result<File> { Ok(File) }
}
mod android {pub mod activity {pub mod authority {
    #[derive(Default)] pub struct Occupied {pub code:u64,pub data:u64,pub cache:u64,pub external_cache:u64}
}}}
mod administration {
    use super::*;
    fn part(_: &File, path: &[&str], usage: &mut Usage) -> io::Result<bool> {
        usage.bytes = match path {
            ["package"] => 1,
            ["data","volume","data","data","pkg"] => 2,
            ["data","volume","data","user_de","0","pkg"] => 4,
            ["data","volume","data","data","pkg","cache"] => 8,
            ["data","volume","data","data","pkg","code_cache"] => 16,
            ["data","volume","data","user_de","0","pkg","cache"] => 32,
            ["data","volume","data","user_de","0","pkg","code_cache"] => 64,
            ["0","Android","data","pkg"] => 128,
            ["0","Android","data","pkg","cache"] => 256,
            _ => panic!("unexpected path {path:?}"),
        };
        Ok(true)
    }
""" + function(source, "occupied") + r"""
}
fn main() {
    FRESH.store(0,Relaxed);
    let stats = administration::occupied("pkg").unwrap();
    let allocations = FRESH.load(Relaxed);
    assert_eq!((stats.code,stats.data,stats.cache,stats.external_cache),(1,134,376,256));
    assert_eq!(allocations,0);
}
""")

    def test_borrow_usage_root(self):
        source = (VISUAL / "administration.rs").read_text()
        body = "\n".join(function(source, n) for n in ("measure", "part", "data", "occupied"))
        pilot(USAGE.replace("METHODS", body))

    def test_source_copy_lifetime(self):
        source = function((VISUAL / "pending.rs").read_text(), "install")
        start = source.index("private_files::publish(pinned, app.filename()")
        end = source.index("package_cache::check_pending_state(", start)
        pilot(COPY.replace("BODY", source[start:end]))

    def test_pending_metadata(self):
        text = (VISUAL / "pending.rs").read_text()
        source = function(text.replace("pub fn verify_pending_app", "fn verify_pending_app"), "verify_pending_app")
        start = source.index("let current = check_current()?")
        pilot(METADATA.replace("BODY", source[start:source.rindex("}")]))
