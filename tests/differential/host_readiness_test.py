"""Darwin subgates in isolation. No APK, no sandbox exceptions."""
import os
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import time
import unittest

domain = runpy.run_path(str(Path(__file__).with_name("binder-domain.py")))
read = domain["inode_identity"]
wait = domain["await_line"]


class Readiness(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.path = Path(root.name) / "trace"
        self.path.touch()

    def writer(self, code):
        with self.path.open("ab") as out:
            child = subprocess.Popen([sys.executable, "-c", "import os,time;" + code], stdout=out)
        self.addCleanup(child.wait, 2)
        self.addCleanup(child.kill)
        return child

    def test_append_and_shared_wait(self):
        child = self.writer(r"time.sleep(.03);os.write(1,b're');time.sleep(.02);os.write(1,b'ady\n');time.sleep(1)")
        with ThreadPoolExecutor(2) as executor:
            first = executor.submit(wait, child, self.path, "ready", 1, True)
            with self.assertRaises(RuntimeError):
                wait(child, self.path, "absent", .01)
            first.result()
        self.assertIsNone(child.poll())

    def test_main_failure_precedes_marker(self):
        self.path.write_text('Exception in thread "main" failure\nD SystemServerTiming: Ready\n')
        with self.assertRaisesRegex(RuntimeError, "main terminated"):
            wait(self.writer("pass"), self.path, "D SystemServerTiming: Ready", 1, True)

    def test_substring_attachment_aborts_on_fatal_main_with_live_worker(self):
        child = self.writer(r"""os.write(1,b'Exception in thread "main" failure\n');time.sleep(3)""")
        with self.assertRaisesRegex(RuntimeError, "main terminated"):
            wait(child, self.path, "D SystemServerTiming: SetWindowManagerService", 1)
        self.assertIsNone(child.poll())

    def test_exit_drains_complete_lines_only(self):
        child = self.writer(r"os.write(1,b'ready later\nend\nready')")
        wait(child, self.path, "end", 1, True)
        with self.assertRaises(RuntimeError):
            wait(child, self.path, "ready", 1, True)

    def test_timeout_and_release(self):
        child = self.writer("time.sleep(5)")
        start = time.monotonic()
        count = len(os.listdir("/dev/fd"))
        for _ in range(8):
            with self.assertRaises(RuntimeError):
                wait(child, self.path, "absent", .01)
        self.assertEqual(len(os.listdir("/dev/fd")), count)
        self.assertLess(time.monotonic() - start, 2)

    def test_identity_exact_live_no_follow(self):
        with self.assertRaises(OSError):
            read(self.path)
        for value in ("1000 1000 644 label", "1000 1000 644 label ", "changed"):
            subprocess.run(["/usr/bin/xattr", "-w", "aether.android.inode", value, self.path], check=True)
            self.assertEqual(read(self.path), value.encode())
        link = self.path.with_name("alias")
        link.symlink_to(self.path)
        with self.assertRaises(OSError):
            read(link)
        with self.assertRaises(ValueError):
            read(str(self.path) + "\0suffix")


if __name__ == "__main__":
    unittest.main(verbosity=2)
