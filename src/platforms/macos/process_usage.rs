//! Per-process accounting by PID. Callers establish identity and liveness.
use std::{io, mem::MaybeUninit};

pub(super) fn read_v4(pid: libc::pid_t) -> io::Result<libc::rusage_info_v4> {
    let mut usage = MaybeUninit::<libc::rusage_info_v4>::zeroed();
    // SAFETY: the flavor selects one V4 record. The buffer is exclusive
    // and remains live for the synchronous libproc call.
    if unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, usage.as_mut_ptr().cast()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: libproc succeeded and all integer fields started zeroed.
    Ok(unsafe { usage.assume_init() })
}
