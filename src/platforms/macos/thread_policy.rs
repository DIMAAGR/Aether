//! Native scheduling policies for one admitted pthread.
use super::process;
use std::sync::atomic::{AtomicI32, Ordering};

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
    fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Policy {
    pub(crate) importance: i32,
    /// Absent keeps the policy the thread has.
    pub(crate) io: Option<DiskPolicy>,
    /// Absent keeps the policy the thread has.
    pub(crate) latency: Option<LatencyPolicy>,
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
    /// Darwin only shows and changes the one of the calling thread.
    io: Option<i32>,
    latency: i32,
    qos: u32,
    relative: i32,
}

const QOS_DEFAULT: u32 = 0x15; // sys/qos.h
const QOS_USER_INITIATED: u32 = 0x19;
const QOS_UTILITY: u32 = 0x11;

/// The class of a thread above or below the default. Both can be undone,
/// unlike a Mach precedence, which takes a pthread out of QoS for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnClass {
    Raised,
    Lowered,
}

/// A reversible request for the current pthread. The live guest thread
/// registry owns this value and releases it on that same pthread.
pub(crate) struct OwnQos {
    key: usize,
    original: Native,
    class: OwnClass,
}

impl OwnQos {
    pub(crate) fn acquire(class: OwnClass) -> Result<Self, Error> {
        let key = process::thread_key();
        let original = default_qos()?;
        let grant = Self {
            key,
            original,
            class,
        };
        request_qos(original, grant.requested())?;
        Ok(grant)
    }

    pub(crate) fn change(&mut self, class: OwnClass) -> Result<(), Error> {
        self.confirm()?;
        if class != self.class {
            let after = Self { class, ..*self }.requested();
            request_qos(self.requested(), after)?;
            self.class = class;
        }
        Ok(())
    }

    /// Check a child created while its parent held the request. The child
    /// must have its own default class before starting any guest code.
    pub(crate) fn require_independent_default() -> Result<(), Error> {
        default_qos().map(|_| ())
    }

    pub(crate) fn confirm(&self) -> Result<(), Error> {
        if self.key != process::thread_key() {
            return Err(Error::Denied);
        }
        // SAFETY: the stored handle has been checked against the caller.
        if unsafe { snapshot(self.key) }.is_ok_and(|state| state == self.requested()) {
            Ok(())
        } else {
            Err(Error::Rollback)
        }
    }

    pub(crate) fn revoke(&self) -> Result<(), Error> {
        self.confirm()?;
        request_qos(self.requested(), self.original)
    }

    fn requested(&self) -> Native {
        Native {
            qos: match self.class {
                OwnClass::Raised => QOS_USER_INITIATED,
                OwnClass::Lowered => QOS_UTILITY,
            },
            ..self.original
        }
    }
}

fn default_qos() -> Result<Native, Error> {
    // SAFETY: the current pthread is live throughout this call.
    let state = unsafe { snapshot(process::thread_key()) }?;
    if state.qos != QOS_DEFAULT || state.relative != 0 {
        return Err(Error::Denied);
    }
    Ok(state)
}

/// Compare the whole native record, including the policies this capability
/// does not modify. Restore the previous request if Darwin refuses or the
/// readback does not match. An incomplete restoration is fatal to the worker.
fn request_qos(before: Native, after: Native) -> Result<(), Error> {
    let key = process::thread_key();
    // SAFETY: the public pthread call only affects the calling pthread. All
    // arguments are passed by value, and class/relative come from the record.
    let status = unsafe { pthread_set_qos_class_self_np(after.qos, after.relative) };
    // SAFETY: this thread remains alive through the readback and rollback.
    let observed = unsafe { snapshot(key) };
    if status == 0 && observed.as_ref().is_ok_and(|state| *state == after) {
        return Ok(());
    }
    if !observed.is_ok_and(|state| state == before) {
        // SAFETY: only the caller's original class and relative priority are
        // restored. No Mach precedence, disk, latency or process operation.
        let restored = unsafe { pthread_set_qos_class_self_np(before.qos, before.relative) };
        // SAFETY: the calling pthread remains live during this final check.
        if restored != 0 || !unsafe { snapshot(key) }.is_ok_and(|state| state == before) {
            return Err(Error::Rollback);
        }
    }
    Err(match status {
        libc::EACCES | libc::EPERM => Error::Denied,
        _ => Error::Unavailable,
    })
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

/// # Safety
/// The caller must keep the pthread alive.
unsafe fn snapshot(key: usize) -> Result<Native, Error> {
    // SAFETY: the caller keeps the pthread and its borrowed Mach port alive.
    // Native output slots match the single-word latency flavor and the public
    // pthread ABI.
    unsafe {
        let importance = process::thread_precedence(key, None).map_err(|_| Error::Unavailable)?;
        let io = (key == process::thread_key())
            .then(|| io_result(getiopolicy_np(DISK, THREAD)))
            .transpose()?;
        let mut latency = 0;
        let mut count = 1;
        let mut defaults = 0;
        mach(libc::thread_policy_get(
            libc::pthread_mach_thread_np(key as libc::pthread_t),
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

/// # Safety
/// The caller must keep the pthread alive and serialize its policy updates.
unsafe fn apply(key: usize, before: Native, after: Native) -> Result<(), Error> {
    // SAFETY: the pthread and its borrowed port are live. The latency flavor
    // takes a single signed integer. No operation targets a process.
    unsafe {
        if let Some(io) = after.io
            && before.io != after.io
        {
            set_disk(io)?;
        }
        if before.latency != after.latency {
            let mut latency = after.latency;
            let port = libc::pthread_mach_thread_np(key as libc::pthread_t);
            mach(libc::thread_policy_set(port, LATENCY, &mut latency, 1))?;
        }
        if before.importance != after.importance || before.qos != after.qos {
            mach(
                process::thread_precedence(key, Some(after.importance))
                    .map_or_else(|status| status, |_| 0),
            )?;
        }
        (snapshot(key)? == after)
            .then_some(())
            .ok_or(Error::Unavailable)
    }
}

fn set_disk(native: i32) -> Result<(), Error> {
    // SAFETY: the call takes no pointers and addresses the calling thread.
    io_result(unsafe { setiopolicy_np(DISK, THREAD, native) }).map(|_| ())
}

/// The disk policy another thread asked of this one. Darwin only lets a thread
/// change its own, so the owner takes it before it next asks for any I/O.
#[derive(Default)]
pub(crate) struct DiskRequest(AtomicI32);

impl DiskRequest {
    pub(crate) fn post(&self, policy: DiskPolicy) {
        self.0.store(policy.native(), Ordering::Release);
    }

    pub(crate) fn cancel(&self) {
        self.0.store(0, Ordering::Release);
    }

    /// Only the owner may call this.
    #[inline]
    pub(crate) fn take(&self) -> Result<(), Error> {
        if self.0.load(Ordering::Relaxed) == 0 {
            return Ok(());
        }
        match self.0.swap(0, Ordering::Acquire) {
            0 => Ok(()),
            native => set_disk(native),
        }
    }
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
/// The disk policy of another thread has to go through [`DiskRequest`].
///
/// # Safety
/// The caller must keep the pthread alive and serialize its policy updates.
pub(crate) unsafe fn set(key: usize, policy: Policy) -> Result<(), Error> {
    // SAFETY: the caller keeps the pthread alive through every step.
    unsafe {
        let before = snapshot(key)?;
        if before.io.is_none() && policy.io.is_some() {
            return Err(Error::Unavailable);
        }
        let after = Native {
            importance: policy.importance,
            io: policy.io.map(DiskPolicy::native).or(before.io),
            latency: policy.latency.map_or(before.latency, LatencyPolicy::native),
            // Explicit Darwin policies supersede the requested pthread QoS class.
            qos: 0,
            relative: 0,
        };
        install(key, before, after)
    }
}

/// # Safety
/// The caller must keep the pthread alive and serialize its policy updates.
unsafe fn install(key: usize, before: Native, after: Native) -> Result<(), Error> {
    // SAFETY: the caller keeps the pthread alive through every step.
    unsafe {
        if let Err(error) = apply(key, before, after) {
            let current = snapshot(key).map_err(|_| Error::Rollback)?;
            // Explicit thread policies can permanently opt out of pthread QoS.
            // Refuse to continue with mismatched observed state if that happened.
            if current != before {
                apply(key, current, before).map_err(|_| Error::Rollback)?;
            }
            return Err(error);
        }
    }
    Ok(())
}

/// The disk policy Darwin reports for the calling thread.
#[cfg(test)]
pub(crate) fn disk() -> Option<DiskPolicy> {
    // SAFETY: the calling thread keeps its own pthread alive.
    let io = unsafe { snapshot(process::thread_key()) }.unwrap().io;
    [
        DiskPolicy::Standard,
        DiskPolicy::Throttle,
        DiskPolicy::Utility,
    ]
    .into_iter()
    .find(|policy| io == Some(policy.native()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_priority() -> i32 {
        // SAFETY: the calling thread keeps its own pthread alive.
        unsafe { base_priority_of(process::thread_key()) }
    }

    /// # Safety
    /// The caller must keep the pthread alive.
    unsafe fn base_priority_of(key: usize) -> i32 {
        // SAFETY: the caller keeps this pthread alive.
        unsafe { priorities(key).0 }
    }

    /// # Safety
    /// The caller must keep the pthread alive.
    unsafe fn priorities(key: usize) -> (i32, i32) {
        // SAFETY: this struct is all integer fields. The output array matches
        // THREAD_EXTENDED_INFO, and the borrowed port stays live.
        unsafe {
            let mut info: libc::thread_extended_info_data_t = std::mem::zeroed();
            let mut count = libc::THREAD_EXTENDED_INFO_COUNT;
            let status = libc::thread_info(
                libc::pthread_mach_thread_np(key as libc::pthread_t),
                libc::THREAD_EXTENDED_INFO as u32,
                (&mut info as *mut libc::thread_extended_info_data_t).cast(),
                &mut count,
            );
            assert_eq!(status, 0);
            (info.pth_priority, info.pth_curpri)
        }
    }

    const TOP: Policy = Policy {
        importance: 8,
        io: Some(DiskPolicy::Standard),
        latency: Some(LatencyPolicy::Interactive),
    };

    fn own() -> Native {
        // SAFETY: the calling thread keeps its own pthread alive.
        unsafe { snapshot(process::thread_key()) }.unwrap()
    }

    fn set_own(policy: Policy) {
        // SAFETY: the calling thread keeps its own pthread alive.
        unsafe { set(process::thread_key(), policy) }.unwrap();
    }

    /// Use a disposable pthread. Changing precedence can permanently
    /// opt the calling thread out of QoS, including a reusable test thread.
    fn round_trip(change: impl Fn(Option<Native>) + Send + 'static) -> (Native, Native, Native) {
        let peer = own();
        let nice = process::process_nice().unwrap();
        let (ready, observed) = std::sync::mpsc::channel();
        let (resume, wait) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let before = own();
            change(None);
            let applied = own();
            ready.send(()).unwrap();
            wait.recv().unwrap();
            change(Some(before));
            (before, applied, own())
        });
        observed.recv().unwrap();
        let during = (own(), process::process_nice().unwrap());
        resume.send(()).unwrap();
        let states = worker.join().unwrap();
        assert_eq!(during, (peer, nice));
        assert_eq!((own(), process::process_nice().unwrap()), (peer, nice));
        states
    }

    #[test]
    fn precedence_round_trip_observes_qos_and_preserves_peer() {
        let (before, applied, restored) = round_trip(|original| {
            let value = original.map_or(2, |s| s.importance);
            // SAFETY: only the live caller updates its own disposable pthread.
            unsafe { set_importance(process::thread_key(), value) }.unwrap();
        });
        eprintln!("precedence before={before:?} applied={applied:?} restored={restored:?}");
        assert_eq!(applied.importance, 2);
        assert_eq!(restored.importance, before.importance);
        for state in [applied, restored] {
            assert_eq!(state.io, before.io);
            assert_eq!(state.latency, before.latency);
        }
    }

    const USER_INITIATED: u32 = 0x19; // sys/qos.h

    fn request_self_qos(class: u32, relative: i32) {
        unsafe extern "C" {
            fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32;
        }
        // SAFETY: pthread/qos.h takes an unsigned class and signed offset,
        // both by value. Only this disposable pthread can be affected.
        let status = unsafe { pthread_set_qos_class_self_np(class, relative) };
        assert_eq!(status, 0);
    }

    #[test]
    fn self_qos_round_trip_on_a_fresh_thread() {
        let (before, applied, restored) = round_trip(|original| {
            let (class, relative) = original.map_or((USER_INITIATED, 0), |s| (s.qos, s.relative));
            request_self_qos(class, relative);
        });
        eprintln!("self qos before={before:?} applied={applied:?} restored={restored:?}");
        assert_eq!((applied.qos, applied.relative), (USER_INITIATED, 0));
        assert_eq!(restored, before);
    }

    #[test]
    fn own_qos_is_reversible_and_cannot_be_used_on_a_peer() {
        let witness = own();
        let nice = process::process_nice().unwrap();
        std::thread::spawn(move || {
            let before = own();
            assert_eq!((before.qos, before.relative), (QOS_DEFAULT, 0));
            let mut grant = OwnQos::acquire(OwnClass::Lowered).unwrap();
            assert_eq!(own().qos, QOS_UTILITY);
            grant.change(OwnClass::Raised).unwrap();
            assert_eq!(own(), grant.requested());
            assert!(matches!(
                OwnQos::acquire(OwnClass::Raised),
                Err(Error::Denied)
            ));
            std::thread::scope(|scope| {
                scope
                    .spawn(|| {
                        let peer = own();
                        assert_eq!(peer, before);
                        assert!(matches!(grant.confirm(), Err(Error::Denied)));
                        assert!(matches!(grant.revoke(), Err(Error::Denied)));
                        assert_eq!(own(), peer);
                    })
                    .join()
                    .unwrap();
            });
            grant.confirm().unwrap();
            grant.revoke().unwrap();
            assert_eq!(own(), before);
            assert_eq!(process::process_nice().unwrap(), nice);
        })
        .join()
        .unwrap();
        assert_eq!(own(), witness);
    }

    #[test]
    fn own_qos_restores_the_previous_request_on_readback_mismatch() {
        std::thread::spawn(|| {
            let before = own();
            // A different latency would contradict the unchanged-policy
            // invariant even when the requested class was installed.
            let impossible = Native {
                qos: QOS_USER_INITIATED,
                latency: before.latency ^ 1,
                ..before
            };
            assert!(matches!(
                request_qos(before, impossible),
                Err(Error::Unavailable)
            ));
            assert_eq!(own(), before);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn observe_child_policy_across_a_parent_qos_change() {
        // Mirror clone_bionic's Builder, without an attached guest or grants.
        // Reading the child on its own thread also observes its disk policy.
        let peer = own();
        let nice = process::process_nice().unwrap();
        std::thread::spawn(probe_child_policy).join().unwrap();
        assert_eq!((own(), process::process_nice().unwrap()), (peer, nice));
    }

    fn probe_child_policy() {
        // SAFETY: each participating thread only reads its own live port.
        let observe = || (own(), unsafe { priorities(process::thread_key()) });
        let before = observe();
        let control = std::thread::Builder::new()
            .spawn(observe)
            .unwrap()
            .join()
            .unwrap();
        assert_ne!(before.0.qos, 0);
        request_self_qos(USER_INITIATED, 0);
        let raised = observe();
        let (ready, wait) = std::sync::mpsc::channel();
        let (resume, restored) = std::sync::mpsc::channel();
        let child = std::thread::Builder::new()
            .spawn(move || {
                let inherited = observe();
                ready.send(inherited).unwrap();
                restored.recv().unwrap();
                let independent = observe();
                // Contrast inheritance with a new request from the child.
                // The parent has already withdrawn its own request.
                assert_ne!(independent.0.qos, 0);
                request_self_qos(USER_INITIATED, 0);
                ready.send(observe()).unwrap();
                restored.recv().unwrap();
                request_self_qos(independent.0.qos, independent.0.relative);
                (independent, observe())
            })
            .unwrap();
        let initial = wait.recv().unwrap();
        request_self_qos(before.0.qos, before.0.relative);
        let after = observe();
        resume.send(()).unwrap();
        let child_request = wait.recv().unwrap();
        let parent_during_child = observe();
        resume.send(()).unwrap();
        let (independent, final_child) = child.join().unwrap();
        eprintln!("parent={before:?}/{raised:?}/{after:?}/{parent_during_child:?}");
        eprintln!(
            "control={control:?} child={initial:?}/{independent:?}/{child_request:?}/{final_child:?}"
        );
        assert_eq!(independent.0, initial.0);
        assert_eq!(parent_during_child.0, before.0);
        assert_eq!(
            child_request.0,
            Native {
                qos: USER_INITIATED,
                relative: 0,
                ..independent.0
            }
        );
        assert_eq!(initial.0, control.0);
        assert_eq!(raised.0.qos, USER_INITIATED);
        assert_eq!(after.0, before.0);
        assert_eq!(initial.0, final_child.0);
    }

    #[test]
    fn native_policy_moves_cpu_io_and_latency_without_changing_a_peer() {
        let (ready, observed) = std::sync::mpsc::channel();
        let (check, requested) = std::sync::mpsc::channel();
        let peer = std::thread::spawn(move || {
            let before = own();
            ready.send(before).unwrap();
            requested.recv().unwrap();
            own()
        });
        let before_peer = observed.recv().unwrap();
        std::thread::spawn(move || {
            set_own(TOP);
            let top = base_priority();
            set_own(Policy {
                importance: 10,
                ..TOP
            });
            let raised = own();
            assert_eq!(raised.importance, 10);
            assert!(base_priority() >= top);
            set_own(Policy {
                importance: -6,
                io: Some(DiskPolicy::Throttle),
                latency: Some(LatencyPolicy::Background),
            });
            assert!(base_priority() <= top);
            let background = own();
            assert_eq!(background.importance, -6);
            assert_eq!(background.io, Some(DiskPolicy::Throttle.native()));
            assert_eq!(background.latency, LatencyPolicy::Background.native());
            set_own(TOP);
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
            set_own(TOP);
            let before = own();
            let invalid = Native {
                io: Some(DiskPolicy::Utility.native()),
                latency: -1,
                ..before
            };
            // SAFETY: the calling thread keeps its own pthread alive.
            let failed = unsafe { install(process::thread_key(), before, invalid) };
            assert!(matches!(failed, Err(Error::Unavailable)));
            assert_eq!(own(), before);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn a_thread_changes_another_and_leaves_the_disk_policy_to_it() {
        crate::shared::testing::isolated(
            module_path!(),
            "a_thread_changes_another_and_leaves_the_disk_policy_to_it",
            check_remote_policy,
        );
    }

    fn check_remote_policy() {
        let request = DiskRequest::default();
        let (ready, peer) = std::sync::mpsc::channel();
        let (changed, resume) = std::sync::mpsc::channel();
        let request = &request;
        // Drop the sender before joining the owner if an assertion panics.
        std::thread::scope(move |scope| {
            let owner = scope.spawn(move || {
                set_own(TOP);
                let before = own();
                let before_priority = base_priority();
                ready.send(process::thread_key()).unwrap();
                resume.recv().ok()?;
                let moved = own();
                let moved_priority = base_priority();
                // Taking twice changes nothing more, nor does a withdrawn request.
                request.take().unwrap();
                let taken = own();
                request.take().unwrap();
                assert_eq!(own(), taken);
                request.post(DiskPolicy::Utility);
                request.cancel();
                request.take().unwrap();
                assert_eq!(own(), taken);
                Some((before, moved, taken, before_priority, moved_priority))
            });
            let key = peer.recv().unwrap();
            let mine = own();
            let background = Policy {
                importance: -6,
                io: None,
                latency: Some(LatencyPolicy::Background),
            };
            // SAFETY: the owner waits for this thread.
            unsafe {
                assert!(matches!(
                    set(
                        key,
                        Policy {
                            io: Some(DiskPolicy::Throttle),
                            ..background
                        }
                    ),
                    Err(Error::Unavailable)
                ));
                set(key, background).unwrap();
            }
            request.post(DiskPolicy::Throttle);
            changed.send(()).unwrap();
            let (before, moved, taken, before_priority, moved_priority) =
                owner.join().unwrap().unwrap();
            assert!(
                moved_priority < before_priority,
                "expected a drop in base priority, got {before_priority} -> {moved_priority}"
            );
            let expected = Native {
                importance: -6,
                latency: LatencyPolicy::Background.native(),
                qos: 0,
                relative: 0,
                ..before
            };
            assert_eq!(moved, expected);
            assert_eq!(
                taken,
                Native {
                    io: Some(DiskPolicy::Throttle.native()),
                    ..expected
                }
            );
            assert_eq!(own(), mine);
        });
    }
}
