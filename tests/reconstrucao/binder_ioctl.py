"""Exercise ioctl itself with a counted guest address space and no Android worker."""
import re
import unittest

from .linux_words import WORDS
from .selecao import ROOT, function, pilot

BASE = ROOT / "src/subsystems/linux/binder"
MOD = BASE / "mod.rs"
IOCTL = BASE / "ioctl.rs"

FIXTURE = r"""
use std::{cell::Cell, sync::{Arc,Mutex}};
#[derive(Debug,PartialEq)] struct Pending(&'static str);
const VERSION:i32=8;
const EFAULT:i64=14;
const EINVAL:i64=22;
const EBADF:i64=9;
const EACCES:i64=13;
mod errno {pub(super) use super::EBADF;}
mod subsystems {pub mod android {pub mod binder {pub const HW_DEVICE:u32=2;}}}
thread_local!{
    static HAS_TRANSPORT:Cell<bool>=Cell::new(true);
    static CALLS:Cell<usize>=Cell::new(0);
    static DOMAIN:Cell<usize>=Cell::new(0);
    static EXIT:Cell<usize>=Cell::new(0);
    static BAD:Cell<usize>=Cell::new(0);
    static ADMITTED:Cell<bool>=Cell::new(true);
    static DATA:Cell<[u8;24]>=Cell::new([0;24]);
}
static FILES:Mutex<Files>=Mutex::new(Files);
struct Files;
impl Files{
    fn binder(&self,fd:i32)->Option<Mutex<Open>>{
        matches!(fd,1|2).then(||Mutex::new(Open(fd as u32)))
    }
    fn binder_admitted(&self)->bool{ ADMITTED.get() }
    fn fcntl(&self,fd:i32,_:i32)->Result<i64,Pending>{Ok(if fd<0{-EBADF}else{1})}
    fn binder_domain(&self)->Option<Arc<Domain>>{
        DOMAIN.set(DOMAIN.get()+1);
        Some(Arc::new(Domain))
    }
}
struct Open(u32);
impl Open{
    fn device(&self)->u32{self.0}
    fn thread_exit(&mut self,tid:i64){assert_eq!(tid,42);EXIT.set(EXIT.get()+1)}
    fn set_max_threads(&mut self,n:u32){assert_eq!(n,7)}
    fn set_oneway_spam_detection(&mut self,value:bool){assert!(value)}
    fn hold_context(&mut self,_:()){}
}
static RAM:Mutex<Memory>=Mutex::new(Memory);
static SPACE:Monitor=Monitor;
struct Monitor;
impl Monitor {
    fn lock(&self)->std::sync::LockResult<std::sync::MutexGuard<'static,Memory>>{
        assert!(FILES.try_lock().is_ok());
        CALLS.set(CALLS.get()+1);
        RAM.lock()
    }
}
struct Memory;
impl Memory {
    fn accessible(&self,address:usize,size:usize,_:bool)->Result<bool,Pending>{
        assert_eq!(address,128);
        assert!(matches!(size,4|24));
        Ok(CALLS.get()!=BAD.get())
    }
}
mod copy{
    use super::*;
    pub fn read(_:usize,out:&mut[u8])->bool{
        assert!(RAM.try_lock().is_err());
        out.copy_from_slice(&DATA.get()[..out.len()]);
        true
    }
    pub unsafe fn write(_:usize,src:&[u8])->bool{
        assert!(RAM.try_lock().is_err());
        let mut b=DATA.get();b[..src.len()].copy_from_slice(src);DATA.set(b);
        true
    }
}
mod threads{pub fn tid()->Result<i64,super::Pending>{Ok(42)}}
fn released(){assert!(FILES.try_lock().is_ok() && RAM.try_lock().is_ok())}
fn write_read(_:usize,_:&Mutex<Open>,domain:Option<&Domain>)->Result<i64,Pending>{
    released();assert!(domain.is_some());Ok(13)
}
struct Domain;
struct ContextNode{flags:u32,binder:u64,cookie:u64}
enum ContextError{Busy,Denied,DifferentUid,PolicyUnavailable}
impl Domain{
    fn node_counts(&self,h:u32)->std::io::Result<(u32,u32)>{released();assert_eq!(h,7);Ok((3,4))}
    fn thread_exit(&self,t:i64)->std::io::Result<()>{released();assert_eq!(t,42);EXIT.set(EXIT.get()+1);Ok(())}
    fn install_context(&self,n:ContextNode)->Result<(),ContextError>{
        released();assert_eq!(n.flags,0);Ok(())
    }
}
fn call(fd:i64,cmd:u32)->Result<i64,Pending>{
    CALLS.set(0);DOMAIN.set(0);DATA.set([0;24]);
    let mut data=DATA.get();data[0]=7;DATA.set(data);
    let r=driver::ioctl([fd as u64,cmd as u64,128,0,0,0]);
    released();r
}
"""


def exercise(case):
    parent = (MOD if MOD.exists() else BASE.with_suffix(".rs")).read_text()
    source = IOCTL.read_text() if IOCTL.exists() else parent
    constants = "\n".join(dict.fromkeys(re.findall(
        r"^const (?:BINDER_\w+|TCGETS|TIOCGWINSZ|ENOTTY|EBUSY|EPERM|EIO):.*$",
        parent + "\n" + source, re.M)))
    helpers = "\n".join(function(parent, name) for name in ("read_bytes", "write_bytes"))
    body = source[source.index("pub(in super::super) fn ioctl("):] if IOCTL.exists() else function(source, "ioctl")
    # The synthetic parent has no Linux grandparent. Preserve the dispatch body.
    body = body.replace("pub(in super::super)", "pub(super)")
    pilot(WORDS + FIXTURE + constants + helpers + "\nmod driver {use super::*;\n" + body
          + "\n}\nfn main(){\n" + case + "\n}")


class BinderIoctl(unittest.TestCase):
    def test_space(self):
        exercise(r"""
    assert_eq!(call(1,BINDER_WRITE_READ).unwrap(),13);
    assert_eq!((CALLS.get(),DOMAIN.get()),(0,1));
    assert_eq!(call(1,BINDER_THREAD_EXIT).unwrap(),0);
    assert_eq!((CALLS.get(),DOMAIN.get(),EXIT.get()),(0,1,2));
    assert!(!HAS_TRANSPORT.get());
    assert!(call(1,0).is_err());
    assert_eq!((CALLS.get(),DOMAIN.get()),(0,0));
""")

    def test_ranges(self):
        exercise(r"""
    for (cmd,errno,domain) in [(BINDER_VERSION,EINVAL,0),(BINDER_SET_MAX_THREADS,EINVAL,0),
        (BINDER_ENABLE_ONEWAY_SPAM_DETECTION,EFAULT,0),(BINDER_SET_CONTEXT_MGR_EXT,EINVAL,1),
        (BINDER_GET_NODE_INFO_FOR_REF,EFAULT,1)] {
        BAD.set(1);
        assert_eq!(call(1,cmd).unwrap(),-errno);
        assert_eq!((CALLS.get(),DOMAIN.get()),(1,domain));
        BAD.set(0);
        assert_eq!(call(1,cmd).unwrap(),0);
        assert_eq!(DOMAIN.get(),domain);
        if cmd==BINDER_GET_NODE_INFO_FOR_REF{
            assert_eq!(CALLS.get(),2);
            assert_eq!(DATA.get()[4..12],[3,0,0,0,4,0,0,0]);
            BAD.set(2);
            assert_eq!(call(1,cmd).unwrap(),-EFAULT);
            assert_eq!(DATA.get()[4..12],[0;8]);
        }else{assert_eq!(CALLS.get(),1)}
    }
""")

    def test_devices(self):
        exercise(r"""
    for cmd in [BINDER_GET_NODE_INFO_FOR_REF,BINDER_WRITE_READ,BINDER_THREAD_EXIT,
                BINDER_SET_CONTEXT_MGR_EXT,0]{
        assert_eq!(call(2,cmd).unwrap(),-EPERM);
        assert_eq!((CALLS.get(),DOMAIN.get()),(0,0));
    }
    for cmd in [BINDER_VERSION,BINDER_SET_MAX_THREADS,BINDER_ENABLE_ONEWAY_SPAM_DETECTION]{
        assert_eq!(call(2,cmd).unwrap(),0);
        assert_eq!((CALLS.get(),DOMAIN.get()),(1,0));
    }
    for cmd in [BINDER_VERSION,BINDER_WRITE_READ]{
        assert_eq!(call(-1,cmd).unwrap(),-EBADF);
        assert_eq!(call(0,cmd).unwrap(),-ENOTTY);
        ADMITTED.set(false);
        assert!(call(0,cmd).is_err());
        ADMITTED.set(true);
    }
    assert_eq!(call(-1,TCGETS).unwrap(),-EBADF);
    assert_eq!(call(0,TCGETS).unwrap(),-ENOTTY);
    assert_eq!(call(0,TIOCGWINSZ).unwrap(),-EACCES);
    assert!(call(0,0).is_err());
""")

    def test_layout(self):
        self.assertTrue(MOD.is_file() and IOCTL.is_file())
        parent = MOD.read_text()
        self.assertIn("mod ioctl;", parent)
        self.assertIn("pub(super) use ioctl::ioctl;", parent)
        self.assertNotIn("fn ioctl(", parent)
        child = IOCTL.read_text()
        self.assertNotIn("SPACE.lock", child)
        self.assertEqual(child.count("files.binder_domain()"), 1)
        for name in re.findall(r"^const (BINDER_\w+):", child, re.M):
            self.assertEqual(len(re.findall(r"\b" + name + r"\b", child.split("let scope = match request {")[1].split("};",1)[0])), 1, name)
