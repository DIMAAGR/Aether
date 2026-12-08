//! Experimental Android thread profiles, scoped to an admitted worker.
use super::{THREADS, tid};
use crate::platforms::{process, thread_policy};
use crate::subsystems::linux::{FILES, Pending, errno::EACCES};
use thread_policy::{DiskPolicy, LatencyPolicy, Policy};

/// Command in the private prctl ABI of the pinned Process JNI module.
pub(in crate::subsystems::linux) const SET_THREAD_GROUP: u64 = 0x4145_5453;
pub(in crate::subsystems::linux) const SET_THREAD_CPUSET: u64 = 0x4145_5443;
const ESRCH: i64 = 3;
const EINVAL: i64 = 22;
const EOPNOTSUPP: i64 = 95;

#[derive(Clone, Copy, Default)]
pub(super) struct Scheduling {
    nice: i32,
    group: Option<Group>,
}

#[derive(Clone, Copy)]
enum Group {
    Background,
    Foreground,
    System,
    TopApp,
}

impl Group {
    fn policy(self, nice: i32) -> Policy {
        let (boost, io, latency) = match self {
            Self::Background => (-6, DiskPolicy::Throttle, LatencyPolicy::Background),
            Self::Foreground => (4, DiskPolicy::Standard, LatencyPolicy::Interactive),
            Self::System => (0, DiskPolicy::Utility, LatencyPolicy::Interactive),
            Self::TopApp => (8, DiskPolicy::Standard, LatencyPolicy::Interactive),
        };
        Policy {
            importance: boost - nice,
            io,
            latency,
        }
    }
}

pub(super) fn admitted() -> bool {
    FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .binder_domain()
        .is_some_and(|identity| identity.is_system_server())
}

fn error(error: thread_policy::Error) -> i64 {
    match error {
        thread_policy::Error::Denied => -EACCES,
        thread_policy::Error::Unavailable => -EOPNOTSUPP,
        thread_policy::Error::Rollback => {
            eprintln!("thread policy: rollback failed, discarding the worker");
            process::exit_worker(3);
        }
    }
}

pub(super) fn current() -> Scheduling {
    let Ok(tid) = tid() else {
        return Scheduling::default();
    };
    THREADS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .attached
        .get(&(tid as i32))
        .map_or_else(Scheduling::default, |entry| entry.scheduling)
}

pub(super) fn inherit(state: Scheduling) -> Result<(), i64> {
    if let Some(group) = state.group {
        return thread_policy::set_current(group.policy(state.nice)).map_err(error);
    }
    if state.nice == 0 {
        return Ok(());
    }
    // SAFETY: the newly created thread owns its live pthread handle.
    unsafe { process::thread_precedence(process::thread_key(), Some(-state.nice)) }
        .map(|_| ())
        .map_err(|_| -EOPNOTSUPP)
}

pub(crate) fn priority(target: i32, new: Option<i32>) -> Result<i64, Pending> {
    let caller = tid()? as i32;
    let target = if target == 0 { caller } else { target };
    if !admitted() {
        if target != caller {
            return Err(Pending("prioridade fora da thread admitida"));
        }
        if new.is_some() {
            return Ok(-EACCES);
        }
        let nice =
            process::process_nice().map_err(|_| Pending("prioridade do worker indisponível"))?;
        return Ok(i64::from(20 - nice.clamp(-20, 19)));
    }
    let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(entry) = threads.attached.get_mut(&target) else {
        return Ok(-ESRCH);
    };
    let Some(nice) = new.map(|nice| nice.clamp(-20, 19)) else {
        return Ok(i64::from(20 - entry.scheduling.nice));
    };
    let importance = entry
        .scheduling
        .group
        .map_or(-nice, |group| group.policy(nice).importance);
    // SAFETY: the thread table owns this live pthread under its lock.
    match unsafe { thread_policy::set_importance(entry.key, importance) } {
        Ok(()) => {
            entry.scheduling.nice = nice;
            Ok(0)
        }
        Err(failure) => Ok(error(failure)),
    }
}

/// Private operation of the admitted framework JNI. Darwin's disk policy
/// setter addresses the calling thread, so a live peer cannot be mutated here.
pub(crate) fn set_group(target: i32, requested: i32) -> Result<i64, Pending> {
    if !admitted() {
        return Ok(-EACCES);
    }
    let caller = tid()? as i32;
    let target = if target == 0 { caller } else { target };
    let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(entry) = threads.attached.get_mut(&target) else {
        return Ok(-ESRCH);
    };
    if target != caller {
        return Ok(-EOPNOTSUPP);
    }
    let group = match requested {
        0 => Group::Background,
        1 => Group::Foreground,
        2 => Group::System,
        5 => Group::TopApp,
        -1 | 3 | 4 | 6 | 7 => return Ok(-EOPNOTSUPP),
        _ => return Ok(-EINVAL),
    };
    if let Err(failure) = thread_policy::set_current(group.policy(entry.scheduling.nice)) {
        return Ok(error(failure));
    }
    entry.scheduling.group = Some(group);
    Ok(0)
}

/// The Android profile joins a CPU cgroup and sets per-thread timer slack.
/// Check authority and target before reporting that this combination is unavailable.
pub(crate) fn set_cpuset(target: i32, requested: i32) -> Result<i64, Pending> {
    if !admitted() {
        return Ok(-EACCES);
    }
    if !(-1..=7).contains(&requested) {
        return Ok(-EINVAL);
    }
    let target = if target == 0 { tid()? as i32 } else { target };
    let threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    Ok(if threads.attached.contains_key(&target) {
        -EOPNOTSUPP
    } else {
        -ESRCH
    })
}
