"""AET-248. Interleave exit and subscription without racing the host scheduler."""
from pathlib import Path
from .cancel import poll_impl
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


def exercise(script):
    backend = (ROOT / "src/platforms/macos/process/watch.rs").read_text()
    policy = (ROOT / "src/core/app/activity/binder_policy.rs").read_text()
    stop = policy[policy.index("    pub(super) fn stop("):policy.index("    pub(super) fn finish(")]
    signal = backend[backend.index("fn terminate_child("):backend.index("/// Ends this process")]
    action = backend[backend.index("/// Arm NOTE_EXIT"):backend.index("fn watch_and_wait")]
    program = r"""
use std::{io, process::ExitStatus, time::Duration, os::unix::process::ExitStatusExt};
use std::sync::atomic::{AtomicUsize, AtomicBool, Ordering::Relaxed};
static CALLS: AtomicUsize = AtomicUsize::new(0);
static MISSING: AtomicBool = AtomicBool::new(false);
mod libc {
    use super::*;
    pub const SIGTERM: i32 = 15;
    pub const ESRCH: i32 = 3;
    pub unsafe fn kill(pid: i32, signal: i32) -> i32 {
        assert_eq!((pid, signal), (99, SIGTERM));
        CALLS.fetch_add(1, Relaxed);
        if MISSING.load(Relaxed) { -1 } else { 0 }
    }
}
#[derive(Default)]
struct Child {
    probes: usize,
    before: usize,
    opened: bool,
    armed: bool,
    prior: bool,
    on_arm: bool,
    wrong_signal: bool,
    timeout: bool,
}
impl Child {
    fn id(&self) -> u32 { assert!(self.armed); 99 }
    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.probes += 1;
        Ok((self.prior || (self.armed && self.on_arm)).then(|| ExitStatus::from_raw(15)))
    }
}
mod process {
    use super::*;
    fn watch_and_wait(
        child: &mut Child, timeout: Duration, _: [();0],
        _: impl FnMut(usize, &[u8]),
        registered: impl FnOnce(&mut Child) -> io::Result<()>
    ) -> io::Result<Option<ExitStatus>> {
        child.opened = true;
        if timeout.is_zero() { return child.try_wait(); }
        child.before = child.probes;
        assert_eq!(timeout, Duration::from_secs(12));
        child.armed = true;
        registered(child)?;
        Ok((!child.timeout).then(|| ExitStatus::from_raw(if child.wrong_signal {9} else {15})))
    }
""" + signal.replace("io::Error::last_os_error()", "io::Error::from_raw_os_error(libc::ESRCH)") + action + """
}
struct Running(Child);
""" + poll_impl() + r"""
impl Running {
""" + stop.replace("pub(super)", "pub(crate)") + """
}
fn main() {
""" + script + "\n}\n"
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / "stop.rs"
        source.write_text(program)
        binary = source.with_suffix("")
        subprocess.run(["rustc", "--edition=2024", "--cfg", "test", "--cfg", 'feature="keystore"',
                        source, "-o", binary], check=True)
        subprocess.run([binary], check=True, timeout=5)


class Stop(unittest.TestCase):
    def test_one_preflight(self):
        exercise(r"""
    let mut live = Running(Child::default());
    live.stop("service").unwrap();
    assert_eq!(live.0.before, 1, "preflight");
    assert_eq!(live.0.probes, 2, "check again after subscription");
    assert_eq!(CALLS.load(Relaxed), 1);
    for (wrong_signal, timeout, kind) in [
        (true, false, io::ErrorKind::Other), (false, true, io::ErrorKind::TimedOut)
    ] {
        let mut other = Running(Child { wrong_signal, timeout, ..Child::default() });
        assert_eq!(other.stop("service").unwrap_err().kind(), kind);
    }
    let mut done = Child {prior:true, ..Child::default()};
    let result = process::terminate_and_wait(&mut done, Duration::ZERO).unwrap().unwrap();
    assert_eq!(result.signal(), Some(15));
    assert!(!done.armed);
""")

    def test_unrelated_signal_is_not_an_ack(self):
        exercise(r"""
    for (prior, on_arm) in [(true, false), (false, true)] {
        let mut owner = Running(Child {prior, on_arm, ..Child::default()});
        let result = owner.stop("service");
        assert_eq!(CALLS.load(Relaxed), 0);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotConnected);
    }
    MISSING.store(true, Relaxed);
    let mut owner = Running(Child::default());
    assert_eq!(owner.stop("gone").unwrap_err().kind(), io::ErrorKind::NotConnected);
    assert_eq!(CALLS.load(Relaxed), 1);
    let mut other = Child {on_arm:true, ..Child::default()};
    let status = process::terminate_and_wait(&mut other, Duration::from_secs(12)).unwrap().unwrap();
    assert_eq!(status.signal(), Some(15));
""")

    def test_zero_deadline_never_arms(self):
        exercise(r"""
    let mut live = Child::default();
    assert!(process::terminate_and_wait(&mut live, Duration::ZERO).unwrap().is_none());
    assert!(!live.opened && !live.armed);
    assert_eq!(live.probes, 1);
    assert_eq!(CALLS.load(Relaxed), 0);
""")

    def test_one_return_code_per_reply(self):
        root = ROOT / "src/core/app/activity"
        files = ["binder_policy", "app_worker", "binder_domain/services",
                 "binder_domain/installer", "binder_domain/child_sample"]
        for name in files:
            text = (root / f"{name}.rs").read_text()
            if name == "app_worker":
                text += "".join(path.read_text() for path in (root / "processes").glob("*.rs"))
            with self.subTest(name=name):
                self.assertIn("reported_code(", text)
                self.assertEqual(text.count("-status.signal().unwrap_or(1)"), int(name == "binder_policy"))
        exercise(r"""
    for (raw, code) in [(0, 0), (17 << 8, 17), (15, -15), (9, -9)] {
        assert_eq!(Running::reported_code(ExitStatus::from_raw(raw)), code);
    }
""")
