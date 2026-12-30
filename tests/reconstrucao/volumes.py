"""Observe ownership transitions in the real environment traversal."""
import unittest

from .selecao import ROOT, function, pilot
from .private_directory import creation_helpers


class Volumes(unittest.TestCase):
    def test_hold_once_and_release_on_error(self):
        source = (ROOT / "src/core/app/activity/visual/environment.rs").read_text()
        pilot(r"""
use std::{io::{self, ErrorKind}, sync::atomic::{AtomicUsize, Ordering::SeqCst}};
static CLONES: AtomicUsize = AtomicUsize::new(0);
static HELD: AtomicUsize = AtomicUsize::new(0);
static OPENED: AtomicUsize = AtomicUsize::new(0);
static MODE: AtomicUsize = AtomicUsize::new(0);
#[derive(Debug)]
struct File(String);
impl File {
    fn try_clone(&self) -> io::Result<Self> {
        CLONES.fetch_add(1, SeqCst);
        Ok(File(self.0.clone()))
    }
}
#[derive(Debug)]
struct Held(File);
impl Held {
    fn exclusive(file: File) -> io::Result<Self> {
        if MODE.load(SeqCst) == 2 && file.0 == "/data/volume" {
            return Err(ErrorKind::WouldBlock.into());
        }
        HELD.fetch_add(1, SeqCst);
        Ok(Self(file))
    }
}
impl Drop for Held {
    fn drop(&mut self) { HELD.fetch_sub(1, SeqCst); }
}
mod files {
    use super::*;
    pub fn open_directory(parent: &File, child: &[u8]) -> io::Result<File> {
        OPENED.fetch_add(1, SeqCst);
        let name = format!("{}/{}", parent.0, std::str::from_utf8(child).unwrap());
        match (MODE.load(SeqCst), name.as_str()) {
            (1, "/runtime") | (3, _) => Err(ErrorKind::NotFound.into()),
            (4, "/runtime/volume") => Err(ErrorKind::PermissionDenied.into()),
            _ => Ok(File(name)),
        }
    }
}
mod environment {
    use super::*;
""" + function(source, "hold_app") + r"""
}
fn main() {
    let root = File(String::new());
    let mut copies = Vec::new();
    for mode in 0..5 {
        MODE.store(mode, SeqCst);
        let result = environment::hold_app(&root);
        match mode {
            2 => assert_eq!(result.unwrap_err().kind(), ErrorKind::WouldBlock),
            4 => assert_eq!(result.unwrap_err().kind(), ErrorKind::PermissionDenied),
            _ => {
                let held = result.unwrap();
                let names: Vec<_> = held.iter().map(|entry| entry.0.0.as_str()).collect();
                let expected = match mode {
                    0 => vec!["/volume", "/runtime", "/runtime/volume", "/data", "/data/volume"],
                    1 => vec!["/volume", "/data", "/data/volume"],
                    _ => vec![],
                };
                assert_eq!(names, expected);
                assert_eq!(HELD.load(SeqCst), expected.len());
            }
        }
        assert_eq!(OPENED.swap(0, SeqCst), [5, 4, 5, 3, 3][mode]);
        assert_eq!(HELD.load(SeqCst), 0);
        copies.push(CLONES.swap(0, SeqCst));
    }
    println!("copies {copies:?}");
    assert_eq!(copies, [0; 5]);
}
""")

    def test_environment_precheck_streams_without_trusting_length(self):
        source = (ROOT / "src/core/app/activity/visual/environment.rs").read_text()
        private = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
        check = source[source.index("    pub(super) fn check(&self, app:"):]
        check = check[:check.index("\n    }") + 6]
        methods = [function(private, name) for name in [
            "read_object", "read_versioned_object", "same_version",
        ]]
        if "fn open_private_object" in private:
            methods.append(function(private, "open_private_object"))
        pilot(r"""
use std::{io::{self,ErrorKind,Read},fs::{self,File},os::unix::fs::PermissionsExt,
    sync::atomic::{AtomicUsize,Ordering::SeqCst}};
const SOURCE_LIMIT:u64 = 131072;
static FULL:AtomicUsize=AtomicUsize::new(0);
static STREAM:AtomicUsize=AtomicUsize::new(0);
static MUTATE:AtomicUsize=AtomicUsize::new(0);
struct AdmittedApp;
impl AdmittedApp {
    fn stem(&self)->&str{"app"}
    fn digest(&self)->&str{"ok"}
}
fn sha256_hex(data:&[u8])->String{
    FULL.fetch_add(data.len(),SeqCst);
    if data.iter().all(|&v|v==7) {"ok".into()} else {"bad".into()}
}
mod shared {pub mod algorithms {pub mod digest {
    use super::super::super::*;
    pub fn sha256_matches(mut src:&File, range:std::ops::RangeInclusive<u64>, expected:&str)->io::Result<bool>{
        assert_eq!(expected,"ok");
        assert_eq!(*range.start(),src.metadata()?.len());
        assert_eq!(*range.end(),src.metadata()?.len());
        let mut count=0;
        let mut ok=true;
        loop {
            let mut block=[0;8192];
            let n=src.read(&mut block)?;
            if n==0 {break}
            ok &= block[..n].iter().all(|&v|v==7);
            count+=n;
        }
        STREAM.fetch_add(count,SeqCst);
        if MUTATE.load(SeqCst)!=0 {src.set_len(1)?;}
        Ok(ok && range.contains(&(count as u64)))
    }
}}}
mod files {
    use super::*;
    pub fn open_directory(_: &File,name:&[u8])->io::Result<File>{
        assert_eq!(name,b"runtime"); File::open(".")
    }
    fn open(_: &File,name:&[u8],read:bool,write:bool,create:bool)->io::Result<File>{
        assert_eq!(name,b"app.apk");assert!(read && !write && !create);
        // The harness can mutate through this descriptor to model another writer.
        File::options().read(true).write(true).open("app.apk")
    }
""" + "\n".join(methods) + r"""
}
mod environment {
    use super::*;
    pub struct Area {pub parent:File}
    impl Area {
""" + check + r"""
    }
}
fn main()->io::Result<()>{
    let area=environment::Area{parent:File::open(".")?};
    let check=||area.check(AdmittedApp);
    let invalid=||assert_eq!(check().unwrap_err().kind(),ErrorKind::InvalidData);
    assert_eq!(check().unwrap_err().kind(),ErrorKind::PermissionDenied);
    let path="app.apk";
    fs::write(path,vec![7u8;SOURCE_LIMIT as usize])?;
    fs::set_permissions(path,fs::Permissions::from_mode(0o640))?;
    invalid();
    fs::set_permissions(path,fs::Permissions::from_mode(0o600))?;
    fs::hard_link(path,"other")?;
    invalid();
    fs::remove_file("other")?;
    check()?;
    let counts=(FULL.load(SeqCst),STREAM.load(SeqCst));
    fs::write(path,[1u8])?;
    assert_eq!(check().unwrap_err().kind(),ErrorKind::PermissionDenied);
    fs::write(path,vec![7u8;SOURCE_LIMIT as usize+1])?;
    invalid();
    println!("materialized, streamed {counts:?}");
    assert_eq!(counts,(0,SOURCE_LIMIT as usize));
    fs::write(path,[7u8;5])?;
    MUTATE.store(1,SeqCst);
    invalid();
    Ok(())
}
""")

    def test_read_and_map_share_admission_but_not_empty_content(self):
        private = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
        methods = "\n".join(function(private, name) for name in [
            "open_private_object", "read_versioned_object", "map_versioned_object", "same_version",
        ])
        pilot(r"""
use std::{io, fs::{self, File}, os::unix::fs::PermissionsExt};
mod memory {pub mod file {
    pub struct ReadOnlyMap(pub usize);
    impl ReadOnlyMap{
        pub fn new(_file:std::fs::File,len:usize)->std::io::Result<Self>{Ok(Self(len))}
    }
}}
mod files{
    use super::*;
    fn open(_: &File,name:&[u8],read:bool,write:bool,create:bool)->io::Result<File>{
        assert!(read && !write && !create);
        File::open(std::str::from_utf8(name).unwrap())
    }
""" + methods + r"""
}
fn main()->io::Result<()>{
    let root=File::open(".")?;
    let read=|size|files::read_versioned_object(&root,b"pin",size);
    let map=|size|files::map_versioned_object(&root,b"pin",size);
    fs::write("pin",b"")?;
    fs::set_permissions("pin",fs::Permissions::from_mode(0o600))?;
    assert!(read(0)?.0.is_empty());
    assert!(map(0).is_err());
    fs::write("pin",b"abc")?;
    assert_eq!(read(3)?.0,b"abc");
    assert_eq!(map(3)?.0.0,3);
    assert!(read(2).is_err() && map(2).is_err());
    fs::hard_link("pin","other")?;
    assert!(read(3).is_err() && map(3).is_err());
    fs::remove_file("other")?;
    fs::set_permissions("pin",fs::Permissions::from_mode(0o644))?;
    assert!(read(3).is_err() && map(3).is_err());
    fs::set_permissions("pin",fs::Permissions::from_mode(0o600))?;
    assert_eq!(read(usize::MAX)?.0,b"abc");
    Ok(())
}
""")

    def test_catalog_volume_observation_matches_serialized_record(self):
        pilot(self.catalog_fixture() + r"""
fn main(){
    let new=|dev|File{dev,reads:Cell::new(0)};
    let dir=new(10);
    let volume=new(10);
    let check=|vol:&File,digest:&str|Entry::resolve_with_digest(&dir,vol,AdmittedApp,digest,&[]);
    assert!(matches!(check(&volume,"bad"),Err(e) if e.kind()==DENIED));
    assert_eq!(volume.reads.get(),0);
    assert!(matches!(check(&new(20),"digest"),Err(e) if e.kind()==DENIED));
    check(&volume,"digest").unwrap();
    assert_eq!(dir.reads.get(),2);
    assert_eq!(volume.reads.get(),1);
}
""")

    @staticmethod
    def catalog_fixture():
        text = (ROOT / "src/core/app/activity/catalog.rs").read_text()
        record = text[text.index("    fn record("):text.index("    /// The launcher record")]
        resolve = text[text.index("    pub(super) fn resolve_with_digest("):]
        resolve = resolve[:resolve.index("    /// Setup follows")].replace(
            '#[cfg(feature = "telemetry")]', '')
        return r"""
use std::{cell::Cell,io};
const DENIED:io::ErrorKind=io::ErrorKind::PermissionDenied;
const NAME:&[u8]=b"launcher-v1";
struct File { dev:u64, reads:Cell<usize> }
struct Metadata(u64);
impl Metadata { fn dev(&self)->u64{self.0} fn ino(&self)->u64{98} }
impl File {
    fn metadata(&self)->io::Result<Metadata>{
        self.reads.set(self.reads.get()+1);
        Ok(Metadata(self.dev))
    }
}
fn identity(_: &File)->io::Result<[u8;16]>{Ok([0;16])}
#[derive(Clone,Copy)] struct AdmittedApp;
impl AdmittedApp {fn digest(self)->&'static str{"digest"} fn package(self)->&'static str{"pkg"}}
#[derive(Clone,Copy)] struct Entry {owner:[u8;16],app:AdmittedApp,signer:&'static str,component:&'static str}
fn same_record(_: &[u8],expected:&str)->bool{
    assert_eq!(expected,"AET1 00000000000000000000000000000000 10 98 digest sig pkg main 1\n");
    true
}
mod private_files {
    use super::*;
    pub fn read_object(_: &File,_:&[u8],_:usize)->io::Result<(Vec<u8>,u64)>{ Ok((vec![],1)) }
    pub fn publish(_: &File,_:&[u8],_:&[u8],_:bool)->io::Result<()>{panic!("unexpected write")}
}
mod catalog {
    use super::*;
    impl Entry {
        fn pinned(app:AdmittedApp,owner:[u8;16])->io::Result<Self>{
            Ok(Self{owner,app,signer:"sig",component:"main"})
        }
        fn inspect(self,_:&[u8])->io::Result<()>{panic!("unexpected inspection")}
""" + record + resolve + r"""
    }
}
"""

    def test_room_reuses_opened_volume_and_still_checks_binding(self):
        activity = ROOT / "src/core/app/activity"
        visual = (activity / "visual/mod.rs").read_text()
        volume = (activity / "volume.rs").read_text()
        room = visual[visual.index("struct Room {"):visual.index("/// Installation state")]
        lease = volume[volume.index("    pub(super) fn acquire(parent:"):
                       volume.index("    // The adapter must keep")]
        pilot(r"""
use std::{io, path::{Path,PathBuf}, rc::Rc, sync::atomic::{AtomicUsize,Ordering::SeqCst}};
static STYLE:AtomicUsize=AtomicUsize::new(0);
static OPENS:AtomicUsize=AtomicUsize::new(0);
static COPIES:AtomicUsize=AtomicUsize::new(0);
static CHECKS:AtomicUsize=AtomicUsize::new(0);
struct File(usize);
impl File {
    fn try_clone(&self)->io::Result<File>{COPIES.fetch_add(1,SeqCst);Ok(File(self.0))}
    fn as_fd(&self)->usize{self.0}
}
struct Reservation(File);
fn reserve(_: &Path)->io::Result<Reservation>{Ok(Reservation(File(1)))}
mod package_cache{
    use super::*;
    pub fn directory(path:&Path)->io::Result<File>{
        assert_eq!(path, Path::new("app/data")); Ok(File(2))
    }
}
mod private_files{
    use super::*;
""" + creation_helpers() + r"""
    pub fn make_directory(_:&File,_:&[u8])->io::Result<()>{panic!("must not create")}
    pub fn open_directory(parent:&File,name:&[u8])->io::Result<File>{
        match (parent.0,name){
            (1,b"volume")=>{
                OPENS.fetch_add(1,SeqCst);
                match STYLE.load(SeqCst){
                    1=>Err(io::ErrorKind::NotFound.into()),
                    2=>Err(io::ErrorKind::PermissionDenied.into()),
                    _=>Ok(File(10)),
                }
            }
            (2,b"volume")=>{OPENS.fetch_add(1,SeqCst); Ok(File(20))}
            (10,b"data") if STYLE.load(SeqCst)==4=>Err(io::ErrorKind::NotFound.into()),
            (10|20,b"data")=>Ok(File(parent.0+1)),
            _=>panic!("unexpected root"),
        }
    }
}
mod platforms {pub mod memory {pub mod file {
    pub fn lock_exclusive(_:usize)->std::io::Result<()>{Ok(())}
}}}
mod volume{
    use super::*;
    fn key(file:&File)->io::Result<usize>{Ok(file.0)}
    pub struct Binding{root:usize,data:usize}
    impl Binding{
        pub fn checked(&self,path:&Path)->io::Result<()>{
            CHECKS.fetch_add(1,SeqCst);
            assert_eq!(self.data,self.root+1);
            assert_eq!(path, Path::new(if self.root==10{"app/runtime/volume"}else{"app/data/volume"}));
            if STYLE.load(SeqCst)==3{return Err(io::ErrorKind::PermissionDenied.into());}
            Ok(())
        }
    }
    pub struct Lease{root:File,data:File,pub binding:Binding}
    impl Lease {
""" + lease + r"""
    }
}
""" + room + r"""
fn main(){
    let mut counts=Vec::new();
    for style in 0..5{
        STYLE.store(style,SeqCst);
        let result=Room::open(Path::new("app/runtime"));
        match style{
            0|1=>assert!(result.is_ok()),
            2|3=>assert!(matches!(result,Err(e) if e.kind()==io::ErrorKind::PermissionDenied)),
            _=>assert!(matches!(result,Err(e) if e.kind()==io::ErrorKind::NotFound)),
        }
        counts.push((OPENS.swap(0,SeqCst),COPIES.swap(0,SeqCst),CHECKS.swap(0,SeqCst)));
    }
    println!("volume opens, parent duplicates, binding checks {counts:?}");
    assert_eq!(counts,[(1,0,1),(2,0,1),(1,0,0),(1,0,1),(1,0,0)]);
}
""")
