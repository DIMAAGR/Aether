//! Native scheduling policies for one admitted pthread.
use super::process;

const DISK: i32 = 0; // sys/resource.h: IOPOL_TYPE_DISK
const THREAD: i32 = 1; // IOPOL_SCOPE_THREAD
const LATENCY: u32 = libc::THREAD_LATENCY_QOS_POLICY as u32;
const TIER_BASE: i32 = 0xff0000; // mach/task_policy.h

unsafe extern "C" {
    fn getiopolicy_np(kind: i32, scope: i32) -> i32;
    fn setiopolicy_np(kind: i32, scope: i32, policy: i32) -> i32;
    fn pthread_get_qos_class_np(
        thread: libc::pthread_t,
        class: *mut u32,
        relative: *mut i32,
    ) -> i32;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Policy {
    pub(crate) importance: i32,
    pub(crate) io: DiskPolicy,
    pub(crate) latency: LatencyPolicy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiskPolicy {
    Standard,
    Throttle,
    Utility,
}

impl DiskPolicy {
    fn native(self) -> i32 {
        match self {
            Self::Standard => 5,
            Self::Throttle => 3,
            Self::Utility => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LatencyPolicy {
    Interactive,
    Background,
}

impl LatencyPolicy {
    fn native(self) -> i32 {
        TIER_BASE
            + match self {
                Self::Interactive => 1,
                Self::Background => 4,
            }
    }
}

#[derive(Debug)]
pub(crate) enum Error {
    Denied,
    Unavailable,
    Rollback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Native {
    importance: i32,
    io: i32,
    latency: i32,
    qos: u32,
    relative: i32,
}

fn mach(status: i32) -> Result<(), Error> {
    match status {
        libc::KERN_SUCCESS => Ok(()),
        libc::KERN_PROTECTION_FAILURE | libc::KERN_NO_ACCESS => Err(Error::Denied),
        _ => Err(Error::Unavailable),
    }
}

fn io_result(result: i32) -> Result<i32, Error> {
    if result >= 0 {
        return Ok(result);
    }
    match std::io::Error::last_os_error().kind() {
        std::io::ErrorKind::PermissionDenied => Err(Error::Denied),
        _ => Err(Error::Unavailable),
    }
}

fn snapshot(port: libc::mach_port_t) -> Result<Native, Error> {
    let key = process::thread_key();
    // SAFETY: the current pthread owns its live Mach port. Native output slots
    // match the single-word latency flavor and the public pthread ABI.
    unsafe {
        let importance = process::thread_precedence(key, None).map_err(|_| Error::Unavailable)?;
        let io = io_result(getiopolicy_np(DISK, THREAD))?;
        let mut latency = 0;
        let mut count = 1;
        let mut defaults = 0;
        mach(libc::thread_policy_get(
            port,
            LATENCY,
            &mut latency,
            &mut count,
            &mut defaults,
        ))?;
        if count != 1 {
            return Err(Error::Unavailable);
        }
        let mut qos = 0;
        let mut relative = 0;
        if pthread_get_qos_class_np(key as libc::pthread_t, &mut qos, &mut relative) != 0 {
            return Err(Error::Unavailable);
        }
        Ok(Native {
            importance,
            io,
            latency,
            qos,
            relative,
        })
    }
}

fn apply(port: libc::mach_port_t, before: Native, after: Native) -> Result<(), Error> {
    // SAFETY: this updates only the live calling thread. The latency flavor
    // takes a single signed integer. No operation targets a process.
    unsafe {
        if before.io != after.io {
            io_result(setiopolicy_np(DISK, THREAD, after.io))?;
        }
        if before.latency != after.latency {
            let mut latency = after.latency;
            mach(libc::thread_policy_set(port, LATENCY, &mut latency, 1))?;
        }
        if before.importance != after.importance || before.qos != after.qos {
            mach(
                process::thread_precedence(process::thread_key(), Some(after.importance))
                    .map_or_else(|status| status, |_| 0),
            )?;
        }
    }
    (snapshot(port)? == after)
        .then_some(())
        .ok_or(Error::Unavailable)
}

/// # Safety
/// The caller must keep the pthread alive and serialize its policy updates.
pub(crate) unsafe fn set_importance(key: usize, value: i32) -> Result<(), Error> {
    // SAFETY: the caller holds the live thread record for this sequence.
    let before =
        unsafe { process::thread_precedence(key, None) }.map_err(|_| Error::Unavailable)?;
    // SAFETY: the same live thread is held through both readbacks.
    unsafe {
        process::thread_precedence(key, Some(value))
            .map_err(|status| mach(status).err().unwrap_or(Error::Unavailable))?;
        if process::thread_precedence(key, None) == Ok(value) {
            return Ok(());
        }
        // Restoring a Mach priority cannot recover a prior pthread QoS class.
        let _ = process::thread_precedence(key, Some(before));
    }
    Err(Error::Rollback)
}

/// Apply and read back all native settings before the caller publishes its
/// Android state. A failed rollback requires discarding the isolated worker.
pub(crate) fn set_current(policy: Policy) -> Result<(), Error> {
    // SAFETY: pthread_self's port is borrowed for the duration of this syscall.
    let port = unsafe { libc::pthread_mach_thread_np(libc::pthread_self()) };
    let before = snapshot(port)?;
    let after = Native {
        importance: policy.importance,
        io: policy.io.native(),
        latency: policy.latency.native(),
        // Explicit Darwin policies supersede the requested pthread QoS class.
        qos: 0,
        relative: 0,
    };
    install(port, before, after)
}

fn install(port: libc::mach_port_t, before: Native, after: Native) -> Result<(), Error> {
    if let Err(error) = apply(port, before, after) {
        let current = snapshot(port).map_err(|_| Error::Rollback)?;
        // Explicit thread policies can permanently opt out of pthread QoS.
        // Refuse to continue with mismatched observed state if that happened.
        if current != before {
            apply(port, current, before).map_err(|_| Error::Rollback)?;
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port() -> libc::mach_port_t {
        // SAFETY: this is the live calling thread's borrowed port.
        unsafe { libc::pthread_mach_thread_np(libc::pthread_self()) }
    }

    fn base_priority() -> i32 {
        // SAFETY: this struct is all integer fields. The output array matches
        // THREAD_EXTENDED_INFO, and the borrowed port stays live.
        unsafe {
            let mut info: libc::thread_extended_info_data_t = std::mem::zeroed();
            let mut count = libc::THREAD_EXTENDED_INFO_COUNT;
            let status = libc::thread_info(
                port(),
                libc::THREAD_EXTENDED_INFO as u32,
                (&mut info as *mut libc::thread_extended_info_data_t).cast(),
                &mut count,
            );
            assert_eq!(status, 0);
            info.pth_priority
        }
    }

    const TOP: Policy = Policy {
        importance: 8,
        io: DiskPolicy::Standard,
        latency: LatencyPolicy::Interactive,
    };

    #[test]
    fn native_policy_moves_cpu_io_and_latency_without_changing_a_peer() {
        let (ready, observed) = std::sync::mpsc::channel();
        let (check, requested) = std::sync::mpsc::channel();
        let peer = std::thread::spawn(move || {
            let before = snapshot(port()).unwrap();
            ready.send(before).unwrap();
            requested.recv().unwrap();
            snapshot(port()).unwrap()
        });
        let before_peer = observed.recv().unwrap();
        std::thread::spawn(move || {
            set_current(TOP).unwrap();
            let top = base_priority();
            set_current(Policy {
                importance: 10,
                ..TOP
            })
            .unwrap();
            let raised = snapshot(port()).unwrap();
            assert_eq!(raised.importance, 10);
            assert!(base_priority() >= top);
            set_current(Policy {
                importance: -6,
                io: DiskPolicy::Throttle,
                latency: LatencyPolicy::Background,
            })
            .unwrap();
            assert!(base_priority() <= top);
            let background = snapshot(port()).unwrap();
            assert_eq!(background.importance, -6);
            assert_eq!(background.io, DiskPolicy::Throttle.native());
            assert_eq!(background.latency, LatencyPolicy::Background.native());
            set_current(TOP).unwrap();
            assert_eq!(base_priority(), top);
            check.send(()).unwrap();
        })
        .join()
        .unwrap();
        assert_eq!(peer.join().unwrap(), before_peer);
    }

    #[test]
    fn invalid_second_operation_restores_the_first_native_setting() {
        std::thread::spawn(|| {
            set_current(TOP).unwrap();
            let before = snapshot(port()).unwrap();
            let invalid = Native {
                io: DiskPolicy::Utility.native(),
                latency: -1,
                ..before
            };
            assert!(matches!(
                install(port(), before, invalid),
                Err(Error::Unavailable)
            ));
            assert_eq!(snapshot(port()).unwrap(), before);
        })
        .join()
        .unwrap();
    }
}
