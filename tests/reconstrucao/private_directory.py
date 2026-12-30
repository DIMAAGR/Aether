"""Private directory creation decisions with isolated filesystem operations."""
import unittest

from .container_source import BASE
from .selecao import ROOT, function, pilot


def creation_helpers():
    source = (ROOT / "src/platforms/macos/private_files/directory.rs").read_text()
    return "\n".join(function(source, name) for name in (
        "make_directory_if_missing", "ensure_directory"))


class PrivateDirectory(unittest.TestCase):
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
