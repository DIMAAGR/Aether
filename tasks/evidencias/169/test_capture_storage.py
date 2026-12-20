"""Collector lifecycle with synthetic sessions, no window or Android runtime."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import capture_activity
import capture_click
import suite_store


class CaptureStorage(unittest.TestCase):
    def check_capture(self, module, argv, binder, preview, status, pinned):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            session = root / ("activity-" + "a" * 32)
            session.mkdir()
            (session / "activation.jsonl").write_text('{"event":"session.core.collected"}\n')
            (session / "authority.stderr").write_text(binder)
            (session / "preview.stdout").write_text(preview)

            def launch(command, *, stdout, **_):
                stdout.write(f"evidência {session}\n".encode())
                return subprocess.CompletedProcess(command, 0)

            with (patch.object(suite_store, "ROOT", root),
                  patch.object(module, "idle", return_value=120),
                  patch.object(sys, "argv", ["capture", *argv]),
                  patch.object(subprocess, "run", launch),
                  patch.object(suite_store, "collect", wraps=suite_store.collect) as collect):
                self.assertEqual(module.main(), status)
                run, = suite_store.runs(root)
                collect.assert_called_once_with(root, run)
                self.assertEqual(run.parent.name, "aet-169")
                self.assertTrue(suite_store.finished(run))
                self.assertEqual((run / ".keep").exists(), pinned)
                self.assertEqual(len(list(run.glob("*/activity-*"))), 1)

    def test_click_is_rotated(self):
        self.check_capture(capture_click, [], "", "drawable=1080x2400 tap x=1 script complete steps=4", 0, False)

    def test_only_complete_activity_reference_is_pinned(self):
        parcel = bytes(48) + "org.fossify.math.activities.MainActivity".encode("utf-16le")
        request = ("binder-capture id=1 dir=request sender=org.fossify.math target=system_server "
                   f"interface=android.app.IActivityTaskManager code=1 objects=0,24 hex={parcel.hex()}\n")
        reply = "binder-capture id=1 dir=reply status=0 objects=- hex=0000000000000000\n"
        self.check_capture(capture_activity, [], request, "", 1, False)
        self.check_capture(capture_activity, [], request + reply, "", 0, True)
