"""Admission checks for the SDK-built visual fixtures, without booting Android."""
import csv
import socket
import struct
from types import SimpleNamespace
from pathlib import Path
import runpy
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
LAB = ROOT / "target/differential/visual-probes/ref-m05-close4"
DOMAIN = runpy.run_path(str(HERE / "binder-domain.py"))
PINS = DOMAIN["VISUAL_FILES"]


class VisualIdentity(unittest.TestCase):
    def test_reference_packages(self):
        with (ROOT / "tasks/evidencias/069-referencia.tsv").open() as stream:
            entries = list(csv.DictReader(stream, delimiter="\t"))
        self.assertEqual(set(PINS.values()), {"hello.apk", "counter.apk", "input.apk", "layout.apk"})
        self.assertEqual(len(PINS), 4)
        for digest, name in PINS.items():
            with self.subTest(name=name):
                step = Path(name).stem
                self.assertEqual({r["apk_sha256"] for r in entries if r["step"].split("-")[0] == step}, {digest})
                self.assertEqual(DOMAIN["installed_package"]([LAB, digest]), "dev.aether.probes." + step)
                self.assertEqual(len(DOMAIN["verify_activity"](LAB, digest)), 64)

    def test_substitution_and_tampering(self):
        digest, = [key for key, value in PINS.items() if value == "hello.apk"]
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary)
            for payload in ((LAB / "counter.apk").read_bytes(), (LAB / "hello.apk").read_bytes() + b"x"):
                (path / "hello.apk").write_bytes(payload)
                with self.assertRaisesRegex(ValueError, "unexpected signed APK"):
                    DOMAIN["verify_activity"](path, digest)

    def test_preview_requires_producer_and_private_memory(self):
        for producer in (123, 124):
            with self.subTest(producer=producer), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                source = root / "ordinary"
                with source.open("wb") as output:
                    output.truncate(((1200 * 2667 * 4 + 16383) // 16384) * 16384)
                sender, receiver = socket.socketpair()
                with sender, receiver, source.open("rb") as file:
                    socket.send_fds(sender, [b"\x01"], [file.fileno()])
                    sender.sendall(struct.pack("<I", producer))
                    with self.assertRaisesRegex(RuntimeError, "invalid Hello frame grant"):
                        DOMAIN["preview_hello"](receiver, SimpleNamespace(pid=123), root, None)
                self.assertFalse((root / "preview.stdout").exists())

    def test_existing_headless_route(self):
        self.assertEqual(DOMAIN["installed_package"](None), "dev.aether.activityprobe")


if __name__ == "__main__":
    unittest.main()
