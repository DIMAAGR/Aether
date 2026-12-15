"""Negative controls for the historical M05 identity log audit."""
from pathlib import Path
import tempfile
import unittest

from environment_identity import STAGES, observe


class IdentityTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.directory = Path(tmp.name)
        self.row = dict(run="offline", mode="window", gate="normal", exit="1",
                        events="7", clock_gap="0")
        self.lines = [f"12-15 01:02:03.{i:03d} 123 456 I {marker}\n"
                      for i, (_, marker) in enumerate(STAGES)]
        self.write("vold.stderr", "vold: prepareUserStorage internal CE user 0, layout verified\n")
        self.write("installer.stdout", "user 0 unlocked=true queries=2\n"
                   "PackageManager resolved dev.aether.activityprobe/.ProbeActivity uid=10009\n")

    def write(self, name, text):
        (self.directory / name).write_text(text)

    def audit(self):
        self.write("managed.stderr", "".join(self.lines))
        return observe(self.row, self.directory)

    def test_ambiguous_or_missing_transition(self):
        self.assertEqual(self.audit()["phase1000_to_unlocked_ms"], 6)
        for i in range(len(STAGES)):
            saved = self.lines[i]
            for bad in ("", saved * 2):
                self.lines[i] = bad
                with self.assertRaises(ValueError):
                    self.audit()
            self.lines[i] = saved

    def test_boot_and_state_are_insufficient(self):
        self.write("vold.stderr", "")
        with self.assertRaises(ValueError):
            self.audit()

    def test_control_fails_on_ce_preparation(self):
        self.lines = self.lines[:1]
        self.row.update(gate="locked", mode="observe-locked", events="0")
        self.write("installer.stdout", "no-home: user locked and component unavailable\n")
        with self.assertRaises(ValueError):
            self.audit()
        self.write("vold.stderr", "")
        self.assertEqual(self.audit()["locked_denial"], 1)

    def test_do_not_promote_failed_or_compare_discontinuous_clocks(self):
        self.row.update(gate="failed", clock_gap="1")
        self.assertEqual(self.audit()["gate"], "failed")
        self.assertEqual(self.audit()["ce_to_unlocked_ms"], "-")


if __name__ == "__main__":
    unittest.main()
