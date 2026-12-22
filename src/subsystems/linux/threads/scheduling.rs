//! Experimental Android thread profiles, scoped to an admitted worker.
use super::{Attached, THREADS, tid};
use crate::platforms::{process, thread_policy};
use crate::subsystems::linux::{FILES, Pending, errno::EACCES};
use std::{cell::OnceCell, sync::Arc};
use thread_policy::{DiskPolicy, DiskRequest, LatencyPolicy, OwnClass, OwnQos, Policy};

thread_local! {
    static DISK: OnceCell<Arc<DiskRequest>> = const { OnceCell::new() };
}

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
    /// What the Android profiles ask through the timer slack of the thread.
    latency: Option<LatencyPolicy>,
}

#[derive(Clone, Copy)]
enum Group {
    Background,
    Foreground,
    System,
    TopApp,
}

impl Group {
    fn boost(self) -> i32 {
        match self {
            Self::Background => -6,
            Self::Foreground => 4,
            Self::System => 0,
            Self::TopApp => 8,
        }
    }

    fn disk(self) -> DiskPolicy {
        match self {
            Self::Background => DiskPolicy::Throttle,
            Self::Foreground | Self::TopApp => DiskPolicy::Standard,
            Self::System => DiskPolicy::Utility,
        }
    }

    fn latency(self) -> LatencyPolicy {
        match self {
            Self::Background => LatencyPolicy::Background,
            Self::Foreground | Self::System | Self::TopApp => LatencyPolicy::Interactive,
        }
    }
}

impl Scheduling {
    fn importance(self) -> i32 {
        self.group.map_or(0, Group::boost) - self.nice
    }

    fn join(&mut self, group: Group) {
        self.group = Some(group);
        self.latency = Some(group.latency());
    }

    fn policy(self) -> Policy {
        Policy {
            importance: self.importance(),
            io: self.group.map(Group::disk),
            latency: self.latency,
        }
    }
}

/// Where the calling thread finds the disk policy that another asked of it.
pub(super) fn disk_request() -> Arc<DiskRequest> {
    DISK.with(|disk| Arc::clone(disk.get_or_init(Arc::default)))
}

/// Take what another thread asked of this one. A guest reads and writes files
/// through syscalls, and this runs ahead of each one.
pub(in crate::subsystems::linux) fn settle() {
    DISK.with(|disk| {
        if disk.get().is_some_and(|disk| disk.take().is_err()) {
            eprintln!("thread policy: disk policy refused, discarding the worker");
            process::exit_worker(3);
        }
    });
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

/// The class request itself is never inherited. A child of an amplified
/// thread must start with an independent default host class.
pub(super) fn current() -> (Scheduling, bool) {
    let Ok(tid) = tid() else {
        return (Scheduling::default(), false);
    };
    THREADS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .attached
        .get(&(tid as i32))
        .map_or_else(
            || (Scheduling::default(), false),
            |entry| (entry.scheduling, entry.own_qos.is_some()),
        )
}

pub(super) fn inherit(state: Scheduling, independent_default: bool) -> Result<(), i64> {
    if independent_default {
        OwnQos::require_independent_default().map_err(error)?;
    }
    if state.group.is_some() || state.latency.is_some() {
        // SAFETY: the newly created thread owns its live pthread handle.
        return unsafe { thread_policy::set(process::thread_key(), state.policy()) }.map_err(error);
    }
    if state.nice == 0 {
        return Ok(());
    }
    // SAFETY: the newly created thread owns its live pthread handle.
    unsafe { process::thread_precedence(process::thread_key(), Some(-state.nice)) }
        .map(|_| ())
        .map_err(|_| -EOPNOTSUPP)
}

pub(super) fn retire(entry: &mut Attached) {
    if let Some((grant, _)) = entry.own_qos.take()
        && grant.revoke().is_err()
    {
        eprintln!("thread policy: own QoS retirement failed, discarding the worker");
        process::exit_worker(3);
    }
}

/// Scheduling class of a thread of this process (sched_getscheduler). The
/// calling thread reports its host class. Aether offers no
/// sched_setscheduler, so every other guest thread stays in SCHED_OTHER. A
/// thread of another process is not visible here, as in procfs.
pub(crate) fn policy(target: i32) -> Result<i64, Pending> {
    if target < 0 {
        return Ok(-EINVAL);
    }
    let caller = tid()? as i32;
    if target == 0 || target == caller {
        return Ok(
            match process::scheduling()
                .map_err(|_| Pending("classe de escalonamento indisponível"))?
            {
                process::Scheduling::Other => 0,
                process::Scheduling::Fifo => 1,
                process::Scheduling::RoundRobin => 2,
            },
        );
    }
    let threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    Ok(if threads.attached.contains_key(&target) {
        0
    } else {
        -ESRCH
    })
}

pub(crate) fn priority(target: i32, new: Option<i32>) -> Result<i64, Pending> {
    let caller = tid()? as i32;
    let target = if target == 0 { caller } else { target };
    let domain = FILES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .binder_domain();
    if !domain
        .as_ref()
        .is_some_and(|identity| identity.is_system_server())
    {
        let probe = domain
            .as_ref()
            .is_some_and(|identity| identity.is_activity_probe());
        if target != caller {
            if probe {
                return Ok(-EACCES);
            }
            return Err(Pending("prioridade fora da thread admitida"));
        }
        if !probe {
            let nice = process::process_nice()
                .map_err(|_| Pending("prioridade do worker indisponível"))?;
            return Ok(new.map_or(i64::from(20 - nice.clamp(-20, 19)), |_| -EACCES));
        }
        let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
        let Some(entry) = threads.attached.get_mut(&caller) else {
            return Ok(-ESRCH);
        };
        return Ok(own_priority(entry, new, caller).unwrap_or_else(|errno| errno));
    }
    let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(entry) = threads.attached.get_mut(&target) else {
        return Ok(-ESRCH);
    };
    let Some(nice) = new.map(|nice| nice.clamp(-20, 19)) else {
        return Ok(i64::from(20 - entry.scheduling.nice));
    };
    let importance = Scheduling {
        nice,
        ..entry.scheduling
    }
    .importance();
    // SAFETY: the thread table owns this live pthread under its lock.
    match unsafe { thread_policy::set_importance(entry.key, importance) } {
        Ok(()) => {
            entry.scheduling.nice = nice;
            Ok(0)
        }
        Err(failure) => Ok(error(failure)),
    }
}

/// Only the authenticated visual caller's live entry may reach this path.
/// r1 lets an app thread choose any nice value for itself (RLIMIT_NICE 40).
/// The host has fewer steps: the value is kept, and its sign picks a class.
/// The process nice and the Android group policy do not change. A host that
/// started the worker with a lower priority keeps it on top of the class. The
/// app does not see it, because r1 starts its threads at zero and never refuses.
fn own_priority(entry: &mut Attached, requested: Option<i32>, caller: i32) -> Result<i64, i64> {
    let Some(requested) = requested.map(|value| value.clamp(-20, 19)) else {
        return match &entry.own_qos {
            Some((grant, own)) => {
                grant.confirm().map_err(error)?;
                Ok(i64::from(20 - own))
            }
            None => Ok(20),
        };
    };
    if requested == 0
        && let Some((grant, _)) = &entry.own_qos
    {
        grant.revoke().map_err(error)?;
        entry.own_qos = None;
        eprintln!("scheduler: activity self QoS revoked tid={caller}");
    }
    if requested == 0 {
        return Ok(0);
    }
    let class = if requested < 0 {
        OwnClass::Raised
    } else {
        OwnClass::Lowered
    };
    if let Some((grant, own)) = &mut entry.own_qos {
        grant.change(class).map_err(error)?;
        *own = requested;
    } else {
        entry.own_qos = Some((OwnQos::acquire(class).map_err(error)?, requested));
    }
    eprintln!("scheduler: activity self QoS tid={caller} nice={requested}");
    Ok(0)
}

/// Private operation of the admitted framework JNI: the cpu and blkio groups
/// and the timer slack of a `SCHED_SP` profile.
pub(crate) fn set_group(target: i32, requested: i32) -> Result<i64, Pending> {
    if !admitted() {
        return Ok(-EACCES);
    }
    change(target, |state| {
        state.join(match requested {
            0 => Group::Background,
            1 | 3 | 4 => Group::Foreground,
            2 => Group::System,
            5 => Group::TopApp,
            -1 | 6 | 7 => return Err(-EOPNOTSUPP),
            _ => return Err(-EINVAL),
        });
        Ok(())
    })
}

/// Private operation of the admitted framework JNI: a `CPUSET_SP` profile.
/// Some of them also move the thread to a cpu and a blkio group. The cpuset
/// itself asks for nothing: like the ones of the reference Android, each one
/// spans every CPU of the host. Darwin has no public CPU mask to narrow it.
pub(crate) fn set_cpuset(target: i32, requested: i32) -> Result<i64, Pending> {
    if !admitted() {
        return Ok(-EACCES);
    }
    change(target, |state| {
        match requested {
            0 => state.join(Group::Background),
            1 | 3 | 4 => state.join(Group::Foreground),
            5 => state.join(Group::TopApp),
            -1 | 2 | 6 | 7 => state.latency = Some(LatencyPolicy::Interactive),
            _ => return Err(-EINVAL),
        }
        Ok(())
    })
}

/// Change the scheduling of a live thread of this worker.
fn change(
    target: i32,
    update: impl FnOnce(&mut Scheduling) -> Result<(), i64>,
) -> Result<i64, Pending> {
    let caller = tid()? as i32;
    let target = if target == 0 { caller } else { target };
    let mut threads = THREADS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(entry) = threads.attached.get_mut(&target) else {
        return Ok(-ESRCH);
    };
    Ok(match reschedule(entry, target == caller, update) {
        Ok(()) => 0,
        Err(errno) => errno,
    })
}

fn reschedule(
    entry: &mut Attached,
    own: bool,
    update: impl FnOnce(&mut Scheduling) -> Result<(), i64>,
) -> Result<(), i64> {
    let mut state = entry.scheduling;
    update(&mut state)?;
    let mut policy = state.policy();
    let disk = if own { None } else { policy.io.take() };
    // SAFETY: the thread table owns this live pthread under its lock, which
    // also serializes the updates.
    unsafe { thread_policy::set(entry.key, policy) }.map_err(error)?;
    match disk {
        Some(disk) => entry.disk.post(disk),
        // What the thread chose for itself is newer than what it was asked.
        None if own && policy.io.is_some() => entry.disk.cancel(),
        None => {}
    }
    entry.scheduling = state;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::subsystems::linux::threads;
    use std::sync::mpsc;

    fn join(target: i32, group: Group) {
        let caller = tid().unwrap() as i32;
        let mut threads = THREADS.lock().unwrap();
        let entry = threads.attached.get_mut(&target).unwrap();
        reschedule(entry, target == caller, |state| {
            state.join(group);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn scheduling_class_is_visible_for_threads_of_this_process_only() {
        crate::shared::testing::isolated(
            module_path!(),
            "scheduling_class_is_visible_for_threads_of_this_process_only",
            || {
                let (ready, peer) = mpsc::channel();
                let (done, finish) = mpsc::channel::<()>();
                std::thread::scope(|scope| {
                    let other = scope.spawn(move || {
                        threads::run(|| {
                            ready.send(tid().unwrap() as i32).unwrap();
                            finish.recv().unwrap();
                        })
                        .unwrap()
                    });
                    let target = peer.recv().unwrap();
                    threads::run(|| {
                        assert_eq!(policy(0).unwrap(), 0);
                        assert_eq!(policy(tid().unwrap() as i32).unwrap(), 0);
                        assert_eq!(policy(target).unwrap(), 0);
                        assert_eq!(policy(-1).unwrap(), -EINVAL);
                        assert_eq!(policy(i32::MAX).unwrap(), -ESRCH);
                    })
                    .unwrap();
                    done.send(()).unwrap();
                    other.join().unwrap();
                });
            },
        );
    }

    #[test]
    fn a_thread_takes_the_group_another_gave_it_before_its_next_call() {
        crate::shared::testing::isolated(
            module_path!(),
            "a_thread_takes_the_group_another_gave_it_before_its_next_call",
            || {
                let (ready, peer) = mpsc::channel();
                let (changed, resume) = mpsc::channel();
                std::thread::scope(|scope| {
                    let owner = scope.spawn(move || {
                        threads::run(|| {
                            ready.send(tid().unwrap() as i32).unwrap();
                            resume.recv().unwrap();
                            let before = thread_policy::disk();
                            settle();
                            let given = thread_policy::disk();
                            ready.send(0).unwrap();
                            resume.recv().unwrap();
                            // Its own choice comes after and wins.
                            join(tid().unwrap() as i32, Group::TopApp);
                            settle();
                            (before, given, thread_policy::disk(), current().0)
                        })
                        .unwrap()
                    });
                    let target = peer.recv().unwrap();
                    threads::run(|| {
                        join(target, Group::Background);
                        changed.send(()).unwrap();
                        peer.recv().unwrap();
                        join(target, Group::System);
                        changed.send(()).unwrap();
                    })
                    .unwrap();
                    let (before, given, own, state) = owner.join().unwrap();
                    assert_eq!(before, None);
                    assert_eq!(given, Some(DiskPolicy::Throttle));
                    assert_eq!(own, Some(DiskPolicy::Standard));
                    assert_eq!(state.importance(), Group::TopApp.boost());
                });
            },
        );
    }
}

#[cfg(test)]
mod priority_tests {
    use super::*;
    use crate::subsystems::linux::{BinderFixturePrincipal, admit_binder_context_fixture, threads};
    use std::{os::unix::net::UnixStream, sync::mpsc};

    #[test]
    fn priority_without_visual_admission_stays_denied() {
        crate::shared::testing::isolated(
            module_path!(),
            "priority_without_visual_admission_stays_denied",
            || {
                let deny = || {
                    threads::run(|| {
                        let before = process::process_nice().unwrap();
                        assert_eq!(priority(0, Some(-2)).unwrap(), -EACCES);
                        assert_eq!(priority(0, Some(0)).unwrap(), -EACCES);
                        assert_eq!(set_group(0, 5).unwrap(), -EACCES);
                        assert_eq!(set_cpuset(0, 5).unwrap(), -EACCES);
                        assert_eq!(
                            priority(0, None).unwrap(),
                            i64::from(20 - before.clamp(-20, 19))
                        );
                        assert_eq!(process::process_nice().unwrap(), before);
                    })
                    .unwrap()
                };
                deny();
                let (channel, _authority) = UnixStream::pair().unwrap();
                admit_binder_context_fixture(channel, BinderFixturePrincipal::Shell).unwrap();
                deny();
            },
        );
    }

    #[test]
    fn an_app_thread_picks_its_priority_in_a_worker_the_host_lowered() {
        crate::shared::testing::isolated(
            module_path!(),
            "an_app_thread_picks_its_priority_in_a_worker_the_host_lowered",
            || {
                let (channel, _authority) = UnixStream::pair().unwrap();
                admit_binder_context_fixture(channel, BinderFixturePrincipal::ActivityProbe)
                    .unwrap();
                // SAFETY: lowers only this isolated test process, by value.
                assert_eq!(unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 5) }, 0);
                std::thread::spawn(|| {
                    threads::run(|| {
                        assert_eq!(priority(0, None).unwrap(), 20);
                        for nice in [-2, 10, 0, -10] {
                            assert_eq!(priority(0, Some(nice)).unwrap(), 0);
                            assert_eq!(priority(0, None).unwrap(), i64::from(20 - nice));
                        }
                        assert_eq!(priority(i32::MAX, Some(0)).unwrap(), -EACCES);
                        assert_eq!(process::process_nice().unwrap(), 5);
                    })
                    .unwrap();
                })
                .join()
                .unwrap();
            },
        );
    }

    #[test]
    fn visual_own_priority_does_not_grant_a_child_or_peer() {
        crate::shared::testing::isolated(
            module_path!(),
            "visual_own_priority_does_not_grant_a_child_or_peer",
            || {
                let (channel, _authority) = UnixStream::pair().unwrap();
                admit_binder_context_fixture(channel, BinderFixturePrincipal::ActivityProbe)
                    .unwrap();
                std::thread::spawn(|| {
                    let nice = process::process_nice().unwrap();
                    assert_eq!(nice, 0);
                    threads::run(|| {
                        let parent = tid().unwrap() as i32;
                        assert_eq!(priority(0, Some(0)).unwrap(), 0);
                        assert_eq!(priority(parent, None).unwrap(), 20);
                        for (value, nice) in
                            [(10, 10), (i32::MAX, 19), (-3, -3), (i32::MIN, -20), (1, 1)]
                        {
                            assert_eq!(priority(0, Some(value)).unwrap(), 0);
                            assert_eq!(priority(0, None).unwrap(), i64::from(20 - nice));
                        }
                        assert_eq!(priority(0, Some(0)).unwrap(), 0);
                        OwnQos::require_independent_default().unwrap();
                        assert_eq!(priority(0, Some(-2)).unwrap(), 0);
                        assert_eq!(priority(parent, Some(-2)).unwrap(), 0);
                        assert_eq!(priority(0, None).unwrap(), 22);
                        let (inherited, independent) = current();
                        assert!(independent);
                        assert_eq!(inherited.nice, 0);
                        let (ready, peer) = mpsc::channel();
                        let (resume, start) = mpsc::channel();
                        let child_tid = threads::allocate_tid().unwrap();
                        let child = std::thread::spawn(move || {
                            {
                                let _attachment =
                                    threads::attach(child_tid, 0, None, inherited, independent)
                                        .unwrap();
                                assert_eq!(priority(0, None).unwrap(), 20);
                                assert_eq!(priority(parent, Some(0)).unwrap(), -EACCES);
                                assert_eq!(priority(parent, None).unwrap(), -EACCES);
                                ready.send(()).unwrap();
                                start.recv().unwrap();
                                assert_eq!(priority(0, Some(-2)).unwrap(), 0);
                                assert_eq!(priority(0, None).unwrap(), 22);
                                // Drop revokes this thread's request even without a
                                // guest call to restore the priority.
                            }
                            OwnQos::require_independent_default().unwrap();
                        });
                        peer.recv().unwrap();
                        assert_eq!(priority(child_tid, Some(-2)).unwrap(), -EACCES);
                        assert_eq!(priority(child_tid, Some(0)).unwrap(), -EACCES);
                        assert_eq!(priority(child_tid, None).unwrap(), -EACCES);
                        assert_eq!(set_group(0, 5).unwrap(), -EACCES);
                        assert_eq!(set_cpuset(child_tid, 5).unwrap(), -EACCES);
                        resume.send(()).unwrap();
                        child.join().unwrap();
                        assert_eq!(priority(child_tid, Some(-2)).unwrap(), -EACCES);
                        assert_eq!(priority(0, None).unwrap(), 22);
                        assert_eq!(priority(0, Some(0)).unwrap(), 0);
                        assert_eq!(priority(0, Some(0)).unwrap(), 0);
                        assert_eq!(priority(0, None).unwrap(), 20);
                        assert!(!current().1);
                        assert_eq!(process::process_nice().unwrap(), nice);
                    })
                    .unwrap();
                    OwnQos::require_independent_default().unwrap();
                })
                .join()
                .unwrap();
            },
        );
    }
}
