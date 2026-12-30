"""Projection must keep named revalidation even with a borrowed root."""
import unittest

from .package_cache import FILES
from .allocations import FRESH_COUNTER
from .private_directory import creation_helpers
from .selecao import ROOT, pilot


SOURCE = ROOT / "src/core/app/activity/app_snapshot.rs"

# Reuse the instrumented descriptors and keep the simulated rename at the
# copy boundary. The directory counter distinguishes a fresh traversal from
# an attempt to verify against the already open destination parent.
FIXTURE = FILES.replace("mod private_files {", "mod descriptors {") + r"""
use std::os::fd::AsRawFd;
static MAKES: AtomicUsize = AtomicUsize::new(0);
static CHECKS: AtomicUsize = AtomicUsize::new(0);
static SWAP: AtomicUsize = AtomicUsize::new(0);
fn directory(path: &str) -> File {
    File(fs::File::open(path).unwrap(), PathBuf::from(path))
}
mod private_files {
    use super::*;
    pub use descriptors::{open, open_directory};
""" + creation_helpers() + r"""
    pub fn make_directory(dir: &File, name: &[u8]) -> io::Result<()> {
        MAKES.fetch_add(1, Relaxed);
        let name = std::str::from_utf8(name).unwrap();
        if matches!(name, "" | "." | "..") || name.contains('/') {
            return Err(INVALID.into());
        }
        fs::create_dir(dir.1.join(name))
    }
    pub fn clone_file(file: &File, dir: &File, name: &[u8]) -> io::Result<()> {
        let path = dir.1.join(std::str::from_utf8(name).unwrap());
        fs::copy(&file.1, &path)?;
        if SWAP.load(Relaxed) == 1 {
            fs::rename(&dir.1, "displaced")?;
            fs::create_dir(&dir.1)?;
            fs::write(&path, b"changed")?;
        }
        Ok(())
    }
}
mod system_profile {
    use super::*;
    pub fn verify(file: &File, expected: &str) -> io::Result<()> {
        use std::io::Read;
        let mut bytes = Vec::new();
        (&file.0).read_to_end(&mut bytes)?;
        CHECKS.fetch_add(1, Relaxed);
        if bytes != expected.as_bytes() { return Err(INVALID.into()); }
        Ok(())
    }
}
"""


def snapshot(body):
    text = SOURCE.read_text()
    start = text.index("];", text.index("const JNI:")) + 2
    # The module's parent is absent in the standalone crate.
    section = text[start:text.index("fn jars", start)].replace("pub(super) fn", "fn")
    pilot(FIXTURE + section + body)


class AppSnapshot(unittest.TestCase):
    def test_trusted_root_rows_append_without_a_temporary_string(self):
        text = SOURCE.read_text()
        start = text.index("fn add_trusted_roots(")
        marker = ".write_all(text.as_bytes())?;"
        start = text.index(marker, start) + len(marker)
        emit = text[start:text.index("\n    }", start)]
        pilot(FRESH_COUNTER + r"""
const DIRECTORY: &str = "/roots";
const SYSTEM_DIRECTORY: &str = "/system/roots";
fn sha256_hex(bytes: &[u8]) -> &'static str {
    assert_eq!(bytes, b"fixture");
    "digest"
}
fn main() {
    let mut rows = String::with_capacity(256);
    let before = FRESH.load(Relaxed);
    for name in ["a.0", "b.0"] {
        let text = "fixture";
""" + emit + r"""
    }
    assert_eq!(FRESH.load(Relaxed), before);
    assert_eq!(rows, concat!(
        "file /roots/a.0 digest 0 0 644\nalias /system/roots/a.0 /roots/a.0\n",
        "file /roots/b.0 digest 0 0 644\nalias /system/roots/b.0 /roots/b.0\n",
    ));
}
""")

    def test_frozen_rows_need_no_scratch_allocations(self):
        text = SOURCE.read_text()
        start = text.index("fn jars")
        section = text[start:text.index("fn native_pin", start)].replace("pub(super) ", "")
        pilot(FRESH_COUNTER + r"""
use std::{io, collections::BTreeSet};
const CLASSPATH: &str = "a /apex/com.android.permission/javalib/core.jar\n\
                         b /apex/com.android.permission.extra/javalib/not-selected.jar\n\
                         c /apex/com.android.tethering/javalib/net.jar";
""" + section + r"""
fn main() {
    let mut lines = Vec::new();
    for path in ["/apex/com.android.permission/javalib/core.jar",
                 "/apex/com.android.tethering/javalib/net.jar"] {
        lines.push(format!("file {path} {} 1000 1000 0644", "A".repeat(64)));
        lines.push(format!("fs {path} 01"));
    }
    let good = lines.join("\n");
    let projection = Projection::freeze(&good).unwrap();
    let mixed = format!("ignored\n{good}\nfs /other 00");
    let before = FRESH.load(Relaxed);
    projection.check(&mixed).unwrap();
    let allocated = FRESH.load(Relaxed) - before;
    assert_eq!(allocated, 0);
    lines.swap(0, 2);
    for bad in [lines.join("\n"), good.replace(" 0644", " 0666"),
                good.replace(" 01", " 02"), format!("{good}\n{}", lines[0]),
                lines[1..].join("\n")] {
        assert!(projection.check(&bad).is_err());
    }
}
""")

    def test_nested_parent(self):
        snapshot(r"""
fn main() {
    let base = root();
    fs::create_dir("first").unwrap();
    std::os::unix::fs::symlink("first", "link").unwrap();
    assert!(relative(&base, "first/name", false).is_err());
    for path in ["/first//name", "/first/../name", "/link/name", "/first/missing/name"] {
        assert!(relative(&base, path, false).is_err());
    }
    assert!(!Path::new("first/missing").exists());
    assert_eq!(MAKES.load(Relaxed), 0);
    DIRS.store(0, Relaxed);
    DUP.store(0, Relaxed);
    let (parent, name) = relative(&base, "/first/second/name", true).unwrap();
    assert_eq!(name, "name");
    assert_eq!(parent.0.metadata().unwrap().ino(), fs::metadata("first/second").unwrap().ino());
    assert!(base.0.metadata().unwrap().is_dir());
    assert_eq!(MAKES.load(Relaxed), 2);
    assert_eq!(DIRS.load(Relaxed), 2);
    assert_eq!(DUP.load(Relaxed), 0, "duplicated root on nested path");
}
""")

    def test_root_leaf(self):
        snapshot(r"""
fn main() {
    let base = root();
    let (parent, name) = relative(&base, "/file", false).unwrap();
    assert_eq!(name, "file");
    assert_ne!(parent.0.as_raw_fd(), base.0.as_raw_fd());
    assert_eq!(DUP.load(Relaxed), 1);
    drop(base);
    assert!(parent.0.metadata().unwrap().is_dir());
    fs::create_dir("dir").unwrap();
    fs::write("file", b"data").unwrap();
    std::os::unix::fs::symlink("file", "link").unwrap();
    assert_eq!(source(&parent, "/dir").unwrap_err().kind(), INVALID);
    assert!(source(&parent, "/link").is_err());
    assert!(source(&parent, "/").is_err());
    assert!(source(&parent, "/..").is_err());
    DUP.store(0, Relaxed);
    let file = source(&parent, "/file").unwrap();
    assert_eq!(file.0.metadata().unwrap().ino(), fs::metadata("file").unwrap().ino());
    assert_eq!(DIRS.load(Relaxed), 0);
    assert_eq!(DUP.load(Relaxed), 0, "duplicated borrowed parent for source");
}
""")

    def test_named_copy(self):
        snapshot(r"""
fn main() {
    fs::create_dir_all("in/lib").unwrap();
    fs::create_dir("out").unwrap();
    fs::write("in/lib/module", b"pinned").unwrap();
    let input = directory("in");
    let output = directory("out");
    SWAP.store(1, Relaxed);
    let error = project(&input, &output, "/lib/module", "pinned").unwrap_err();
    assert_eq!(error.kind(), INVALID);
    assert_eq!(fs::read("displaced/module").unwrap(), b"pinned");
    assert_eq!(fs::read("out/lib/module").unwrap(), b"changed");
    assert_eq!(CHECKS.load(Relaxed), 1);
    assert_eq!(DIRS.load(Relaxed), 3);
    fs::remove_file("out/lib/module").unwrap();
    SWAP.store(0, Relaxed);
    DUP.store(0, Relaxed);
    DIRS.store(0, Relaxed);
    project(&input, &output, "/lib/module", "pinned").unwrap();
    assert_eq!(CHECKS.load(Relaxed), 2);
    assert_eq!(DIRS.load(Relaxed), 3);
    assert_eq!(DUP.load(Relaxed), 0, "duplicated roots in project");
}
""")
