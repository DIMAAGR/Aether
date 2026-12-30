"""AET-248. Simulate Darwin registration races without PID reuse or real signals."""
import unittest

from .selecao import ROOT, function, pilot
from .cancel import poll_impl


def examine(test):
    mac = ROOT / "src/platforms/macos"
    proc = (mac / "process/watch.rs").read_text()
    # The refusal is synthetic, so the shared adapter gets the same errno.
    register = function((mac / "fd_events.rs").read_text(), "register")
    hub = (mac / "iosurface_hub/mod.rs").read_text()
    view = (ROOT / "src/core/app/activity/binder_domain/direct/presenter/window.rs").read_text()
    section = proc[proc.index("/// Watch only an owned"):proc.index("/// Arm NOTE_EXIT")]
    trait = "pub(crate) trait WaitChild"
    if trait in proc:
        section = proc[proc.index(trait):proc.index("/// Watch only an owned")] + section
    section += proc[proc.index("fn watch_and_wait"):]
    process = hub[hub.index("pub(crate) struct SpawnedProc"):hub.index("/// Spawns a trusted")]
    direct = (ROOT / "src/core/app/activity/binder_domain/direct/mod.rs").read_text()
    window = ("use self::Spawned as ViewProc;\n"
              + direct[direct.index("enum Spawned"):direct.index("type Participant =")])
    setup = view[view.index("    let startup = Duration::from_secs(65)"):view.index("    let mut deadline = Some(start + startup)")]
    pilot(r"""
use std::{io,fs::File,process::{Child,ExitStatus},os::{unix::process::ExitStatusExt,
          fd::{AsFd,AsRawFd,BorrowedFd}},time::{Duration,Instant},ffi::c_int,
          sync::atomic::{AtomicUsize,Ordering::SeqCst}};
static SUBSCRIBE:AtomicUsize=AtomicUsize::new(0);
static PROBES:AtomicUsize=AtomicUsize::new(0);
static EVENTS:AtomicUsize=AtomicUsize::new(0);
static POLLS:AtomicUsize=AtomicUsize::new(0);
static INTERRUPT:AtomicUsize=AtomicUsize::new(0);
mod thread {
    pub fn sleep(t:std::time::Duration) {
        if t.as_millis()==5 {super::POLLS.fetch_add(1,super::SeqCst);}
    }
}
mod libc {
    #![allow(non_camel_case_types)]
    use super::*;
    pub type pid_t=i32;
    pub const WNOHANG:i32=1;
    pub const SIGKILL:i32=9;
    pub const ESRCH:i32=3;
    pub const EVFILT_PROC:i16 = -5;
    pub const EVFILT_READ:i16 = -1;
    pub const EV_ADD:u16=1;
    pub const EV_ONESHOT:u16=16;
    pub const EV_ERROR:u16=16384;
    pub const NOTE_EXIT:u32=0x80000000;
    pub struct kevent { pub ident: usize,pub filter:i16,pub flags:u16,pub fflags:u32,
                        pub data:isize,pub udata:*mut u8 }
    pub struct timespec { pub tv_sec:i64,pub tv_nsec:i64 }
    pub unsafe fn kevent(_:i32,c:*const kevent,n:i32,out:*mut kevent,m:i32,_:*const timespec)->i32 {
        if n==1 {
            // Caller provides a single initialized change. No pointer escapes.
            let change=unsafe{&*c};
            assert_eq!((change.ident,change.filter,change.fflags),(44,EVFILT_PROC,NOTE_EXIT));
            let i=SUBSCRIBE.fetch_add(1,SeqCst);
            if i<INTERRUPT.load(SeqCst) {return -1;}
            return 0;
        }
        assert_eq!(m,1);
        EVENTS.fetch_add(1,SeqCst);
        // Exactly one slot is provided by the real wait loop.
        unsafe{out.write(kevent{ident:44,filter:EVFILT_PROC,flags:0,fflags:NOTE_EXIT,data:0,udata:std::ptr::null_mut()})}
        1
    }
    pub unsafe fn waitpid(pid:i32,_:*mut i32,flags:i32)->i32 {
        assert_eq!(pid,44);
        if flags==0 || PROBES.fetch_add(1,SeqCst)>4 {pid} else {0}
    }
    pub unsafe fn kill(_:i32,_:i32)->i32 {0}
}
mod fd_events {
    use super::*;
    pub struct ReadQueue(File);
    impl ReadQueue {
        pub fn new()->io::Result<Self>{File::open("/dev/null").map(Self)}
        pub fn as_fd(&self)->BorrowedFd<'_>{self.0.as_fd()}
        pub fn change(&self,_:BorrowedFd<'_>,_:Option<usize>)->io::Result<()> {unreachable!()}
    }
""" + register.replace("io::Error::last_os_error()", "io::Error::from_raw_os_error(libc::ESRCH)") + r"""
}
mod process {
    use super::*;
    use fd_events::{ReadQueue, register};
    fn set_nonblocking(_:BorrowedFd<'_>,_:bool)->io::Result<()> {unreachable!()}
    fn read_pipe(_:BorrowedFd<'_>,_:&mut [u8])->io::Result<usize> {unreachable!()}
""" + section.replace("io::Error::last_os_error()", "io::Error::from_raw_os_error(libc::ESRCH)") + r"""
}
mod platforms {use crate::process; pub mod iosurface_hub {
    use crate::*;
""" + process + r"""
    pub fn fixture()->SpawnedProc { SpawnedProc { pid:44, status:None } }
}}
struct Running(Child);
""" + poll_impl() + r"""
impl Running {
    fn wait_success(self,_:&str,_:Duration)->io::Result<()>{unreachable!()}
}
""" + window.replace("io::Error::last_os_error()", "io::Error::from_raw_os_error(libc::ESRCH)") + r"""
fn arm(view:&mut ViewProc)->io::Result<()> {
    let queue=fd_events::ReadQueue::new()?;
    let start=Instant::now();
""" + setup + r"""
    Ok(())
}
fn main() {
    let p=platforms::iosurface_hub::fixture();
""" + test + "\n}")


class Posix(unittest.TestCase):
    def test_one_event(self):
        examine(r"""
    p.wait_success("window",Duration::from_secs(2)).unwrap();
    assert_eq!((SUBSCRIBE.load(SeqCst), EVENTS.load(SeqCst), POLLS.load(SeqCst)),(1,1,0));
""")

    def test_registration_race(self):
        examine(r"""
    INTERRUPT.store(1,SeqCst);
    let mut view=ViewProc::Posix(p);
    arm(&mut view).unwrap();
    assert_eq!(SUBSCRIBE.load(SeqCst),2);
    INTERRUPT.store(usize::MAX,SeqCst);
    PROBES.store(0,SeqCst);
    assert_eq!(arm(&mut view).unwrap_err().kind(),io::ErrorKind::NotConnected);
""")
