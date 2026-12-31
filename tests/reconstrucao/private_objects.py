"""AET-251. Private macOS objects, path allocation and complete index notes."""
import unittest

from .selecao import ROOT, function, pilot


COMMON = r"""
use std::{ffi::{CStr, CString, c_void}, fs::{self, File}, io::{self, ErrorKind},
          os::{fd::AsRawFd, unix::fs::{MetadataExt, symlink}}};

// Darwin SDK sys/{attr,fcntl,syslimits,unistd}.h and unistd.h.
// The pilot forwards operations to libSystem without a Cargo dependency.
mod libc {
    #![allow(non_camel_case_types)]
    use super::*;
    pub const F_GETPATH: i32 = 50;
    pub const PATH_MAX: i32 = 1024;
    pub const ATTR_BIT_MAP_COUNT: u16 = 5;
    pub const ATTR_CMN_NAME: u32 = 1;
    pub const FSOPT_NOFOLLOW: u32 = 1;
    #[repr(C)]
    pub struct attrlist {
        pub bitmapcount: u16,
        reserved: u16,
        pub commonattr: u32,
        groups: [u32; 4],
    }
    unsafe extern "C" {
        pub fn fcntl(fd: i32, cmd: i32, ...) -> i32;
        pub fn getattrlist(path: *const i8, attrs: *mut c_void, out: *mut c_void,
                           len: usize, flags: u32) -> i32;
        pub fn readlinkat(fd: i32, name: *const i8, out: *mut i8, len: usize) -> isize;
        pub fn symlinkat(text: *const i8, fd: i32, name: *const i8) -> i32;
    }
}
"""

ALLOCATOR = r"""
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static NEW: AtomicUsize = AtomicUsize::new(0);
static RESIZE: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static ALLOCATOR: Counts = Counts;
struct Counts;
// SAFETY: the process has one allocator. Each method forwards the original
// pointer and layout unchanged to System. Atomic counters never allocate.
unsafe impl GlobalAlloc for Counts {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        NEW.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        NEW.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, len: usize) -> *mut u8 {
        RESIZE.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr, layout, len) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

"""

ENTRY = ALLOCATOR + r"""
fn main() -> io::Result<()> {
    fs::create_dir("Folder")?;
    fs::write("Folder/Object", b"fixture")?;
    symlink("missing", "Folder/Alias")?;
    let root = File::open(".")?;
    let dir = File::open("Folder")?;
    assert!(entry(&root, b"Folder")?.metadata.is_dir());
    assert!(entry(&dir, b"Alias")?.metadata.is_symlink());
    for name in [b"".as_slice(), b".", b"..", b"a/b", b"a\0b"] {
        assert_eq!(entry(&dir, name).err().unwrap().kind(), ErrorKind::InvalidInput);
    }
    assert_eq!(entry(&dir, b"missing").err().unwrap().kind(), ErrorKind::NotFound);
    let mismatch = if std::path::Path::new("Folder/object").try_exists()? {
        ErrorKind::AlreadyExists
    } else { ErrorKind::NotFound };
    assert_eq!(entry(&dir, b"object").err().unwrap().kind(), mismatch);
    let inode = fs::symlink_metadata("Folder/Object")?.ino();
    let first = entry(&dir, b"Object")?;
    assert_eq!(first.metadata.ino(), inode);
    fs::rename("Folder", "Renamed")?;
    NEW.store(0, Relaxed);
    RESIZE.store(0, Relaxed);
    let found = entry(&dir, b"Object")?;
    let counts = (NEW.load(Relaxed), RESIZE.load(Relaxed));
    assert_eq!(found.metadata.ino(), inode);
    assert!(found.path.as_bytes().ends_with(b"/Renamed/Object"));
    assert!(counts.0 <= 2 && counts.1 <= 1, "allocations and resizes: {counts:?}");
    println!("allocations and resizes: {counts:?}");
    Ok(())
}
"""

NOTE = r"""
fn main() -> io::Result<()> {
    let dir = File::open(".")?;
    for (index, text) in ["AETI1 17".into(), "v1:a:b:c:d:.work".into(),
                           "n".repeat(127), "é".repeat(64)].iter().enumerate() {
        let name = format!("note-{index}");
        create_note(&dir, name.as_bytes(), text)?;
        assert_eq!(read_note(&dir, name.as_bytes())?, *text);
        assert_eq!(create_note(&dir, name.as_bytes(), "other").unwrap_err().kind(), ErrorKind::AlreadyExists);
    }
    assert_eq!(read_note(&dir, b"absent").unwrap_err().kind(), ErrorKind::NotFound);
    assert_eq!(read_note(&dir, b"../note").unwrap_err().kind(), ErrorKind::InvalidInput);
    fs::write("file", b"AETI1 7")?;
    assert_eq!(read_note(&dir, b"file").unwrap_err().kind(), ErrorKind::InvalidInput);
    use std::os::unix::ffi::OsStrExt;
    symlink(std::ffi::OsStr::from_bytes(b"AETI1 \xff"), "invalid")?;
    assert_eq!(read_note(&dir, b"invalid").unwrap_err().kind(), ErrorKind::InvalidData);

    // The prefix accepted by the previous reader parses as inode 7.
    let prefix = format!("AETI1 {:0122}", 7);
    assert_eq!(prefix.len(), 128);
    assert_eq!(prefix.strip_prefix("AETI1 ").unwrap().parse::<u64>(), Ok(7));
    for (i, text) in [prefix + "x", "z".repeat(512), "é".repeat(65)].iter().enumerate() {
        let name = format!("over-{i}");
        create_note(&dir, name.as_bytes(), text)?;
        let observed = read_note(&dir, name.as_bytes());
        assert_eq!(observed.as_ref().err().map(|e| e.kind()), Some(ErrorKind::InvalidData),
                   "accepted prefix of length {:?}", observed.as_ref().ok().map(String::len));
        assert_eq!(fs::read_link(&name)?.as_os_str(), std::ffi::OsStr::new(text));
    }
    Ok(())
}
"""


CLONE = r"""
use std::os::fd::FromRawFd;
use std::os::unix::fs::DirBuilderExt;
mod libc {
    #![allow(non_camel_case_types)]
    pub type c_int = i32;
    pub const O_RDONLY: i32 = 0;
    pub const O_WRONLY: i32 = 1;
    pub const O_RDWR: i32 = 2;
    pub const O_CREAT: i32 = 0x200;
    pub const O_EXCL: i32 = 0x800;
    pub const O_NONBLOCK: i32 = 4;
    pub const O_CLOEXEC: i32 = 0x1000000;
    pub const O_NOFOLLOW: i32 = 0x100;
    unsafe extern "C" {
        pub fn geteuid() -> u32;
        pub fn openat(fd: i32, name: *const i8, flags: i32, ...) -> i32;
        pub fn unlinkat(fd: i32, name: *const i8, flags: i32) -> i32;
        pub fn fclonefileat(fd: i32, dir: i32, name: *const i8, flags: u32) -> i32;
    }
}
mod process {
    pub fn entropy(bytes: &mut [u8]) -> std::io::Result<()> {
        bytes.fill(7);
        Ok(())
    }
}
fn main() -> io::Result<()> {
    use std::io::{Read, Write};
    fs::DirBuilder::new().mode(0o700).create("private")?;
    let dir = File::open("private")?;
    fs::write("source", b"fixture")?;
    let source = File::open("source")?;
    NEW.store(0, Relaxed);
    let mut reader = readonly_clone(&dir, &source, "item")?;
    let allocations = NEW.load(Relaxed);
    assert_eq!(reader.metadata()?.nlink(), 0);
    assert!(!std::path::Path::new("private/item").try_exists()?);
    assert!(reader.write_all(b"other").is_err());
    let mut data = Vec::new();
    reader.read_to_end(&mut data)?;
    assert_eq!(data, b"fixture");
    for invalid in ["../item", "bad\0name"] {
        assert_eq!(readonly_clone(&dir, &source, invalid).unwrap_err().kind(), ErrorKind::InvalidInput);
    }
    symlink("../source", "private/item")?;
    assert!(readonly_clone(&dir, &source, "item").is_err());
    assert!(fs::symlink_metadata("private/item")?.is_symlink());
    assert!(directory::unlinked_reader(&dir, c"item").is_err());
    assert_eq!(fs::symlink_metadata("private/item").unwrap_err().kind(), ErrorKind::NotFound);
    for invalid in [c"", c".", c"..", c"../source"] {
        assert_eq!(directory::unlinked_reader(&dir, invalid).unwrap_err().kind(), ErrorKind::InvalidInput);
    }
    assert_eq!(fs::read("source")?, b"fixture");
    let mut snapshot = private_files::allocation::readonly_snapshot(&dir, b"snapshot")?;
    assert_eq!(snapshot.metadata()?.nlink(), 0);
    assert!(snapshot.write_all(b"other").is_err());
    data.clear();
    snapshot.read_to_end(&mut data)?;
    assert_eq!(data, b"snapshot");
    assert_eq!(fs::read_dir("private")?.count(), 0);
    println!("readonly_clone allocations: {allocations}");
    assert!(allocations <= 1, "readonly_clone allocations: {allocations}");
    Ok(())
}
"""


class PrivateObjects(unittest.TestCase):
    def test_private_directory_owner(self):
        source = (ROOT / "src/platforms/macos/private_files/mod.rs").read_text()
        pilot(function(source, "is_private_directory") + r"""
use std::{fs, io, os::unix::fs::{MetadataExt, PermissionsExt}};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
mod libc {
    use super::*;
    pub static UID: AtomicU32 = AtomicU32::new(0);
    pub static CALLS: AtomicU32 = AtomicU32::new(0);
    pub unsafe fn geteuid() -> u32 {
        CALLS.fetch_add(1, Relaxed);
        UID.load(Relaxed)
    }
}
fn main() -> io::Result<()> {
    fs::create_dir("owned")?;
    let dir = fs::File::open("owned")?;
    dir.set_permissions(fs::Permissions::from_mode(0o700))?;
    let meta = dir.metadata()?;
    libc::UID.store(meta.uid() ^ 1, Relaxed);
    assert!(!is_private_directory(&meta));
    libc::UID.store(meta.uid(), Relaxed);
    assert!(is_private_directory(&meta));
    assert_eq!(libc::CALLS.load(Relaxed), 2);
    dir.set_permissions(fs::Permissions::from_mode(0o710))?;
    assert!(!is_private_directory(&dir.metadata()?));
    assert_eq!(libc::CALLS.load(Relaxed), 2);
    fs::remove_dir("owned")
}
""")

    def test_clone_allocations(self):
        root = ROOT / "src/platforms/macos/private_files"
        source = (root / "directory.rs").read_text()
        code = "\n".join(function(source, n) for n in (
            "validate_component", "component", "open", "open_with", "remove",
            "open_component", "remove_component", "unlinked_reader"))
        allocation = (root / "allocation.rs").read_text()
        clone = function(allocation, "readonly_clone")
        snapshot = function(allocation, "readonly_snapshot")
        private = function((root / "mod.rs").read_text(), "is_private_directory")
        pilot(COMMON.split("mod libc {")[0] + ALLOCATOR + CLONE
              + "mod directory { use super::*;\n" + code + "\n}\nuse directory::*;\n" + clone
              + "\nmod private_files { use crate::libc;\n" + private
              + "\npub mod allocation { use crate::*;\n" + snapshot + "\n} }")

    def test_entry_allocations(self):
        source = (ROOT / "src/platforms/macos/private_files/directory.rs").read_text().replace("pub(super) fn component(", "fn component(")
        code = source[source.index("pub(crate) struct Entry {"):source.index("impl Entry {")]
        pilot(COMMON + function(source, "validate_component") + function(source, "component")
              + function(source, "path_of") + code + ENTRY)

    def test_complete_note(self):
        source = (ROOT / "src/platforms/macos/private_files/directory.rs").read_text().replace("pub(super) fn component(", "fn component(")
        code = "\n".join(function(source, n) for n in ("validate_component", "component", "create_note", "read_note"))
        pilot(COMMON + code + NOTE)
