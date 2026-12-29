"""Synthetic launch inventory and pure SBPL construction. No bundle or host grants."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


MAC = ROOT / "src/platforms/macos"


class LauncherHost(unittest.TestCase):
    def test_inventory_cost(self):
        source = (MAC / "app_launcher.rs").read_text()
        identity = source[source.index("fn identifier("):source.index("fn folder(")]
        inventory = source[source.index("/// The launchers of one package"):source.index("pub(crate) fn publish(")]
        pilot(INVENTORY + identity + inventory + r"""
fn main() -> io::Result<()> {
    let dir = Path::new("/synthetic");
    let pkg = "org.fixture";
    assert_eq!(find(Path::new("/absent"),pkg)?,None);
    assert_eq!(remove(Path::new("/absent"),pkg)?,0);
    FAIL.store(true,Relaxed);
    assert_eq!(find(dir,pkg).unwrap_err().kind(),ErrorKind::PermissionDenied);
    FAIL.store(false,Relaxed);
    let mut costs = Vec::new();
    for reverse in [false,true] {
        REVERSE.store(reverse,Relaxed);
        HASH.store(0,Relaxed);
        PEAK.store(0,Relaxed);
        let path = find(dir,pkg)?.unwrap();
        assert_eq!(path.file_name().unwrap().as_encoded_bytes(),b"A\xfc.app");
        assert_eq!(LIVE.load(Relaxed),0);
        costs.push((HASH.load(Relaxed),PEAK.load(Relaxed)));
    }
    REVERSE.store(false,Relaxed);
    HASH.store(0,Relaxed);
    assert_eq!(remove(dir,pkg)?,3);
    assert_eq!(REMOVED.load(Relaxed),3);
    assert_eq!(LIVE.load(Relaxed),0);
    let removal_hashes = HASH.load(Relaxed);
    CHANGED.store(true,Relaxed);
    assert_eq!(remove(dir,pkg).unwrap_err().kind(),ErrorKind::PermissionDenied);
    assert_eq!(REMOVED.load(Relaxed),3);
    assert_eq!(LIVE.load(Relaxed),0);
    println!("scan {costs:?} remove {removal_hashes}");
    assert_eq!((costs,removal_hashes),(vec![(1,1),(1,1)],1));
    Ok(())
}
""")

    def test_profile_cost(self):
        source = (MAC / "confinement.rs").read_text()
        profile = source[source.index("const LATER:"):source.index("/// Apply ")]
        point = "fn literal(path: &Path) -> io::Result<String> {"
        assert profile.count(point) == 1
        profile = profile.replace(point, point + " VALIDATED.fetch_add(1,Relaxed);")
        pilot(FRESH_COUNTER + r"""
use std::{ffi::{CStr,OsStr},io,os::unix::ffi::OsStrExt,path::{Component,Path}};
static VALIDATED: AtomicUsize = AtomicUsize::new(0);
""" + profile + r"""
fn main() {
    let mut p = Profile::new();
    let base = p.text().to_owned();
    assert!(base.starts_with("(version 1)\n(deny default)\n"));
    for path in [".","relative","//x","/a/./b","/x//z","/a/b/","/a/../b",
                 "/a\nb","/a\"b","/a\\b","/a\u{7f}","/a\0b"] {
        assert_eq!(p.read(Path::new(path)).unwrap_err().kind(),io::ErrorKind::InvalidInput);
    }
    assert!(p.read(Path::new(OsStr::from_bytes(b"/a/\xff"))).is_err());
    assert!(p.read(Path::new(&format!("/{}", "a".repeat(1024)))).is_err());
    assert_eq!(p.text(),base);
    let root = Path::new("/é/a/b/c/d");
    let mut limit = Profile::new();
    limit.open_entry(Path::new(&format!("/{}", "a".repeat(1023)))).unwrap();
    p.0.reserve(2048);
    VALIDATED.store(0,Relaxed);
    let before = FRESH.load(Relaxed);
    p.read(root).unwrap();
    let fresh = FRESH.load(Relaxed)-before;
    let validations = VALIDATED.load(Relaxed);
    p.deny(Path::new("/é/a")).unwrap();
    p.open_entry(Path::new("/é/a/b/c")).unwrap();
    p.write(Path::new("/é/a/b/c/e")).unwrap();
    p.prefix(Path::new("/tmp.")).unwrap();
    p.deny_prefix(Path::new("/tmp.block")).unwrap();
    let expected = concat!(
        "(allow file-read* (subpath \"/é/a/b/c/d\"))\n",
        "(allow file-read-metadata (literal \"/é/a/b/c\"))\n",
        "(allow file-read-metadata (literal \"/é/a/b\"))\n",
        "(allow file-read-metadata (literal \"/é/a\"))\n",
        "(allow file-read-metadata (literal \"/é\"))\n",
        "(deny file-read* file-write* (subpath \"/é/a\"))\n",
        "(allow file-read-metadata file-read-xattr (literal \"/é/a/b/c\"))\n",
        "(allow file-read* file-write* (subpath \"/é/a/b/c/e\"))\n",
        "(allow file-read* file-write* (prefix \"/tmp.\"))\n",
        "(deny file-read* file-write* (prefix \"/tmp.block\"))\n",
    );
    assert_eq!(p.text().strip_prefix(&base),Some(expected));
    assert_eq!(p.text().matches("(literal \"/\")").count(),1);
    println!("validated {validations} fresh {fresh}");
    assert_eq!(validations,1);
    assert!(fresh<=3);
}
""")


INVENTORY = r"""
use std::{io::{self,ErrorKind,Read,Cursor},path::{Path,PathBuf},os::unix::ffi::OsStringExt,
    sync::atomic::{AtomicUsize,AtomicBool,Ordering::Relaxed}};
static HASH:AtomicUsize=AtomicUsize::new(0);
static LIVE:AtomicUsize=AtomicUsize::new(0);
static PEAK:AtomicUsize=AtomicUsize::new(0);
static REMOVED:AtomicUsize=AtomicUsize::new(0);
static CHANGED:AtomicBool=AtomicBool::new(false);
static FAIL:AtomicBool=AtomicBool::new(false);
static REVERSE:AtomicBool=AtomicBool::new(false);
fn sha256_hex(bytes:&[u8])->String {
    assert_eq!(bytes,b"org.fixture");
    HASH.fetch_add(1,Relaxed);
    "f00d".to_owned()
}
mod core_foundation {
    pub fn preference(_: &std::ffi::CStr,_:&str)->Option<bool> {unreachable!()}
}
struct File {name:Vec<u8>, bundle:bool, data: Cursor<Vec<u8>>}
impl File {
    fn new(name:&[u8],bundle:bool)->Self {
        if bundle { PEAK.fetch_max(LIVE.fetch_add(1,Relaxed)+1,Relaxed); }
        Self{name:name.to_vec(),bundle,data:Cursor::new(Vec::new())}
    }
    fn metadata(&self)->io::Result<&Self>{Ok(self)}
    fn is_file(&self)->bool {self.name!=b"0dir.app"}
}
impl Drop for File {
    fn drop(&mut self){if self.bundle {LIVE.fetch_sub(1,Relaxed);}}
}
impl Read for File {
    fn read(&mut self, out:&mut [u8])->io::Result<usize>{self.data.read(out)}
}
fn folder(path:&Path)->io::Result<Option<File>> {
    Ok((path==Path::new("/synthetic")).then(||File::new(b"parent",false)))
}
mod private_files {
    use super::*;
    pub fn entries(_:&File)->io::Result<Vec<(Vec<u8>,bool)>> {
        if FAIL.load(Relaxed){return Err(ErrorKind::PermissionDenied.into());}
        let names:&[&[u8]]=&[b"Z.app",b"A\xff.app",b"A\xfc.app",b"0dir.app",
            b"0wrong.app",b"0other.app",b"0gone.app",b"0late.app",b"0file.app",
            b".aether-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.app",b"0old.app.backup"];
        let mut rows:Vec<_>=names.iter().map(|n|(n.to_vec(),*n!=b"0file.app")).collect();
        if REVERSE.load(Relaxed){rows.reverse();}
        Ok(rows)
    }
    pub fn staged(name:&[u8],prefix:&str,suffix:&str)->bool {
        assert_eq!((prefix,suffix),(".aether-",".app"));
        name==b".aether-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.app"
    }
    pub fn reclaim(_:&File,_:impl Fn(&[u8])->bool)->io::Result<usize>{Ok(0)}
    pub fn open_directory(parent:&File,name:&[u8])->io::Result<File>{
        if parent.name==b"parent" {
            if name==b"0gone.app" {return Err(ErrorKind::NotFound.into());}
            return Ok(File::new(name,true));
        }
        assert!(parent.bundle);
        assert_eq!(name,b"Contents");
        Ok(File::new(&parent.name,false))
    }
    pub fn open(parent:&File,name:&[u8],r:bool,w:bool,c:bool)->io::Result<File>{
        assert_eq!(name,b"Info.plist");
        assert_eq!((r,w,c),(true,false,false));
        let mut f=File::new(&parent.name,false);
        let id="<key>CFBundleIdentifier</key><string>dev.aether.launcher.f00d</string>";
        let pkg="<key>AetherPackage</key><string>org.fixture</string>";
        let body = match parent.name.as_slice() {
            b"0wrong.app"=>id.to_owned(),
            b"0other.app"=>pkg.to_owned(),
            b"0late.app"=>format!("{}{id}{pkg}","x".repeat(64*1024)),
            _=>format!("{id}{pkg}")
        };
        f.data=Cursor::new(body.into_bytes());
        Ok(f)
    }
    pub fn remove_tree(_:&File,name:&[u8],pin:&File)->io::Result<()>{
        assert_eq!(LIVE.load(Relaxed),3);
        assert!(pin.bundle && pin.name==name);
        assert!(matches!(name,b"Z.app"|b"A\xfc.app"|b"A\xff.app"));
        if CHANGED.load(Relaxed){return Err(ErrorKind::PermissionDenied.into());}
        REMOVED.fetch_add(1,Relaxed);
        Ok(())
    }
}
"""
