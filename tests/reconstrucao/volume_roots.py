"""Run one macOS descriptor proof against the current Volume path walker."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SOURCE = Path(__file__).resolve().parents[2] / "src/subsystems/linux/descriptors/volume.rs"
CASE = "borrowed_volume_roots_preserve_search_and_directory_offsets"
APK_CASE = "apk_child_borrows_pinned_directory_and_rechecks_authority"

FIXTURE = r'''
#![allow(dead_code)]
use std::{
    cell::Cell,
    ffi::CString,
    fs::{self, File},
    io::{self, Read},
    os::fd::{AsRawFd, FromRawFd},
    os::unix::fs::MetadataExt,
};

type Outcome<T> = Result<T, i64>;
struct Identity { label: String }
struct Volume {
    root: File,
    scope: Option<Scope>,
    probes: Cell<(u32, u32, u32)>,
    search: Cell<bool>,
    access: Cell<bool>,
}

const ENOENT: i64 = -2;
const EACCES: i64 = -13;
fn host(err: io::Error) -> i64 { -i64::from(err.raw_os_error().unwrap_or(5)) }

unsafe extern "C" {
    fn fcntl(fd: i32, command: i32, ...) -> i32;
    fn openat(fd: i32, name: *const std::ffi::c_char, flags: i32, ...) -> i32;
}

// A single independently executed libtest case. Count the descriptors in
// the low range where both the root and any new duplicate must fit.
fn count() -> usize {
    (0..256).filter(|&fd| {
        // SAFETY: F_GETFD queries a number, returning EBADF for unused slots.
        unsafe { fcntl(fd, 1) >= 0 }
    }).count()
}

mod private_files {
    use super::*;
    pub fn open_directory(parent: &File, name: &[u8]) -> io::Result<File> {
        assert_eq!(name, b"data"); // Only fixture child. No arbitrary path.
        let name = CString::new(name).unwrap();
        // SAFETY: pinned parent, NUL-terminated name, Darwin O_DIRECTORY
        // and O_NOFOLLOW. No creation flag or third mode argument.
        let fd = unsafe { openat(parent.as_raw_fd(), name.as_ptr(), 0x100000 | 0x100) };
        if fd < 0 { return Err(io::Error::last_os_error()); }
        // SAFETY: openat transferred one new descriptor to this caller.
        Ok(unsafe { File::from_raw_fd(fd) })
    }
}

impl Volume {
    fn identity(&self, file: &File) -> Outcome<Identity> {
        let (a,b,c) = self.probes.get();
        self.probes.set((a+1,b,c));
        let metadata = file.metadata().map_err(host)?;
        assert!(metadata.is_dir());
        Ok(Identity {label: metadata.ino().to_string()})
    }
    fn permit(&self, _: &Identity, requested: u32) -> Outcome<()> {
        let (a,b,c) = self.probes.get();
        self.probes.set((a,b+1,c));
        assert_eq!(requested, 1);
        self.access.get().then_some(()).ok_or(EACCES)
    }
    fn require(&self, label: &str, class: u16, requested: u32) -> Outcome<()> {
        let (a,b,c) = self.probes.get();
        self.probes.set((a,b,c+1));
        assert!(!label.is_empty());
        assert_eq!((class,requested), (DIRECTORY, SEARCH));
        self.search.get().then_some(()).ok_or(EACCES)
    }
    /* WALK */
}

/* DEFINITIONS */

#[test]
fn borrowed_volume_roots_preserve_search_and_directory_offsets() {
    fs::create_dir("ce").unwrap();
    fs::create_dir("de").unwrap();
    fs::create_dir("ce/data").unwrap();
    fs::write("ce/a", b"abc").unwrap();
    let mut v = Volume {
        root: File::open("ce").unwrap(),
        scope: None,
        probes: Cell::new((0,0,0)),
        access: Cell::new(true),
        search: Cell::new(true),
    };
    let baseline = count();
    assert!(baseline < 128 && v.root.as_raw_fd() < 128);
    let mut live = Vec::new();
    for _ in 0..16 {
        let (parent, name) = v.parent_below(b"/data/a").unwrap();
        assert_eq!(name, b"a");
        live.push(parent);
    }
    let added = count() - baseline;
    eprintln!("held_parents={} additional_fds={added}", live.len());
    assert_eq!(v.probes.get(), (16,16,16));
    assert_eq!(added, 0, "the admitted root must remain borrowed");
    assert!(live.iter().all(|p| p.file.as_raw_fd() == v.root.as_raw_fd()));
    drop(live);
    assert_eq!(count(), baseline);

    let (inner, name) = v.parent_below(b"/data/user/0/a/").unwrap();
    assert_eq!(name, b"a");
    assert_eq!(inner.file.metadata().unwrap().ino(), fs::metadata("ce/data").unwrap().ino());
    assert_eq!(count(), baseline + 1);
    drop(inner);
    assert_eq!(count(), baseline);
    assert_eq!(v.probes.get(), (18,18,18));

    let device = File::open("de").unwrap();
    let device_fd = device.as_raw_fd();
    v.scope = Some(vec![(b"/data/user_de/0/p".to_vec(), ScopeRoot::Device(device))]);
    let path = b"/data/user_de/0/p/a";
    let (de, _) = v.parent_below(path).unwrap();
    assert_eq!(de.file.as_raw_fd(), device_fd);
    drop(de);
    assert!(matches!(v.parent_below(b"/data/user_de/0/px/a"), Err(ENOENT)));
    assert!(matches!(v.parent_below(b"/data/user_de/0/p/"), Err(ENOENT)));
    v.access.set(false);
    assert!(matches!(v.parent_below(path), Err(EACCES)));
    v.access.set(true);
    v.search.set(false);
    assert!(matches!(v.parent_below(path), Err(EACCES)));
    assert_eq!(v.probes.get(), (21,21,20));

    // Control for the fixture itself. Two ordinary leaf opens have
    // independent offsets. This proof does not run guest volume_open.
    let mut a = File::open("ce/a").unwrap();
    let mut b = File::open("ce/a").unwrap();
    let mut first = [0;1];
    a.read_exact(&mut first).unwrap();
    b.read_exact(&mut first).unwrap();
    assert_eq!(first, [b'a']);
}
'''


APK_FIXTURE = r'''
#![allow(dead_code)]
use std::{
    cell::Cell, collections::BTreeMap, fs::{self, File, Metadata},
    os::{fd::{AsRawFd, FromRawFd}, unix::fs::MetadataExt}, sync::Arc,
};
type Outcome<T> = Result<T,i64>;
#[derive(Debug)]
struct Pending(&'static str);
struct Entry { metadata: Metadata }
struct Identity { uid: u32, label: String }
struct FileResource { file: Arc<File> }
impl FileResource { fn in_volume(&self) -> bool { true } }
enum Content { File(FileResource), Other }
struct Descriptor { name: Vec<u8>, status_flags: u32, offset: u64, content: Content }
struct Descriptors { volume: Option<Volume>, opened: BTreeMap<i32,Descriptor> }
struct Volume {
    seen: Cell<i32>, owner: Cell<u32>, label: Cell<&'static str>,
    permissions: Cell<u32>, calls: Cell<u32>,
}
const O_PATH: u32 = 0x200000;
type Status = u64;
fn status(meta: Metadata, _: &Identity) -> Status { meta.ino() }
fn host(_: std::io::Error) -> i64 { -5 }
unsafe extern "C" {
    fn openat(dir: i32, name: *const std::ffi::c_char, flags: i32, ...) -> i32;
    fn lseek(fd: i32, offset: i64, whence: i32) -> i64;
}
/* DEFINITIONS */
impl Volume {
    fn identity(&self, file: &File) -> Outcome<Identity> {
        self.seen.set(file.as_raw_fd());
        self.calls.set(self.calls.get()+1);
        Ok(Identity { uid:self.owner.get(), label:self.label.get().into() })
    }
    fn permit(&self, _: &Identity, mode: u32) -> Outcome<()> {
        assert_eq!(mode,1);
        Ok(())
    }
    fn require(&self, _: &str, class:u16, rights:u32) -> Outcome<()> {
        assert!(matches!((class,rights),(DIRECTORY,SEARCH)|(FILE,GETATTR)));
        (self.permissions.get() & rights == rights).then_some(()).ok_or(EACCES)
    }
    fn find(&self, d:&Directory, name:&[u8]) -> Outcome<Found> {
        assert_eq!(name,b"base.apk");
        // SAFETY: valid pinned fixture directory, fixed NUL-terminated
        // component, O_RDONLY | O_NOFOLLOW, no creation argument.
        let fd = unsafe { openat(d.file.as_raw_fd(), c"base.apk".as_ptr(), 0x100) };
        assert!(fd>=0);
        // SAFETY: the successful openat transferred ownership.
        let f = unsafe { File::from_raw_fd(fd) };
        Ok(Found { entry: Entry { metadata:f.metadata().unwrap() },
            identity: Identity {uid: UID, label:APK_DATA.to_owned()} })
    }
    /* ENTER */
}
impl Descriptors {
    /* APK */
}

#[test]
fn apk_child_borrows_pinned_directory_and_rechecks_authority() {
    fs::create_dir("app").unwrap();
    fs::write("app/base.apk", b"original").unwrap();
    let ino = fs::metadata("app/base.apk").unwrap().ino();
    let root = Arc::new(File::open("app").unwrap());
    let raw = root.as_raw_fd();
    let table = Descriptors {
        opened:BTreeMap::from([(5,Descriptor {name:b"/data/app/p".to_vec(),
            status_flags:0, offset:37,
            content:Content::File(FileResource {file:root.clone()})})]),
        volume:Some(Volume {seen:Cell::new(-1), owner:Cell::new(UID),
            label:Cell::new(APK_TEMP), permissions:Cell::new(GETATTR|SEARCH),
            calls:Cell::new(0)}),
    };
    fs::rename("app","aside").unwrap();
    fs::create_dir("app").unwrap();
    fs::write("app/base.apk", b"unrelated").unwrap();
    let offset = || {
        // SAFETY: SEEK_CUR with zero displacement on the live Arc pin.
        unsafe { lseek(raw,0,1) }
    };
    let before = offset();
    assert!(before >= 0);
    let v = table.volume.as_ref().unwrap();
    let lookup = || table.apk_child_status(5,b"base.apk").unwrap();
    assert_eq!(lookup(), Ok(ino));
    assert!(table.apk_child_status(5,b"..").is_err());
    assert_eq!(table.apk_child_status(8,b"base.apk").unwrap(),Err(EBADF));
    v.owner.set(10009);
    assert_eq!(lookup(), Err(EACCES));
    v.owner.set(UID);
    v.label.set("other");
    assert_eq!(lookup(), Err(EACCES));
    v.label.set(APK_DATA);
    v.permissions.set(SEARCH);
    assert_eq!(lookup(), Err(EACCES));
    v.permissions.set(GETATTR);
    assert_eq!(lookup(), Err(EACCES));
    v.permissions.set(SEARCH|GETATTR);
    assert_eq!(lookup(), Ok(ino));
    assert_eq!(before, offset());
    assert_eq!(table.opened[&5].offset, 37);
    assert_eq!(v.calls.get(), 6);
    eprintln!("checks={} borrowed={}", v.calls.get(), v.seen.get()==raw);
    assert_eq!(v.seen.get(),raw,"the pinned directory must be borrowed");
}
'''


def volume_text():
    # SOURCE remains the logical path for pilots locating peer directories.
    folder = SOURCE.with_suffix("")
    root = (folder / "mod.rs").read_text()
    opening = (folder / "opening.rs").read_text().replace("pub(super) fn ", "fn ")
    publication = (folder / "publication.rs").read_text()
    return root + opening + publication


def extract(source, begin, end):
    at = source.index(begin)
    return source[at:source.index(end, at)]


def constants(source, *keys):
    return "".join(extract(source, f"const {key}:", "\n") + "\n" for key in keys)


def apk_harness(source):
    definitions = constants(source, "APK_DATA", "APK_TEMP", "ABIS", "UID", "FILE",
                            "DIRECTORY", "SEARCH", "GETATTR", "EACCES", "EBADF")
    definitions += extract(source, "struct Directory", "/// What stat reports")
    definitions += extract(source, "fn apk_tree_child(", "// The class of a published")
    enter = extract(source, "    fn enter", "\n}\n")
    apk = extract(source, "    pub(in crate::subsystems::linux) fn apk_child_status",
                  "    // prepareStageDir").replace("pub(in crate::subsystems::linux) ", "")
    apk += extract(source, "    fn volume_file(", "    /// An app maps")
    return (APK_FIXTURE.replace("/* DEFINITIONS */", definitions)
            .replace("/* ENTER */", enter).replace("/* APK */", apk))


def roots_harness(source):
    definitions = (
        constants(source, "ROOT", "USER_BIND", "DIRECTORY", "SEARCH")
        + extract(source, "type Scope =", "// SELinux classes")
        + extract(source, "struct Directory", "struct Found")
        + extract(source, "fn scoped<", "fn is_root(")
    )
    walk = (
        extract(source, "    fn enter", "\n}\n")
        + extract(source, "    fn parent_below", "    fn find(")
    )
    return FIXTURE.replace("/* WALK */", walk).replace("/* DEFINITIONS */", definitions)


def run_case(case):
    if sys.platform != "darwin" or case not in (CASE, APK_CASE):
        raise ValueError("expected a registered macOS volume case")
    source = volume_text()
    harness = (roots_harness if case == CASE else apk_harness)(source)
    return run_harness(case, harness)


def run_harness(case, harness):
    from tools.architecture.focused import passed

    with tempfile.TemporaryDirectory() as work:
        subprocess.run(["rustc", "--edition=2024", "--test", "-", "-o", "roots"],
                       input=harness, text=True, check=True, cwd=work)
        result = subprocess.run(["./roots", case, "--exact", "--nocapture"],
                                capture_output=True, cwd=work, timeout=10)
        sys.stdout.buffer.write(result.stdout)
        sys.stderr.buffer.write(result.stderr)
        if result.returncode:
            return result.returncode
        if not passed(result, case):
            raise AssertionError(f"missing exact libtest receipt for {case}")
        return 0


class VolumeRoots(unittest.TestCase):
    def test_borrowed_roots(self):
        self.assertEqual(run_case(CASE), 0)

    def test_apk_child(self):
        self.assertEqual(run_case(APK_CASE), 0)


if __name__ == "__main__":
    if sys.platform != "darwin" or sys.argv[1:] not in ([CASE], [APK_CASE]):
        raise SystemExit(f"macOS only, pass exact case {CASE} or {APK_CASE}")
    sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
    raise SystemExit(run_case(sys.argv[1]))
