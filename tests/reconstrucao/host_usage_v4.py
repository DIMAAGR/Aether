"""Exercise both Darwin V4 consumers with deterministic native call outcomes."""
import unittest

from .selecao import ROOT, function, pilot


def item(source, start, indent=""):
    at = source.index(start)
    return source[at:source.index("\n" + indent + "}", at) + len(indent) + 2]


class HostUsageV4(unittest.TestCase):
    def test_accounting(self):
        mac = ROOT / "src/platforms/macos"
        process = (mac / "process/mod.rs").read_text()
        identity = (mac / "process_identity.rs").read_text()
        reader = mac / "process_usage.rs"
        pilot(SOURCE.replace("@READ@", reader.read_text() if reader.exists() else "")
              .replace("@ENDING@", item(process, "pub(crate) enum Ending"))
              .replace("@WAIT@", function(process, "ending"))
              .replace("@USAGE@", item(identity, "pub(crate) struct Usage"))
              .replace("@QUERY@", item(identity, "pub(crate) fn usage(", "    ")),
              features=("keystore",))


SOURCE = r"""
#[allow(non_camel_case_types)]
mod libc {
    use std::cell::Cell;
    pub type c_int = i32;
    pub type pid_t = i32;
    pub type rusage_info_t = *mut std::ffi::c_void;
    pub const RUSAGE_INFO_V4: i32 = 4;
    pub const PROC_PIDTASKINFO: i32 = 4;
    pub const ESRCH: i32 = 3;
    pub const CLD_EXITED: i32 = 1;
    pub const CLD_KILLED: i32 = 2;
    pub const SIGKILL: i32 = 9;
    pub const P_PID: i32 = 1;
    pub const WEXITED: i32 = 4;
    pub const WNOWAIT: i32 = 8;
    pub const WNOHANG: i32 = 16;

    pub struct siginfo_t { pub si_pid:i32, pub si_code:i32, pub si_status:i32 }
    pub struct rusage_info_v4 {
        pub ri_phys_footprint:u64, pub ri_resident_size:u64,
        pub ri_lifetime_max_phys_footprint:u64, pub ri_proc_start_abstime:u64,
    }
    pub struct proc_taskinfo { pub pti_faults:i32, pub pti_pageins:i32 }
    thread_local! {
        pub static FAIL: Cell<bool> = const { Cell::new(false) };
        pub static QUERY: Cell<usize> = const { Cell::new(0) };
        pub static TASK: Cell<usize> = const { Cell::new(0) };
        pub static CODE: Cell<i32> = const { Cell::new(CLD_KILLED) };
    }
    unsafe extern "C" { fn __error() -> *mut i32; }

    pub unsafe fn proc_pid_rusage(pid:i32, kind:i32, out:*mut rusage_info_t) -> i32 {
        assert_eq!((pid,kind),(23,RUSAGE_INFO_V4));
        QUERY.set(QUERY.get()+1);
        if FAIL.get() {
            // SAFETY: Darwin returns a writable pointer to this thread's errno.
            unsafe { *__error() = 13; }
            return -1;
        }
        // SAFETY: the tested adapter provides one writable V4 record.
        unsafe { out.cast::<rusage_info_v4>().write(rusage_info_v4 {
            ri_phys_footprint: 57, ri_resident_size: 42,
            ri_lifetime_max_phys_footprint: (12 << 20)+7, ri_proc_start_abstime: 3,
        }); }
        0
    }
    pub unsafe fn proc_pidinfo(pid:i32, kind:i32, _:u64, out:*mut std::ffi::c_void, n:i32)->i32 {
        assert_eq!((pid,kind,n),(23,PROC_PIDTASKINFO,size_of::<proc_taskinfo>() as i32));
        TASK.set(TASK.get()+1);
        // SAFETY: a single writable task record and the thread's errno are live.
        unsafe {
            *__error() = 5;
            out.cast::<proc_taskinfo>().write(proc_taskinfo {pti_faults:-1,pti_pageins:8});
        }
        n
    }
    pub unsafe fn waitid(_:i32,pid:u32,out:*mut siginfo_t,flags:i32)->i32 {
        assert_ne!(flags & WNOWAIT,0);
        // SAFETY: ending supplied one live siginfo_t.
        unsafe { out.write(siginfo_t {si_pid:pid as i32,si_code:CODE.get(),si_status:SIGKILL}); }
        0
    }
}
mod process_usage {
    @READ@
    use crate::libc;
}
mod process {
    use crate::libc;
    use std::time::{Duration,Instant};
    pub struct Child;
    impl Child { fn id(&self)->u32 { 23 } }
    pub fn absolute_to_nanos(t:u64)->std::io::Result<u64> { Ok(t * 2) }
    #[derive(Debug,PartialEq)]
    @ENDING@
    @WAIT@
}
mod identity {
    use crate::libc;
    use std::io;
    #[derive(Debug)]
    @USAGE@
    pub struct Process(pub bool);
    impl Process {
        fn pid(&self)->u32 { 23 }
        fn is_alive(&self)->bool { self.0 }
        @QUERY@
    }
}
fn main() {
    use libc::{CODE,FAIL,QUERY,TASK};
    use process::{ending,Child,Ending};
    let end = || ending(&Child,std::time::Duration::ZERO);
    CODE.set(libc::CLD_EXITED);
    assert_eq!(end(),Some(Ending::Exited(9)));
    assert_eq!(QUERY.get(),0);
    CODE.set(libc::CLD_KILLED);
    assert_eq!(end(),Some(Ending::Killed(Some(12))));
    let u = identity::Process(true).usage().unwrap();
    assert_eq!((u.footprint,u.resident,u.faults,u.pageins,u.start_ns),(57,42,0,8,6));
    assert_eq!(identity::Process(false).usage().unwrap_err().raw_os_error(),Some(libc::ESRCH));
    assert_eq!(TASK.get(),2);
    FAIL.set(true);
    assert_eq!(end(),Some(Ending::Killed(None)));
    assert_eq!(identity::Process(true).usage().unwrap_err().raw_os_error(),Some(13));
    assert_eq!(TASK.get(),2);
    assert_eq!(process_usage::read_v4(23).err().unwrap().raw_os_error(),Some(13));
    assert_eq!(QUERY.get(),6);
}
"""
