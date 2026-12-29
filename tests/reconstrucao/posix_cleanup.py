"""AET-248. Check SpawnedProc ownership at drop without signalling a real PID."""
import sys
import unittest

from .volume_roots import SOURCE, extract, run_harness


HUB = SOURCE.parents[3] / "platforms/macos/iosurface_hub/mod.rs"

PILOT = r"""
use std::{ffi::c_int, io, os::unix::process::ExitStatusExt, process::ExitStatus};

mod libc {
    use super::*;
    use std::{cell::RefCell, collections::VecDeque};

    #[allow(non_camel_case_types)]
    pub type pid_t = i32;
    pub const WNOHANG: c_int = 1;
    pub const SIGKILL: c_int = 9;
    pub const ESRCH: c_int = 3;
    pub const EINTR: c_int = 4;
    pub const ECHILD: c_int = 10;
    pub const EPERM: c_int = 1;
    pub const CHILD: pid_t = 42;

    unsafe extern "C" {
        fn __error() -> *mut c_int;
    }

    fn fail(code: c_int) -> c_int {
        // SAFETY: Darwin returns the calling thread's writable errno slot.
        // Only the extracted method reads it, immediately after this return.
        unsafe { *__error() = code; }
        -1
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Event { Probe, Kill, Wait }

    #[derive(Default)]
    struct Script {
        probes: VecDeque<c_int>,
        signal_error: c_int,
        events: Vec<Event>,
    }
    thread_local! { static SCRIPT: RefCell<Script> = RefCell::default(); }

    pub fn arrange(probes: &[c_int], signal_error: c_int) {
        SCRIPT.replace(Script { probes: probes.iter().copied().collect(), signal_error, events: Vec::new() });
    }

    pub fn events() -> Vec<Event> {
        SCRIPT.take().events
    }

    pub unsafe fn waitpid(pid: pid_t, status: *mut c_int, flags: c_int) -> pid_t {
        assert_eq!(pid, CHILD);
        let result = SCRIPT.with_borrow_mut(|s| match flags {
            WNOHANG => {
                s.events.push(Event::Probe);
                s.probes.pop_front().expect("unplanned WNOHANG")
            }
            0 => {
                s.events.push(Event::Wait);
                CHILD
            }
            _ => panic!("unexpected wait flags"),
        });
        if result < 0 { return fail(-result); }
        if result == CHILD {
            // SAFETY: the extracted wait functions pass a live local c_int.
            unsafe { *status = 0; }
        }
        result
    }

    pub unsafe fn kill(pid: pid_t, signal: c_int) -> c_int {
        assert_eq!((pid, signal), (CHILD, SIGKILL));
        let err = SCRIPT.with_borrow_mut(|s| {
            s.events.push(Event::Kill);
            s.signal_error
        });
        if err == 0 { 0 } else { fail(err) }
    }
}

/* CHILD */

#[test]
fn drop_requires_live_child() {
    use libc::{CHILD, ECHILD, EINTR, EPERM, Event::*};
    let mut failed = Vec::new();
    for (name, cached, probes, signal_error, wanted) in [
        ("lost", false, &[-ECHILD][..], 0, &[Probe][..]),
        ("interrupted-lost", false, &[-EINTR, -ECHILD], 0, &[Probe, Probe]),
        ("interrupted-live", false, &[-EINTR, 0], 0, &[Probe, Probe, Kill, Wait]),
        ("observed", false, &[CHILD], 0, &[Probe]),
        ("cached", true, &[], 0, &[]),
        ("live", false, &[0], 0, &[Probe, Kill, Wait]),
        ("refused", false, &[0], EPERM, &[Probe, Kill, Wait]),
    ] {
        libc::arrange(probes, signal_error);
        let child = SpawnedProc { pid: CHILD, status: cached.then(|| ExitStatus::from_raw(0)) };
        assert_eq!(child.id(), CHILD as u32);
        drop(child);
        let found = libc::events();
        eprintln!("{name}: {found:?}");
        if found != wanted { failed.push((name, found, wanted)); }
    }
    assert!(failed.is_empty(), "case, observed, expected: {failed:?}");
}
"""


class PosixCleanup(unittest.TestCase):
    def test_drop_requires_live_child(self):
        self.assertEqual(sys.platform, "darwin")
        # wait_success belongs to the event queue tests. Keep the real try_wait,
        # kill, wait and destructor intact across changes to that backend.
        source = HUB.read_text()
        child = extract(source, "pub(crate) struct SpawnedProc", "    pub(crate) fn wait_success")
        destructor = extract(source, "impl Drop for SpawnedProc {", "\n}\n")
        harness = PILOT.replace("/* CHILD */", child + "}\n" + destructor + "\n}\n")
        self.assertEqual(run_harness("drop_requires_live_child", harness), 0)
