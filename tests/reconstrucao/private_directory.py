"""Private directory creation decisions with isolated filesystem operations."""
import unittest

from .container_source import BASE
from .selecao import ROOT, function, pilot


def creation_helpers():
    source = (ROOT / "src/platforms/macos/private_files/directory.rs").read_text()
    return "\n".join(function(source, name) for name in (
        "make_directory_if_missing", "ensure_directory"))


class PrivateDirectory(unittest.TestCase):
    def test_runtime_commit(self):
        recovery = (BASE.parent / "recovery.rs").read_text()
        pilot(r'''
use std::{io, path::{Path,PathBuf}, rc::Rc, cell::RefCell};
type AdmittedApp = ();
type LaunchLogs = ();
type Regime = ();
enum Window { Interactive(u32) }
struct Opening {hold:Window, logs:(), start:Option<()>, regime:(), container:bool}
struct File(&'static str);
struct Reservation(File);
thread_local! {
    static EVENTS: RefCell<Vec<&'static str>> = RefCell::new(Vec::new());
    static MODE: RefCell<&'static str> = RefCell::new("");
}
fn mode(name:&str)->bool { MODE.with_borrow(|m| *m == name) }
fn event(name:&'static str) { EVENTS.with_borrow_mut(|v|v.push(name)); }
impl File {
    fn metadata(&self) -> io::Result<&str> {Ok(self.0)}
    fn sync_all(&self) -> io::Result<()> {
        event(self.0);
        if mode("sync") && self.0=="parent" {return Err(io::ErrorKind::Other.into())}
        Ok(())
    }
}
fn stage(_:&File)->io::Result<String> {Ok("stage".into())}
fn reserve(_:&Path)->io::Result<Reservation> {Ok(Reservation(File("stage")))}
fn create_admitted(_:(),_:Vec<u8>,_:Opening,root:Option<&Path>,_:&Path,_:&Rc<Reservation>)
    ->io::Result<bool> {assert!(root.is_none());Ok(!mode("refused"))}
struct NativeFreshSettingsProof;
impl NativeFreshSettingsProof {
    fn keep(pinned:&File,data:&File)->io::Result<()> {
        assert_eq!((pinned.0,data.0),("stage","data"));event("proof");Ok(())
    }
}
mod private_files {
    use super::*;
    pub fn make_directory(_:&File,n:&[u8])->io::Result<()> {
        assert_eq!(n,b"data");event("make");
        if mode("denied") {return Err(io::ErrorKind::PermissionDenied.into())}
        if mode("exists") {return Err(io::ErrorKind::AlreadyExists.into())}
        Ok(())
    }
    pub fn open_directory(_:&File,n:&[u8])->io::Result<File> {
        if n==b"stage" {return Ok(File(if mode("changed") {"other"} else {"stage"}))}
        assert_eq!(n,b"data");event("open");
        if mode("invalid") {return Err(io::ErrorKind::InvalidData.into())}
        Ok(File("data"))
    }
    pub fn same_directory(a:&&str,b:&&str)->bool {a==b}
    pub fn rename(src:&File,from:&[u8],dest:&File,to:&[u8],replace:bool)->io::Result<()> {
        assert!(!replace);
        if to==b"runtime" {
            assert_eq!((src.0,dest.0),("parent","parent")); assert_eq!(from,b"stage");
            if mode("collision") {event("collision");return Err(io::ErrorKind::AlreadyExists.into())}
        }
        match to {b"volume"=>event("volume"),b"runtime"=>event("runtime"),_=>panic!()}
        Ok(())
    }
    pub fn remove_tree(_:&File,n:&[u8],pinned:&File)->io::Result<()> {
        assert_eq!(n,b"stage");assert_eq!(pinned.0,"stage");event("cleanup");
        if mode("cleanup_error") {return Err(io::ErrorKind::PermissionDenied.into())}
        Ok(())
    }
''' + creation_helpers() + "\n}\n" + function(recovery, "finish_runtime") + "\n" + function(recovery, "prepare_runtime") + r'''
fn main(){
    for name in ["refused","changed","denied","invalid","exists","new","collision","sync"] {
        MODE.set(name);
        let result=prepare_runtime((),vec![],(),(),&File("parent"),Path::new("p"));
        let events=EVENTS.take();
        match name {
            "collision"=>{assert_eq!(result.unwrap_err().kind(),io::ErrorKind::AlreadyExists);
                assert_eq!(events,["make","open","proof","volume","data","stage","collision","cleanup"])}
            "sync"=>{assert_eq!(result.unwrap_err().kind(),io::ErrorKind::Other);
                assert_eq!(events,["make","open","proof","volume","data","stage","runtime","parent"])}
            "refused"=>{assert!(!result.unwrap());assert_eq!(events,["cleanup"])}
            "changed"=>{assert_eq!(result.unwrap_err().kind(),io::ErrorKind::PermissionDenied);
                        assert_eq!(events,["cleanup"])}
            "denied"=>{assert_eq!(result.unwrap_err().kind(),io::ErrorKind::PermissionDenied);
                       assert_eq!(events,["make","cleanup"])}
            "invalid"=>{assert_eq!(result.unwrap_err().kind(),io::ErrorKind::InvalidData);
                        assert_eq!(events,["make","open","cleanup"])}
            _=>{assert!(result.unwrap());
                assert_eq!(events,["make","open","proof","volume","data","stage","runtime","parent"])}
        }
    }
    MODE.set("cleanup_error");
    let error=finish_runtime(&File("parent"),"stage",&File("stage"),Err(io::ErrorKind::InvalidData.into()));
    assert_eq!(error.unwrap_err().kind(),io::ErrorKind::PermissionDenied);
    assert_eq!(EVENTS.take(),["cleanup"]);
}
''')

    def test_shared_storage_first_user(self):
        removal = (BASE / "removal.rs").read_text()
        start = removal.index("const STANDARD_DIRECTORIES:")
        directories = removal[start:removal.index("\n];", start) + 3]
        pilot(r'''
use std::{fs, io::{self, ErrorKind}, path::{Path, PathBuf}, sync::{Barrier,
    atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}}};
type File = PathBuf;
static FIRST: AtomicBool = AtomicBool::new(true);
static ROOT_OPENS: AtomicUsize = AtomicUsize::new(0);
static STANDARD_CREATES: AtomicUsize = AtomicUsize::new(0);
static CREATORS: std::sync::LazyLock<Barrier> = std::sync::LazyLock::new(|| Barrier::new(2));
fn managed(home: &Path, leaf: &[u8], create: bool) -> io::Result<File> {
    assert!(create);
    assert_eq!(leaf, b"Storage");
    Ok(home.join("Storage"))
}
mod files {
    use super::*;
    pub fn make_directory(dir: &File, name: &[u8]) -> io::Result<()> {
        if name == b"0" && FIRST.load(SeqCst) { CREATORS.wait(); }
        if name == b"Alarms" { STANDARD_CREATES.fetch_add(1, SeqCst); }
        if name == b"denied" { return Err(ErrorKind::PermissionDenied.into()); }
        fs::create_dir(dir.join(std::str::from_utf8(name).unwrap()))
    }
    pub fn open_directory(dir: &File, name: &[u8]) -> io::Result<File> {
        if name == b"0" { ROOT_OPENS.fetch_add(1, SeqCst); }
        assert_ne!(name, b"denied");
        let child = dir.join(std::str::from_utf8(name).unwrap());
        if !fs::symlink_metadata(&child)?.is_dir() { return Err(ErrorKind::InvalidData.into()); }
        Ok(child)
    }
''' + creation_helpers() + "\n}\n" + directories + "\nmod storage {\nuse super::*;\n"
              + function(removal, "storage_of") + r'''
}
fn main() {
    let home = Path::new(".");
    fs::create_dir("Storage").unwrap();
    std::thread::scope(|scope| {
        for pkg in ["com.a", "com.b"] {
            scope.spawn(move || storage::storage_of(home, pkg).unwrap());
        }
    });
    FIRST.store(false, SeqCst);
    let root = home.join("Storage/0");
    for name in STANDARD_DIRECTORIES { assert!(root.join(name).is_dir()); }
    for pkg in ["com.a","com.b"] {
        for area in ["data","obb"] {
            assert!(root.join("Android").join(area).join(pkg).is_dir());
        }
    }
    fs::remove_dir(root.join("Alarms")).unwrap();
    storage::storage_of(home, "com.a").unwrap();
    assert!(!root.join("Alarms").exists());
    assert!(root.join("Android/media").is_dir());
    assert!(storage::storage_of(home, "denied").is_err_and(|e| e.kind()==ErrorKind::PermissionDenied));
    fs::write(root.join("Android/data/com.file"), b"keep").unwrap();
    assert!(storage::storage_of(home, "com.file").is_err_and(|e| e.kind()==ErrorKind::InvalidData));
    let opens = ROOT_OPENS.load(SeqCst);
    let attempts = STANDARD_CREATES.load(SeqCst);
    println!("root_opens={opens} standard_attempts={attempts}");
    assert_eq!((opens,attempts), (5,1));
}
''')
