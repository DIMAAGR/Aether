"""Synthetic sanitized receipts. No APK, guest, logcat or network required."""
from pathlib import Path
import hashlib
import tempfile
import unittest

from tests.differential import netlink_trunc
from tests.differential.netlink_trunc import verify


def receipt(side, n):
    return (f"side={side}\napk={'a'*64}\n"
            f"local.size={n}\nlocal.from=0,{n},8,{n}\n"
            f"local.msg=0,32,{n},32,8,32,{n},32\n"
            f"local.prefix=1\nlocal.guards=1\nlocal.consume={n}\n"
            "local.advance=1\nlocal.end=done\n").encode("ascii")


class NetlinkCompare(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.ref, self.guest = [Path(tmp.name) / side for side in ("android", "aether")]
        self.ref.write_bytes(receipt("android", 80))
        self.guest.write_bytes(receipt("aether", 80))

    def test_different_sizes(self):
        self.guest.write_bytes(receipt("aether", 48))
        verify(self.ref, self.guest)

    def test_invalid_receipts(self):
        apk = self.ref.with_name("fixture.apk")
        apk.write_bytes(b"synthetic")
        body = self.ref.with_name("phase.txt")
        data = receipt("android", 80)
        body.write_bytes(data.split(b"\n", 2)[2])
        expected = data.replace(b"a"*64, hashlib.sha256(b"synthetic").hexdigest().encode())
        self.assertEqual(netlink_trunc.record("android", apk, body), expected)
        body.write_bytes(body.read_bytes()+b"local.end=done\n")
        with self.assertRaises(ValueError):
            netlink_trunc.record("android", apk, body)
        with self.assertRaises(ValueError):
            verify(self.ref, self.ref)
        with self.assertRaises(ValueError):
            verify(self.guest, self.ref)
        data = receipt("aether", 80)
        for bad in (data.replace(b"a"*64, b"b"*64), data[:-1], data+b"local.end=done\n",
                    data+b"fatal\n", data.replace(b"local.prefix", b"local.guards"),
                    data.replace(b"local.size=80", b"local.size=080"),
                    data.replace(b"local.size=80", b"local.size=80\nlocal.size=80"),
                    b"x"*2049, b"\xff", b"", data.replace(b"end=done", b"end=failed")):
            self.guest.write_bytes(bad)
            with self.assertRaises(ValueError):
                verify(self.ref, self.guest)

    def test_negative_controls(self):
        for before, after in (
            (b"from=0,80", b"from=0,0"), (b"8,80\n", b"8,8\n"),
            (b"0,32,80", b"0,0,80"), (b"8,32,80", b"8,32,8"),
            (b"prefix=1", b"prefix=0"), (b"guards=1", b"guards=0"),
            (b"consume=80", b"consume=8"), (b"advance=1", b"advance=0"),
            (b"local.size=80", b"local.blocked=13"), (b"80", b"0"),
            (b"80", b"16"), (b"80", b"17"), (b"80", b"9999999999")
        ):
            for side, path in (("android", self.ref), ("aether", self.guest)):
                data = receipt(side, 80)
                self.assertIn(before, data)
                path.write_bytes(data.replace(before, after))
            with self.assertRaises(ValueError, msg=str(before)):
                verify(self.ref, self.guest)
