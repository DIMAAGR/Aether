//! Public compare-and-wait API from os/os_sync_wait_on_address.h (macOS 14.4+).
use std::{io, sync::OnceLock, time::Duration};

type Wait = unsafe extern "C" fn(*mut libc::c_void, u64, usize, u32) -> libc::c_int;
type TimedWait = unsafe extern "C" fn(*mut libc::c_void, u64, usize, u32, u32, u64) -> libc::c_int;

static API: OnceLock<Option<(Wait, TimedWait)>> = OnceLock::new();

pub(crate) enum WaitError {
    Fault,
    Interrupted,
    OutOfMemory,
    TimedOut,
    Unsupported,
}

/// The address must stay aligned, mapped and readable in a shared mapping
/// until the kernel returns. The caller ensures the backing is faulted in.
pub(crate) unsafe fn wait_shared(
    at: usize,
    expected: u32,
    timeout: Option<Duration>,
) -> Result<(), WaitError> {
    let Some((wait, timed_wait)) = API.get_or_init(|| {
        // SAFETY: look up named, public exports with the signatures above.
        unsafe {
            let wait = libc::dlsym(libc::RTLD_DEFAULT, c"os_sync_wait_on_address".as_ptr());
            let timed = libc::dlsym(
                libc::RTLD_DEFAULT,
                c"os_sync_wait_on_address_with_timeout".as_ptr(),
            );
            if wait.is_null() || timed.is_null() {
                return None;
            }
            Some((
                std::mem::transmute::<*mut libc::c_void, Wait>(wait),
                std::mem::transmute::<*mut libc::c_void, TimedWait>(timed),
            ))
        }
    }) else {
        return Err(WaitError::Unsupported);
    };
    const SHARED: u32 = 1;
    const MACH_ABSOLUTE_TIME: u32 = 32;
    let ptr = at as *mut libc::c_void;
    let result = if let Some(timeout) = timeout {
        if timeout.is_zero() {
            return Err(WaitError::TimedOut);
        }
        let nanos = u64::try_from(timeout.as_nanos()).map_err(|_| WaitError::Unsupported)?;
        // SAFETY: the caller holds the shared mapping for this call.
        unsafe {
            timed_wait(
                ptr,
                u64::from(expected),
                4,
                SHARED,
                MACH_ABSOLUTE_TIME,
                nanos,
            )
        }
    } else {
        // SAFETY: the caller holds the shared mapping for this call.
        unsafe { wait(ptr, u64::from(expected), 4, SHARED) }
    };
    if result < 0 {
        Err(match io::Error::last_os_error().raw_os_error() {
            Some(libc::EFAULT) => WaitError::Fault,
            Some(libc::EINTR) => WaitError::Interrupted,
            Some(libc::ENOMEM) => WaitError::OutOfMemory,
            Some(libc::ETIMEDOUT) => WaitError::TimedOut,
            _ => WaitError::Unsupported,
        })
    } else {
        Ok(())
    }
}
