"""AET-241. Check the crate-internal completion protocol and its consumers."""
import unittest

from .selecao import ROOT, pilot


class CompletionContract(unittest.TestCase):
    def test_guarantees(self):
        module = ROOT / "src/core/contracts/completion.rs"
        pilot(f'#[path="{module}"] mod completion;\n' + r"""
use completion::{MonitorResults, receive_once};
use std::{io::ErrorKind::*, sync::mpsc, time::Duration};

fn main() {
    let (sender, receiver) = mpsc::sync_channel::<usize>(0);
    assert_eq!(receive_once(receiver, Duration::ZERO, BrokenPipe).unwrap_err().kind(), TimedOut);
    assert!(sender.send(1).is_err());
    let mut results = MonitorResults::new(Err(PermissionDenied.into()));
    results.record("worker", Ok(Err(BrokenPipe.into())));
    assert_eq!(results.finish().unwrap_err().kind(), PermissionDenied);

    let mut results = MonitorResults::new(Ok(()));
    results.record("first", Ok(Err(NotFound.into())));
    results.record("second", Ok(Err(BrokenPipe.into())));
    assert_eq!(results.finish().unwrap_err().kind(), NotFound);

    let mut results = MonitorResults::new(Err(PermissionDenied.into()));
    results.record("first", Err(Box::new("private payload")));
    results.record("second", Err(Box::new("other payload")));
    let error = results.finish().unwrap_err();
    assert_eq!(error.kind(), Other);
    assert_eq!(error.to_string(), "first");
    MonitorResults::new(Ok(())).finish().unwrap();
}
""")

    def test_consumers(self):
        src = ROOT / "src"
        for name, files in {
            "receive_once": [
                "core/app/activity/visual_request/dispatch.rs",
                "core/app/activity/processes/companions.rs",
                "core/services/telemetry/session.rs",
                "subsystems/android/activity/authority/opening.rs",
            ],
            "MonitorResults": [
                "core/services/concurrency/mod.rs",
                "subsystems/android/binder/context_transport/mod.rs",
            ],
        }.items():
            for file in files:
                with self.subTest(file=file):
                    code = (src / file).read_text()
                    self.assertIn(f"crate::core::contracts::completion::{name}", code)
        self.assertFalse((src / "core/foundation/monitor_results.rs").exists())
        sync = (src / "core/foundation/synchronization.rs").read_text()
        self.assertNotIn("fn receive_once", sync)
        self.assertIn("struct LaunchSlot", sync)
