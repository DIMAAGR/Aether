"""Local Darwin spawn boundary, without launching any guest or changing limits."""
import unittest

from .selecao import ROOT, pilot


def exercise(main):
    source = (ROOT / "src/platforms/macos/process.rs").read_text()
    body = source[source.index("pub(crate) fn limit_memory("):source.index("/// How a child ended.")]
    for old, new in [
        ("command.pre_exec(move || {", "capture(move || {"),
        ("CString::new(value.as_bytes())", "counted(value.as_bytes())"),
    ]:
        assert body.count(old) == 1, old
        body = body.replace(old, new)
    pilot(SHIM + body + main)


SHIM = r"""
use std::{ffi::{CString, CStr, OsStr, c_void}, io, os::unix::ffi::OsStrExt,
          process::Command, sync::{Mutex, atomic::{AtomicUsize, Ordering::SeqCst}}};
static CALLBACK: Mutex<Option<Box<dyn FnMut() -> io::Result<()> + Send + Sync>>> = Mutex::new(None);
unsafe fn capture(cb: impl FnMut() -> io::Result<()> + Send + Sync + 'static) {
    assert!(CALLBACK.lock().unwrap().replace(Box::new(cb)).is_none());
}
const PROGRAM: &[u8] = b"/fixture/\xff";
static PROGRAMS: AtomicUsize = AtomicUsize::new(0);
static STAGE: AtomicUsize = AtomicUsize::new(0);
static STEP: AtomicUsize = AtomicUsize::new(0);
static DROPS: AtomicUsize = AtomicUsize::new(0);
static SAME: AtomicUsize = AtomicUsize::new(0);
fn counted(bytes: &[u8]) -> Result<CString, std::ffi::NulError> {
    if bytes == PROGRAM { PROGRAMS.fetch_add(1, SeqCst); }
    CString::new(bytes)
}
fn step(n: usize, err: i32) -> i32 {
    assert_eq!(STEP.fetch_add(1, SeqCst), n-1);
    if STAGE.load(SeqCst) == n { err } else { 0 }
}
#[allow(non_camel_case_types)]
mod libc {
    use super::*;
    pub type posix_spawnattr_t = *mut c_void;
    pub type c_char = i8;
    pub type c_int = i32;
    pub type c_short = i16;
    pub const POSIX_SPAWN_SETEXEC: i32 = 0x40;
    pub unsafe fn posix_spawnattr_init(p: &mut posix_spawnattr_t) -> i32 {
        let err = step(1, 12);
        // Token for identity only. Nothing dereferences it.
        if err == 0 { *p = std::ptr::dangling_mut::<u8>().cast(); }
        err
    }
    pub unsafe fn posix_spawnattr_destroy(p: &mut posix_spawnattr_t) -> i32 {
        DROPS.fetch_add(1, SeqCst);
        *p = std::ptr::null_mut();
        0
    }
    pub unsafe fn posix_spawnattr_setflags(p: &mut posix_spawnattr_t, flags: i16) -> i32 {
        assert!(!p.is_null());
        assert_eq!(flags as i32, POSIX_SPAWN_SETEXEC);
        step(2, 22)
    }
    pub unsafe fn posix_spawn(_: &mut i32, path: *const c_char, actions: *const c_void,
        attr: &posix_spawnattr_t, argv: *const *mut c_char, envp: *const *mut c_char) -> i32 {
        assert!(actions.is_null() && !attr.is_null());
        // The extracted callback retains these C strings and terminated pointer arrays.
        unsafe {
            assert_eq!(CStr::from_ptr(path).to_bytes(), PROGRAM);
            for (i, bytes) in [PROGRAM, b"--x", b"", b"\xfe"].iter().enumerate() {
                let ptr = *argv.add(i);
                assert!(!ptr.is_null());
                assert_eq!(CStr::from_ptr(ptr).to_bytes(), *bytes);
            }
            assert!((*argv.add(4)).is_null());
            assert!(!(*envp).is_null());
            assert_eq!(CStr::from_ptr(*envp).to_bytes(), b"A=\xfd");
            assert!((*envp.add(1)).is_null());
            SAME.store(std::ptr::eq(path, *argv) as usize, SeqCst);
        }
        step(4, 8)
    }
}
unsafe fn posix_spawnattr_setjetsam_ext(p: &mut libc::posix_spawnattr_t, flags: i16,
    priority: i32, active: i32, inactive: i32) -> i32 {
    assert!(!p.is_null());
    assert_eq!((flags,priority,active,inactive), (12,-1,512,512));
    step(3, 13)
}
"""


class ProcessPolicy(unittest.TestCase):
    def test_attributes_ownership(self):
        exercise(r"""
fn main() {
    let mut command = Command::new("fixture");
    command.env_clear();
    assert_eq!(limit_memory(&mut command, u32::MAX).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    assert_eq!((STEP.load(SeqCst), DROPS.load(SeqCst)), (0,0));
    let mut drops = Vec::new();
    for (stage, code) in [(1,12),(2,22),(3,13)] {
        STAGE.store(stage, SeqCst);
        assert_eq!(limit_memory(&mut command, 512).unwrap_err().raw_os_error(), Some(code));
        assert_eq!(STEP.swap(0,SeqCst), stage);
        assert!(CALLBACK.lock().unwrap().is_none());
        drops.push(DROPS.swap(0,SeqCst));
    }
    STAGE.store(0, SeqCst);
    let mut bad = Command::new("fixture");
    // Command can replace invalid argv entries internally before get_args.
    bad.env_clear().env("BAD", "a\0b");
    assert_eq!(limit_memory(&mut bad,512).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    assert!(CALLBACK.lock().unwrap().is_none());
    assert_eq!(STEP.swap(0,SeqCst),3);
    drops.push(DROPS.swap(0,SeqCst));
    limit_memory(&mut command,512).unwrap();
    assert_eq!(DROPS.load(SeqCst),0);
    drop(CALLBACK.lock().unwrap().take().unwrap());
    assert_eq!(STEP.load(SeqCst),3);
    drops.push(DROPS.load(SeqCst));
    assert_eq!(drops,[0,1,1,1,1]);
}
""")

    def test_program_once(self):
        exercise(r"""
fn main() {
    STAGE.store(4, SeqCst);
    let mut command = Command::new(OsStr::from_bytes(PROGRAM));
    command.arg("--x").arg("").arg(OsStr::from_bytes(b"\xfe"))
        .env_clear().env("A",OsStr::from_bytes(b"\xfd")).env_remove("UNSET");
    limit_memory(&mut command,512).unwrap();
    drop(command);
    let mut cb = CALLBACK.lock().unwrap().take().unwrap();
    let before = PROGRAMS.load(SeqCst);
    assert_eq!(cb().unwrap_err().raw_os_error(),Some(8));
    assert_eq!((STEP.load(SeqCst),DROPS.load(SeqCst)),(4,0));
    drop(cb);
    assert_eq!(DROPS.load(SeqCst),1);
    assert_eq!((before,PROGRAMS.load(SeqCst),SAME.load(SeqCst)),(1,1,1));
}
""")
