//! Read-only process observation through libproc.
use std::mem::{MaybeUninit, size_of};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Usage {
    pub cpu_ns: u64,
    pub footprint: u64,
    pub resident: u64,
    pub threads: u32,
    pub idle_wakeups: u64,
    pub interrupt_wakeups: u64,
    pub disk_read: u64,
    pub disk_write: u64,
    pub start: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thread {
    pub id: u64,
    pub name: String,
    /// Percent of one core, as the scheduler reports it.
    pub cpu: f32,
}

#[repr(C)]
struct Timebase {
    numer: u32,
    denom: u32,
}
unsafe extern "C" {
    fn mach_timebase_info(info: *mut Timebase) -> libc::c_int;
}

fn timebase() -> (u64, u64) {
    static BASE: std::sync::OnceLock<(u64, u64)> = std::sync::OnceLock::new();
    *BASE.get_or_init(|| {
        let mut info = Timebase { numer: 0, denom: 0 };
        // SAFETY: the pointer is a live, writable local with the C layout of
        // mach_timebase_info_data_t.
        unsafe { mach_timebase_info(&mut info) };
        (info.numer.max(1).into(), info.denom.max(1).into())
    })
}

fn rusage(pid: i32) -> Option<libc::rusage_info_v4> {
    let mut info = MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: flavor V4 writes exactly one rusage_info_v4 into the buffer.
    let ok =
        unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, info.as_mut_ptr().cast()) == 0 };
    // SAFETY: zero is valid for every integer field and the kernel filled it.
    ok.then(|| unsafe { info.assume_init() })
}

fn info<T>(pid: i32, flavor: i32, arg: u64) -> Option<T> {
    let mut value = MaybeUninit::<T>::zeroed();
    let size = size_of::<T>() as i32;
    // SAFETY: callers pass the plain C struct that belongs to the flavor, and
    // the buffer size is that struct's size.
    let n = unsafe { libc::proc_pidinfo(pid, flavor, arg, value.as_mut_ptr().cast(), size) };
    // SAFETY: a full-size reply initialises the integer-only struct.
    (n == size).then(|| unsafe { value.assume_init() })
}

/// Same process only when the recorded start time also matches.
pub fn alive(pid: i32, start: u64) -> bool {
    pid > 0 && start > 0 && rusage(pid).is_some_and(|r| r.ri_proc_start_abstime == start)
}

pub fn usage(pid: i32) -> Option<Usage> {
    let r = rusage(pid)?;
    let (n, d) = timebase();
    let threads = info::<libc::proc_taskinfo>(pid, libc::PROC_PIDTASKINFO, 0)
        .map_or(0, |t| t.pti_threadnum.max(0) as u32);
    Some(Usage {
        cpu_ns: (r.ri_user_time + r.ri_system_time) * n / d,
        footprint: r.ri_phys_footprint,
        resident: r.ri_resident_size,
        threads,
        idle_wakeups: r.ri_pkg_idle_wkups,
        interrupt_wakeups: r.ri_interrupt_wkups,
        disk_read: r.ri_diskio_bytesread,
        disk_write: r.ri_diskio_byteswritten,
        start: r.ri_proc_start_abstime,
    })
}

pub fn descriptors(pid: i32) -> usize {
    // SAFETY: a null buffer asks only for the size the list would need.
    let n = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
    // proc_fdinfo is two 32-bit fields. The kernel pads the estimate.
    let mut buffer = vec![0u64; (n.max(0) as usize) / 8];
    if buffer.is_empty() {
        return 0;
    }
    // SAFETY: the buffer is writable for the size passed to the kernel.
    let used = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDLISTFDS,
            0,
            buffer.as_mut_ptr().cast(),
            (buffer.len() * 8) as i32,
        )
    };
    used.max(0) as usize / 8
}

pub fn threads(pid: i32) -> Vec<Thread> {
    const PROC_PIDLISTTHREADS: i32 = 6;
    let mut ids = vec![0u64; 512];
    // SAFETY: the buffer is writable for the size passed to the kernel.
    let used = unsafe {
        libc::proc_pidinfo(
            pid,
            PROC_PIDLISTTHREADS,
            0,
            ids.as_mut_ptr().cast(),
            (ids.len() * 8) as i32,
        )
    };
    ids.truncate(used.max(0) as usize / 8);
    ids.into_iter()
        .filter_map(|id| {
            let t: libc::proc_threadinfo = info(pid, libc::PROC_PIDTHREADINFO, id)?;
            let name: Vec<u8> = t
                .pth_name
                .iter()
                .take_while(|c| **c != 0)
                .map(|c| *c as u8)
                .collect();
            Some(Thread {
                id,
                name: crate::journal::clean(&String::from_utf8_lossy(&name)),
                cpu: t.pth_cpu_usage as f32 / 10.,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observes_itself_and_rejects_a_reused_pid() {
        let pid = std::process::id() as i32;
        let u = usage(pid).unwrap();
        assert!(u.footprint > 0 && u.threads > 0 && u.start > 0);
        assert!(alive(pid, u.start));
        assert!(!alive(pid, u.start + 1));
        assert!(!alive(pid, 0));
        assert!(descriptors(pid) >= 3);
        assert!(!threads(pid).is_empty());
        assert!(usage(-1).is_none());
    }
}
