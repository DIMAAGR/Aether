"""AET-241. Count preview passes and mutate private logs before publication."""
import unittest

from .path_open import directory_reader
from .selecao import ROOT, function
from .constant_modules import pilot

SOURCE = ROOT / "src/core/app/activity/startup/mod.rs"
RECEIPT = SOURCE.with_name("receipt.rs")
HOST = ROOT / "src/platforms/macos/private_files"
IDENTITY = ROOT / "src/core/foundation/identity.rs"

COMMON = r"""
use std::{fs::{self, File}, io::{self, Read}, path::Path, sync::OnceLock,
    os::unix::fs::{symlink, MetadataExt, OpenOptionsExt, PermissionsExt}};
const BROKER: &str = "startup 7 attach 1\nstartup 7 bind 2\nstartup 7 bound 3\nstartup 7 schedule 4\n";
const PREVIEW: &str = "startup pid=7 frame=3 received=5 presented=100\npresented=3 time=0.0000001\nbench idle completed\nclose sent\nrevoked\n";
"""

PASS = r"""
struct Probe<'a>(&'a str, std::cell::Cell<usize>);
impl std::ops::Deref for Probe<'_> {
    type Target = str;
    fn deref(&self) -> &str { self.0 }
}
impl Probe<'_> {
    fn lines(&self) -> std::str::Lines<'_> {
        self.1.set(self.1.get()+1);
        self.0.lines()
    }
}
fn main() {
    let read = |text: &str| parse(7, BROKER, &Probe(text, 0.into()));
    for bad in [
        PREVIEW.replace("pid=7", "pid=8"),
        PREVIEW.replace("frame=3", "frame=4"),
        PREVIEW.replace("time=0.0000001", "time=NaN"),
        PREVIEW.replace("received=5", "received=101"),
        PREVIEW.replace("bench idle completed\n", ""),
        PREVIEW.replace("close sent", "close sent\nclose sent"),
        PREVIEW.replace("revoked\n", "revoked"),
        format!("close sent\n{PREVIEW}"),
        format!("{PREVIEW}startup pid=7\nrevoked\n"),
    ] { assert_eq!(read(&bad).unwrap_err().kind(), io::ErrorKind::InvalidData); }
    assert_eq!(read(&PREVIEW.replace("completed","interrupted")).unwrap_err().kind(), io::ErrorKind::Other);
    let rows = PREVIEW.replace("bench idle", &("presented=4 time=0.2\n".repeat(5000)+"bench idle"))
        .replace("revoked", "presented=5 time=0.3\nrevoked");
    let data = Probe(&rows, 0.into());
    assert_eq!(parse(7,BROKER,&data).unwrap(), [1,2,3,4,5,100]);
    assert_eq!(data.1.get(), 1, "preview scans");
}
"""

# libSystem constants for the Darwin host. The production openat, component,
# metadata and directory checks below are extracted without replacing I/O.
HOST_TYPES = r"""
mod libc {
    #![allow(non_camel_case_types)]
    pub type c_int = i32;
    pub const O_RDONLY:i32=0;
    pub const O_WRONLY:i32=1;
    pub const O_RDWR:i32=2;
    pub const O_NONBLOCK:i32=4;
    pub const O_NOFOLLOW:i32=0x100;
    pub const O_CREAT:i32=0x200;
    pub const O_EXCL:i32=0x800;
    pub const O_DIRECTORY:i32=0x100000;
    pub const O_CLOEXEC:i32=0x1000000;
    unsafe extern "C" {
        pub fn openat(fd:i32, name:*const i8, flags:i32, ...) -> i32;
        pub fn mkfifo(name:*const i8, mode:i32) -> i32;
        pub fn alarm(seconds:u32) -> u32;
    }
}
#[derive(Default)]
struct Record {
    process: OnceLock<(i64,i64,u32,u64)>,
    frames: OnceLock<[i64;6]>,
}
const DIR:&str = "logs";
const INPUT:&str = "logs/startup.txt";
const OUTPUT:&str = "logs/preview.stdout";
fn setup() {
    fs::create_dir(DIR).unwrap();
    fs::set_permissions(DIR,fs::Permissions::from_mode(0o700)).unwrap();
    for file in [INPUT,"logs/authority.stdout"] {
        fs::write(file,BROKER).unwrap();
        fs::set_permissions(file,fs::Permissions::from_mode(0o600)).unwrap();
    }
    fs::write(OUTPUT,PREVIEW).unwrap();
}
fn collect(dir:&str, broker:&str)->bool {
    let record=Record::default();
    record.process.set((1,2,7,3)).unwrap();
    let result=record.collect(Path::new(dir),broker);
    assert_eq!(result.is_ok(),record.frames.get().is_some());
    result.is_ok()
}
static FAULT:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
fn parse(pid:u32,broker:&str,preview:&str)->io::Result<[i64;6]> {
    let result=production_parse(pid,broker,preview)?;
    match FAULT.load(std::sync::atomic::Ordering::Relaxed) {
        1 => {fs::write("replacement",BROKER)?;fs::rename("replacement",INPUT)?;}
        2 => fs::write(OUTPUT,format!("{PREVIEW}noise\n"))?,
        3 => {fs::rename(DIR,"old")?;setup();}
        _=>()
    }
    Ok(result)
}
"""

def source_reader(body):
    text = SOURCE.read_text()
    files = (HOST / "mod.rs").read_text() + (HOST / "directory.rs").read_text()
    methods = text[text.index("    pub(super) fn collect("):text.index("    fn finish(")]
    host = "".join(function(files, name) for name in (
        "same_directory", "same_version", "validate_component", "component", "open", "open_with", "open_component"
    ))
    pilot(COMMON + HOST_TYPES + function(text, "invalid")
          + function(RECEIPT.read_text(), "parse").replace("pub(super) fn parse(", "fn production_parse(")
          + function(IDENTITY.read_text(), "matches_decimal")
          + "mod private_files {use super::*; use std::{ffi::{CStr,CString},os::fd::{AsRawFd,FromRawFd}};"
          + host + directory_reader()
          + "} impl Record {" + methods.replace("pub(super) fn", "fn") + "}" + body)


class StartupReader(unittest.TestCase):
    def test_preview_pass(self):
        source = SOURCE.read_text()
        parser = (function(RECEIPT.read_text(), "parse").removeprefix("pub(super) ")
                  .replace("preview: &str", "preview: &Probe<'_>"))
        pilot(COMMON + function(source, "invalid") + PASS
              + function(IDENTITY.read_text(), "matches_decimal") + parser)

    def test_private_inputs(self):
        source_reader(r"""
fn main() {
    setup();
    for (mode,broker) in [(0o600,"startup.txt"),(0o644,"authority.stdout")] {
        fs::set_permissions(OUTPUT,fs::Permissions::from_mode(mode)).unwrap();
        assert!(collect(DIR,broker));
    }
    fs::rename(OUTPUT,"real").unwrap();
    symlink("../real",OUTPUT).unwrap();
    assert!(!collect(DIR,"startup.txt"),"followed preview link");
    fs::remove_file(OUTPUT).unwrap();
    fs::hard_link("real",OUTPUT).unwrap();
    assert!(!collect(DIR,"startup.txt"));
    fs::remove_file(OUTPUT).unwrap();
    fs::create_dir(OUTPUT).unwrap();
    assert!(!collect(DIR,"startup.txt"));
    fs::remove_dir(OUTPUT).unwrap();
    // SAFETY: static terminated path in the pilot's private working directory.
    unsafe {
        assert_eq!(libc::mkfifo(c"logs/preview.stdout".as_ptr(),0o600),0);
        libc::alarm(3);
    }
    assert!(!collect(DIR,"startup.txt"));
    unsafe { libc::alarm(0); }
    fs::remove_file(OUTPUT).unwrap();
    fs::write(OUTPUT,[0xff]).unwrap();
    assert!(!collect(DIR,"startup.txt"));
    fs::rename("real",OUTPUT).unwrap();
    symlink(DIR,"alias").unwrap();
    assert!(!collect("alias","startup.txt"));
    fs::rename(INPUT,"other").unwrap();
    symlink("../other",INPUT).unwrap();
    assert!(!collect(DIR,"startup.txt"));
    assert!(collect(DIR,"authority.stdout"));
}
""")

    def test_replaced_input(self):
        source_reader(r"""
fn main() {
    setup();
    for fault in 1..=3 {
        FAULT.store(fault,std::sync::atomic::Ordering::Relaxed);
        assert!(!collect(DIR,"startup.txt"),"published after replacement {fault}");
        fs::remove_dir_all(DIR).unwrap();
        setup();
    }
    FAULT.store(0,std::sync::atomic::Ordering::Relaxed);
    assert!(collect(DIR,"startup.txt"));
}
""")
