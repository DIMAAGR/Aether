"""Single-process FIFO controls. No session, process signals or external runtime."""
import errno
import os
import unittest

from .selecao import ROOT, function, pilot


MAC = ROOT / "src/platforms/macos"


def fixture(directory):
    for name in ("control", "background"):
        os.mkfifo(directory / name, 0o600)


def source():
    control = (MAC / "session_control.rs").read_text()
    private = (MAC / "private_files/directory.rs").read_text().replace("pub(super) fn component(", "fn component(")
    events = (MAC / "fd_events.rs").read_text()
    # Use the host headers exposed by os for the standalone rustc fixture.
    flags = ("O_RDWR", "O_RDONLY", "O_WRONLY", "O_CREAT", "O_EXCL",
             "O_NOFOLLOW", "O_NONBLOCK", "O_CLOEXEC")
    abi = "".join(f"pub const {k}: i32 = {getattr(os, k)};\n" for k in flags)
    abi += f"pub const ENXIO: i32 = {errno.ENXIO};\n"
    return r"""
use std::{ffi::{CString,CStr},fs::File,io::{self, Read, ErrorKind},
          os::fd::{AsFd,AsRawFd,BorrowedFd,FromRawFd},
          os::unix::fs::{FileTypeExt,MetadataExt}};
mod libc {
    pub use std::ffi::c_int;
    unsafe extern "C" {
        pub fn openat(fd:i32, name:*const std::ffi::c_char, flags:i32, ...) -> i32;
        pub fn write(fd:i32, data:*const std::ffi::c_void, length:usize) -> isize;
    }
""" + abi + "}\nmod private_files { use super::*;\n" + "\n".join(
        function(private, n) for n in ("validate_component", "component", "open", "open_with")
    ) + "\n}\nmod fd_events { use super::*;\n" + function(events, "write_pipe") + (
        "\n}\n" + control[control.index("const NAME:"):control.index("pub(crate) struct SessionControl")]
        + "\n".join(function(control, n) for n in ("checked", "connect", "ask", "end_background", "write"))
    )


FULL = r"""
fn drain(fifo: &mut File) -> Vec<u8> {
    let mut bytes = Vec::new();
    let err = fifo.read_to_end(&mut bytes).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::WouldBlock);
    bytes
}
fn main() -> io::Result<()> {
    let dir = File::open(".")?;
    let close = || if BACK { end_background(&dir) } else { ask(&dir, Request::Close) };
    assert!(!close()?);
    let mut other = private_files::open(&dir, if BACK {b"control"} else {b"background"},true,true,false)?;
    let mut fifo = private_files::open(&dir, if BACK {b"background"} else {b"control"},true,true,false)?;
    let fd_count = || std::fs::read_dir("/dev/fd").unwrap().count();
    let start = fd_count();
    assert!(close()?);
    assert_eq!(drain(&mut fifo), b"c");
    let fill = if BACK {b'c'} else {b's'};
    let mut count = 0;
    for width in [512,1] {
        let block = vec![fill;width];
        loop {
            match fd_events::write_pipe(fifo.as_fd(),&block) {
                Ok(n) if n>0 => count+=n,
                Err(e) if e.kind()==ErrorKind::WouldBlock => break,
                result => panic!("unexpected fill {result:?}"),
            }
            assert!(count<16*1024*1024);
        }
    }
    assert!(count>0);
    if !BACK { assert!(ask(&dir, Request::Show)?); }
    let replies = [close(),close()].map(|r|r.map_err(|e|e.kind()));
    let queued = drain(&mut fifo);
    eprintln!("background={BACK} queued={} replies={replies:?}",queued.len());
    assert_eq!(queued,vec![fill;count]);
    assert!(drain(&mut other).is_empty());
    assert!(close()?);
    assert_eq!(drain(&mut fifo),b"c");
    assert_eq!(fd_count(),start);
    drop(fifo);
    assert!(!close()?);
    assert_eq!(replies,[Err(ErrorKind::ResourceBusy);2]);
    Ok(())
}
"""


class SessionClose(unittest.TestCase):
    def test_full_foreground(self):
        pilot(source() + "\nconst BACK:bool=false;\n" + FULL, fixture)

    def test_full_background(self):
        pilot(source() + "\nconst BACK:bool=true;\n" + FULL, fixture)

    def test_zero_write(self):
        body = source().replace("fd_events::write_pipe(", "zero(")
        self.assertIn("zero(", body)
        pilot(body + r"""
fn zero(_: BorrowedFd<'_>, bytes:&[u8]) -> io::Result<usize> {
    assert_eq!(bytes.len(),1);
    Ok(0)
}
fn main() -> io::Result<()> {
    let dir=File::open(".")?;
    let _a=private_files::open(&dir,b"control",true,true,false)?;
    let _b=private_files::open(&dir,b"background",true,true,false)?;
    let results=[ask(&dir,Request::Show),ask(&dir,Request::Close),end_background(&dir)]
        .map(|r| r.map_err(|e|e.kind()));
    assert_eq!(results,[Err(ErrorKind::WriteZero);3]);
    Ok(())
}
""", fixture)
