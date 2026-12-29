"""R245-PRES. Relative Darwin metadata only, never open a profile store."""
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, function


def probe(case):
    # Keep the pre-change branch executable so Red counts the old allocation.
    host = (ROOT / "src/platforms/macos/private_files/directory.rs").read_text().replace("pub(super) fn component(", "fn component(")
    activation = (ROOT / "src/core/services/telemetry/activation.rs").read_text()
    names = activation[activation.index("use crate::core::contracts::profile_storage::"):activation.index("const LOCK:")]
    storage = ROOT / "src/core/contracts/profile_storage.rs"
    names = f'mod core {{ pub mod contracts {{ #[path="{storage}"] pub mod profile_storage; }} }}' + names
    fns = ["component", "status_of"]
    if "fn validate_component(" in host:
        fns.append("validate_component")
    if "fn status_of_component(" in host:
        fns.append("status_of_component")
    else:
        names += """
fn status_of_component(dir:&File,name:&CStr)->io::Result<libc::stat>{
    status_of(dir,name.to_bytes())
}
"""
    body = "\n".join(function(host,n) for n in fns)
    call = "let found = libc::fstatat("
    assert body.count(call) == 1
    body = body.replace(call, "CALLS.fetch_add(1, Relaxed); "+call)
    source = FRESH_COUNTER + r"""
use std::{ffi::{CStr,CString},fs::{self,File},io,os::fd::AsRawFd};
static CALLS:AtomicUsize=AtomicUsize::new(0);
""" + names + body + r"""
fn main() -> io::Result<()> {
    assert_eq!(NAME,REQUEST_NAME.to_bytes());
    assert_eq!(NAME,b"profile.once");
    fs::create_dir("runtime")?;
    let dir=File::open("runtime")?;
    fs::rename("runtime","pinned")?;
    fs::create_dir("runtime")?;
    fs::write("runtime/profile.once",b"unrelated")?;
""" + case + "\nOk(())\n}\n"
    native_pilot(source)


def native_pilot(source):
    # Link the locally available crate selected by Cargo.lock. No network or Cargo.
    version = re.search(r'(?m)^name = "libc"\nversion = "([^"]+)"',
                        (ROOT / "Cargo.lock").read_text()).group(1)
    registry = Path(os.environ.get("CARGO_HOME", Path.home()/".cargo")) / "registry/src"
    libc = next(registry.glob(f"index.crates.io-*/libc-{version}/src/lib.rs"))
    with tempfile.TemporaryDirectory() as tmp:
        Path(tmp, "probe.rs").write_text("#![allow(dead_code)]\n"+source)
        subprocess.run(["rustc","--edition=2021","--crate-name=libc","--crate-type=rlib",
                        "--cfg",'feature="std"',str(libc)],cwd=tmp,check=True)
        subprocess.run(["rustc","--edition=2024","--extern","libc=liblibc.rlib",
                        "probe.rs"],cwd=tmp,check=True)
        subprocess.run(["./probe"],cwd=tmp,check=True,timeout=10)


class ProfilePresence(unittest.TestCase):
    def test_absent(self):
        probe(r"""
    FRESH.store(0,Relaxed);
    for _ in 0..16 {
        assert_eq!(status_of_component(&dir,REQUEST_NAME).err().unwrap().kind(),io::ErrorKind::NotFound);
    }
    let empty=(CALLS.load(Relaxed),FRESH.load(Relaxed));
    assert!(fs::read_dir("pinned")?.next().is_none());
    fs::write("pinned/profile.once",b"x")?;
    let before=status_of(&dir,NAME)?;
    FRESH.store(0,Relaxed);
    let record=status_of_component(&dir,REQUEST_NAME)?;
    let found=FRESH.load(Relaxed);
    assert_eq!(before.st_ino,record.st_ino);
    assert_eq!(record.st_size,1);
    assert_eq!(record.st_mode & libc::S_IFMT,libc::S_IFREG);
    assert_eq!((empty,found),((16,0),0));
""")

    def test_component(self):
        probe(r"""
    for name in [c"",c".",c"..",c"/",c"a/b",c"../x",c"x/"] {
        assert_eq!(status_of_component(&dir,name).err().unwrap().kind(),io::ErrorKind::InvalidInput);
        assert_eq!(status_of(&dir,name.to_bytes()).err().unwrap().kind(),io::ErrorKind::InvalidInput);
        assert_eq!(component(name.to_bytes()).err().unwrap().kind(),io::ErrorKind::InvalidInput);
    }
    assert_eq!(status_of(&dir,b"a\0b").err().unwrap().kind(),io::ErrorKind::InvalidInput);
    assert_eq!(CALLS.load(Relaxed),0);
    let raw=CStr::from_bytes_with_nul(b"\xff\0").unwrap();
    assert!(component(raw.to_bytes()).is_ok());
    assert_eq!(status_of_component(&dir,raw).err().unwrap().kind(),io::ErrorKind::NotFound);
    fs::write("pinned/item",b"other")?;
    std::os::unix::fs::symlink("item","pinned/profile.once")?;
    let mut cost=0;
    for pending in [false,true] {
        if pending { fs::remove_file("pinned/item")?; }
        FRESH.store(0,Relaxed);
        let link=status_of_component(&dir,REQUEST_NAME)?;
        cost+=FRESH.load(Relaxed);
        assert_eq!(link.st_mode & libc::S_IFMT,libc::S_IFLNK);
        assert_eq!(link.st_ino,status_of(&dir,NAME)?.st_ino);
    }
    assert_eq!(CALLS.load(Relaxed),5);
    assert_eq!(cost,0);
""")
