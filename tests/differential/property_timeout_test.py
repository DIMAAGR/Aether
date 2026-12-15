"""Check delivery time independently of the supervisor joining the reader."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import runpy
import socket
import tempfile
import time
import unittest

verify = runpy.run_path(str(Path(__file__).with_name("binder-domain.py")))["verify_property_timeout"]


class PropertyTimeout(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.logs = Path(scratch.name)
        self.reader, self.writer = socket.socketpair()
        self.client = socket.socket()
        for channel in (self.reader, self.writer, self.client):
            self.addCleanup(channel.close)

    def test_completed_before_late_join(self):
        with ThreadPoolExecutor(max_workers=1) as pool:
            deadline = time.monotonic() + 0.5
            future = pool.submit(verify, self.reader, self.client, deadline, self.logs)
            self.writer.sendall(b"\x08\0\0\0")
            self.writer.close()
            # This is the same worker that will later supervise launch.
            self.assertEqual(pool.submit(self.reader.fileno).result(1), -1)
            time.sleep(max(0, deadline - time.monotonic()))
            future.result()
        self.assertEqual(self.client.fileno(), -1)

    def test_missing_eof(self):
        self.writer.sendall(b"\x08\0\0\0")
        with self.assertRaises(TimeoutError):
            verify(self.reader, self.client, time.monotonic() + 0.1, self.logs)
        self.assertEqual(self.reader.fileno(), -1)
        self.assertEqual(self.client.fileno(), -1)

    def test_wrong_status(self):
        self.writer.sendall(bytes(4))
        with self.assertRaises(RuntimeError):
            verify(self.reader, self.client, time.monotonic() + 1, self.logs)

    def test_trailing_data(self):
        self.writer.sendall(b"\x08\0\0\0x")
        with self.assertRaises(RuntimeError):
            verify(self.reader, self.client, time.monotonic() + 1, self.logs)


if __name__ == "__main__":
    unittest.main()
