"""Offline regression controls for combined Calculator evidence."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import matriz_validacao as matrix


class Replay(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name) / "settings"
        self.path.mkdir()
        self.session = self.path / ("activity-" + "a" * 32)
        self.session.mkdir()
        self.digest = "b" * 64
        self.plan = {"regime": "quickcore"}
        self.write("exit.txt", "0\n")
        self.write("stdout.log", "evidência /tmp/old/" + self.session.name + "\n")
        self.write("argv.json", json.dumps(["/tmp/aether", "run", "org.fossify.math", "--regime",
                                           "quickcore", "-l", "--hold", "25"]))
        self.write("cli.pid", "42\n")
        self.write("version.stdout", "aether 0.10.4 (build 90)\n")
        self.write("version.stderr", "")
        self.write("version.exit", "0\n")
        self.write("binary.sha256", self.digest + "\n")
        self.write("script.sha256", hashlib.sha256(matrix.script_for("settings").read_bytes()).hexdigest())
        self.write("preview.stdout", "presented=1 time=2.5\nclose sent\nrevoked\n", self.session)
        self.write("regime.json", json.dumps(self.plan), self.session)
        self.write("activation.jsonl", '{"event":"activity.spawn","pid":51}\n', self.session)

    def write(self, name, value, folder=None):
        ((folder or self.path) / name).write_text(value)

    def replay(self):
        with patch.object(matrix, "verify") as nav, patch.object(matrix, "check_bench") as owner:
            name = matrix.check(self.path, 90, self.digest)
            nav.assert_called_once_with(self.session, "settings")
            owner.assert_called_once_with(self.session, self.plan, 42, 51, 90)
            self.assertEqual(name, self.session.name)

    def test_provenance_and_owner_are_checked_on_archived_evidence(self):
        self.replay()
        with patch.object(matrix, "verify"), patch.object(matrix, "check_bench", side_effect=ValueError("owner")):
            with self.assertRaisesRegex(ValueError, "owner"):
                matrix.check(self.path, 90, self.digest)

    def test_missing_provenance_blocks_and_inconsistent_digest_fails(self):
        self.write("version.stdout", "aether 0.10.4 (build 89)\n")
        with patch.object(matrix, "verify"):
            with self.assertRaisesRegex(ValueError, "recorded build"):
                matrix.check(self.path, 90, self.digest)
            (self.path / "cli.pid").unlink()
            with self.assertRaises(matrix.batch.Blocked):
                matrix.check(self.path, 90, self.digest)

    def test_fatal_in_archived_logs_is_not_masked_by_absent_launch_or_screen(self):
        self.write("activity.stderr", "JNI DETECTED ERROR\n", self.session)
        self.write("preview.stdout", "screen_locked=1\n", self.session)
        (self.path / "cli.pid").unlink()
        with self.assertRaisesRegex(ValueError, "JNI fatal"):
            matrix.check(self.path, 90, self.digest)

    def test_incomplete_revocation_fails_even_with_exit_zero(self):
        self.write("preview.stdout", "presented=1 time=2.5\nclose sent\n", self.session)
        with patch.object(matrix, "verify"):
            with self.assertRaisesRegex(ValueError, "revocation"):
                matrix.check(self.path, 90, self.digest)


if __name__ == "__main__":
    unittest.main()
