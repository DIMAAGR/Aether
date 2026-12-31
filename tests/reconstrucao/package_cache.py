"""AET-247. Count root duplication and observe the actual publication method."""
import unittest

from .selecao import ROOT, function
from .constant_modules import pilot

SOURCE = ROOT / "src/core/app/activity/package_cache/mod.rs"

FILES = r"""
use std::{fs,io,path::{Path,PathBuf},os::unix::fs::{MetadataExt,PermissionsExt},
    sync::atomic::{AtomicUsize,Ordering::Relaxed}};
const VERSION:&[u8]=b"version";
const INVALID:io::ErrorKind=io::ErrorKind::InvalidData;
static DUP:AtomicUsize=AtomicUsize::new(0);
static DIRS:AtomicUsize=AtomicUsize::new(0);
static VERSION_READS:AtomicUsize=AtomicUsize::new(0);
static BAD_UID:AtomicUsize=AtomicUsize::new(0);
mod libc {
    pub unsafe fn geteuid()->u32 {
        use std::os::unix::fs::MetadataExt;
        let uid=std::fs::metadata(".").unwrap().uid();
        if super::BAD_UID.load(super::Relaxed) == 1 {uid.wrapping_add(1)} else {uid}
    }
}
#[derive(Debug)]
struct File(fs::File,PathBuf);
impl File {
    fn try_clone(&self)->io::Result<Self>{
        DUP.fetch_add(1,Relaxed);
        Ok(File(self.0.try_clone()?,self.1.clone()))
    }
    fn metadata(&self)->io::Result<fs::Metadata>{
        VERSION_READS.fetch_add(1,Relaxed);
        self.0.metadata()
    }
}
mod private_files {
    use super::*;
    fn child(parent:&File,n:&[u8])->io::Result<File>{
        let name=std::str::from_utf8(n).unwrap();
        if name.is_empty() || name==".." || name=="." || name.contains('/') {
            return Err(INVALID.into())
        }
        let p=parent.1.join(name);
        if p.symlink_metadata()?.is_symlink(){return Err(io::ErrorKind::PermissionDenied.into())}
        Ok(File(fs::File::open(&p)?,p))
    }
    pub fn open_directory(parent:&File,n:&[u8])->io::Result<File>{
        DIRS.fetch_add(1,Relaxed);
        let f=child(parent,n)?;
        if !f.0.metadata()?.is_dir(){return Err(INVALID.into())}
        Ok(f)
    }
    pub fn open(parent:&File,n:&[u8],r:bool,w:bool,c:bool)->io::Result<File>{
        assert_eq!((r,w,c),(true,false,false));
        child(parent,n)
    }
}
fn root()->File{File(fs::File::open(".").unwrap(),PathBuf::from("."))}
"""

PUBLISH = r"""
use std::{io,fs::FileTimes,time::SystemTime,cell::RefCell};
const INVALID:io::ErrorKind=io::ErrorKind::InvalidData;
#[derive(Copy,Clone,PartialEq,Eq)]
enum Fault {None,Pre,Post,Manifest,AfterRename}
#[derive(Default)]
struct Trace{ops:Vec<&'static str>,addr:usize,bytes:Vec<u8>,fault:Option<Fault>}
thread_local!{static TRACE:RefCell<Trace>=RefCell::default();}
fn mark(name:&'static str){TRACE.with_borrow_mut(|t|t.ops.push(name));}
fn fail(f:Fault)->bool{TRACE.with_borrow(|t|t.fault==Some(f))}
#[derive(Clone,Copy,Debug,PartialEq)]
struct Metadata(u64);
impl Metadata {
    fn nlink(&self)->u64{1}
    fn ino(&self)->u64{self.0}
    fn modified(&self)->io::Result<SystemTime>{Ok(SystemTime::UNIX_EPOCH)}
}
struct File(u64);
impl File {
    fn metadata(&self)->io::Result<Metadata>{Ok(Metadata(self.0))}
    fn set_times(&self,_:FileTimes)->io::Result<()>{mark("set_times");Ok(())}
}
struct Package {
    guest:String, digest:String, cache_name:String, cache_digest:String,
    dest:File, source:File, empty:Metadata, origin:Metadata, version:Metadata, single:bool
}
struct Pending{packages:Vec<Package>,manifest:Metadata,content:Vec<u8>,deferred:Vec<u8>,snapshot:File}
use std::path::Path;
mod snapshot {use super::*;
    pub fn open_session(_: &Path)->io::Result<File>{mark("session"); Ok(File(4))}
}
fn matches(_:&File,_:&str,_:&str,_:SystemTime)->io::Result<bool>{Ok(true)}
fn optional(result:io::Result<bool>)->io::Result<bool>{result}
fn same_version(a:&Metadata,b:&Metadata)->io::Result<()>{assert_eq!(a,b);Ok(())}
fn unchanged(_:&File,name:&str,version:&Metadata)->io::Result<()>{
    assert_eq!(name,"base.apk");
    assert_eq!(version.ino(),2);
    let after=TRACE.with_borrow(|t| t.ops.contains(&"rename"));
    mark(if after{"check_after"}else{"check_before"});
    if fail(if after{Fault::Post}else{Fault::Pre}) {return Err(INVALID.into());}
    Ok(())
}
fn check_manifest(_:&str,_:&Metadata,bytes:&[u8],_:&File)->io::Result<()> {
    assert_eq!(bytes,b"original\n");
    mark("named");
    if fail(Fault::Manifest){return Err(INVALID.into())}
    Ok(())
}
mod app_snapshot {
    use super::*;
    pub fn source(_:&File,guest:&str)->io::Result<File>{
        if guest=="/manifest.txt" {
            let after=TRACE.with_borrow(|t|t.ops.contains(&"rename"));
            return Ok(File(if !after {3} else if fail(Fault::AfterRename) {99} else {5}));
        }
        Ok(File(2))
    }
}
mod private_files {
    use super::*;
    pub fn clone_file(_:&File,_:&File,_:&[u8])->io::Result<()>{mark("clone_apk");Ok(())}
    pub fn entries(_:&File)->io::Result<Vec<()>>{Ok(vec![()])}
    pub fn publish(_:&File,name:&[u8],bytes:&[u8],replace:bool)->io::Result<u64>{
        assert!(replace);assert_eq!(name,b"manifest.txt");
        mark("rename");
        TRACE.with_borrow_mut(|t|{t.addr=bytes.as_ptr() as usize;t.bytes=bytes.to_vec();});
        Ok(5)
    }
}
mod system_profile {
    use super::*;
    pub fn verify(_:&File,_:&str)->io::Result<()>{mark("verify");Ok(())}
}
impl Pending {
    fn check(&self,_:&Path)->io::Result<()> {mark("check"); Ok(())}
"""

RUN = r"""
}
fn main(){
    for fault in [Fault::Pre,Fault::Manifest,Fault::AfterRename,Fault::Post,Fault::None] {
        TRACE.with_borrow_mut(|t|*t=Trace{fault:Some(fault),..Default::default()});
        let mut content=Vec::with_capacity(256);
        content.extend_from_slice(b"original\n");
        let addr=content.as_ptr() as usize;
        let package=Package{guest:"/sys/base.apk".into(),digest:"pin".into(),
            cache_name:"cached".into(),cache_digest:"p".into(),dest:File(1),source:File(2),
            empty:Metadata(1),origin:Metadata(3),version:Metadata(2),single:true};
        let pending=Pending{packages:vec![package],manifest:Metadata(3),content,
            deferred:b"deferred\n".to_vec(),snapshot:File(4)};
        let result=pending.publish(Path::new("."),Some(&File(6)),||{mark("framework");Ok(2)});
        if fault==Fault::None{assert_eq!(result.unwrap(),[1,2]);}
        else {assert_eq!(result.unwrap_err().kind(),INVALID);}
        TRACE.with_borrow(|t|{
            let published=!matches!(fault,Fault::Pre|Fault::Manifest);
            assert_eq!(t.ops.contains(&"rename"),published);
            assert_eq!(t.ops.contains(&"check_after"),matches!(fault,Fault::Post|Fault::None));
            if published {assert_eq!(t.bytes,b"original\ndeferred\n");}
            if fault==Fault::None {
                assert_eq!(t.ops,["clone_apk","verify","set_times","framework","check",
                    "check_before","named","rename","session","check_after"]);
                assert_eq!(t.addr,addr,"copied the bound manifest despite spare capacity");
            }
        });
    }
}
"""


class PackageCache(unittest.TestCase):
    def test_cache_root(self):
        host = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
        check = function(host, "is_private_directory")
        body = function(SOURCE.read_text(), "cache_dir")
        self.assertIn("private_files::is_private_directory(", body)
        self.assertNotIn("geteuid", body)
        files = FILES.replace("mod private_files {", "mod private_files {\n" + check)
        pilot(files + body + r"""
fn main(){
    let root=root();
    assert_eq!(cache_dir(&root).unwrap_err().kind(),io::ErrorKind::NotFound);
    let levels=["data","data/system","data/system/package_cache","data/system/package_cache/version"];
    for part in levels { fs::create_dir(part).unwrap();fs::set_permissions(part,fs::Permissions::from_mode(0o700)).unwrap(); }
    for part in levels {
        fs::set_permissions(part,fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(cache_dir(&root).unwrap_err().kind(),io::ErrorKind::PermissionDenied);
        fs::set_permissions(part,fs::Permissions::from_mode(0o700)).unwrap();
    }
    BAD_UID.store(1,Relaxed);
    assert_eq!(cache_dir(&root).unwrap_err().kind(),io::ErrorKind::PermissionDenied);
    BAD_UID.store(0,Relaxed);
    DIRS.store(0,Relaxed);DUP.store(0,Relaxed);VERSION_READS.store(0,Relaxed);
    let cache=cache_dir(&root).unwrap();
    assert!(cache.1.ends_with(levels[3]));
    assert!(root.0.metadata().unwrap().is_dir());
    assert_eq!(DIRS.load(Relaxed),4);
    assert_eq!(VERSION_READS.load(Relaxed),4);
    assert_eq!(DUP.load(Relaxed),0,"duplicated volume root");
}
""")

    def test_apk_root(self):
        pilot(FILES + function(SOURCE.read_text(), "apk") + r"""
fn main(){
    let root=root();
    fs::create_dir_all("sys/app").unwrap();
    fs::write("sys/app/base.apk",b"apk").unwrap();
    assert!(apk(&root,"base.apk").is_err());
    assert!(apk(&root,"sys/app").is_err());
    assert!(apk(&root,"sys/../app/base.apk").is_err());
    std::os::unix::fs::symlink("app","sys/link").unwrap();
    assert!(apk(&root,"sys/link/base.apk").is_err());
    DIRS.store(0,Relaxed);DUP.store(0,Relaxed);VERSION_READS.store(0,Relaxed);
    let (parent,file,meta)=apk(&root,"sys/app/base.apk").unwrap();
    assert!(parent.1.ends_with("sys/app"));
    assert!(root.0.metadata().unwrap().is_dir());
    assert_eq!(file.0.metadata().unwrap().ino(),meta.ino());
    assert_eq!(DIRS.load(Relaxed),2);
    assert_eq!(VERSION_READS.load(Relaxed),1);
    assert_eq!(DUP.load(Relaxed),0,"duplicated system root");
}
""")

    def test_manifest_move(self):
        text = SOURCE.with_name("product.rs").read_text()
        start = text.index("    pub(super) fn publish(")
        method = text[start:text.index("\n}", start)].replace("pub(super) fn publish(", "fn publish(")
        pilot(PUBLISH + method + RUN)
