"""Synthetic receipts only. Never invoke the driver or Android from unittest."""
import hashlib
import tempfile
import unittest
from pathlib import Path

from .verify import SCRIPT, verify


class Reference(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.mac, self.android, self.remote = [Path(tmp.name) / side
                                                for side in ("mac", "android", "remote")]
        self.paths = self.mac, self.android, self.remote

    def receipts(self):
        data = SCRIPT.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        self.steps = {}
        output = []
        for line in data.decode().splitlines():
            if not line or line.startswith("#"):
                continue
            command, result = line.split(" # ")
            label, *args = command.split()
            self.assertLess(len(line.encode()), 255)
            self.assertLess(len(label), 16)
            self.assertLessEqual(len(args), 7)
            self.assertNotIn(label, self.steps)
            self.steps[label] = (args, result)
            output.append(f"memoria: {label} {result}\n")
        self.assertLessEqual(len(output), 64)
        body = "".join(output) + "retorno: 0\n"
        for directory, stdout in zip(self.paths, [
            f"sha256: {digest}\n{body}",
            f"página: 16384\n{body}filho 137: saída 0\n",
            f"{digest}  /data/local/tmp/aether-diff/ppoll_reference.txt\n",
        ]):
            directory.mkdir()
            (directory / "stdout.log").write_text(stdout)
            (directory / "stderr.log").write_text("")
            (directory / "exit.txt").write_text("0\n")

    def test_complete_pair(self):
        self.assertTrue(SCRIPT.is_file(), "missing linux-memory script")
        self.receipts()
        for i, (fd, mask, ready) in enumerate([
            ("@r", 1, 1), ("@r", 4, 0), ("-1", 1, 0),
            ("@r", 5, 1), ("@r", 0, 0), ("@file", 0x101, 0x101),
        ]):
            base = 128 + i*8
            self.assertEqual(self.steps[f"fd{i}"][0], ["grava32", f"@p+{base}", fd])
            self.assertEqual(self.steps[f"ev{i}"][0],
                             ["grava32", f"@p+{base+4}", f"0xffff{mask:04x}"])
            for offset, suffix, value in [(6, "lo", ready & 255), (7, "hi", ready >> 8)]:
                self.assertEqual(self.steps[f"r{i}{suffix}"],
                                 (["le", f"@p+{base+offset}"], f"le {value}"))
        self.assertEqual(self.steps["ready"], (["chamada", "73", "@p+128", "6", "@p+64", "0", "8"],
                                                "chamada 3"))
        self.assertEqual(self.steps["badtime"][1], "chamada erro 22")
        self.assertEqual(self.steps["badptr"][1], "chamada erro 14")
        self.assertEqual(self.steps["closed"][1], "chamada 4")
        verify(*self.paths)

    def refuse(self, paths, name, old, new):
        originals = {}
        for directory in paths:
            path = directory / name
            originals[path] = path.read_text()
            self.assertIn(old, originals[path])
            path.write_text(originals[path].replace(old, new, 1))
        with self.assertRaises(ValueError):
            verify(*self.paths)
        for path, data in originals.items():
            path.write_text(data)

    def test_wrong_position(self):
        self.receipts()
        for old, new in [("r1lo le 0", "r1lo le 1"), ("r3lo le 1", "r3lo le 0"),
                         ("r5hi le 1", "r5hi le 0"), ("ready chamada 3", "ready chamada 2"),
                         ("badptr chamada erro 14", "badptr chamada erro 22"),
                         ("closed chamada 4", "closed chamada erro 9")]:
            self.refuse([self.mac, self.android], "stdout.log", old, new)
        self.refuse([self.android], "stdout.log", "r0lo le 1", "r0lo le 0")

    def test_bad_receipts(self):
        self.receipts()
        for path in self.paths:
            self.refuse([path], "exit.txt", "0", "1")
            self.refuse([path], "stderr.log", "", "SIGABRT\n")
        digest = hashlib.sha256(SCRIPT.read_bytes()).hexdigest()
        for path in [self.mac, self.remote]:
            self.refuse([path], "stdout.log", digest, "a"*64)
        self.refuse([self.android], "stdout.log", "saída 0", "saída 1")
        self.refuse([self.android], "stdout.log", "filho 137: saída 0\n", "")
        self.refuse([self.mac], "stdout.log", "retorno: 0\n", "")
