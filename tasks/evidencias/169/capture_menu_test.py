"""Offline validation of the two independently collected requests."""
import unittest

from capture_menu import ITEMS, verify


class Menu(unittest.TestCase):
    def test_selection_and_acknowledgement(self):
        for regime, target in [("quickcore", "quickcore_activity"), ("systemserver", "system_server")]:
            for name, (y, component) in ITEMS.items():
                serial = (1 << 61) + 1
                frame = serial + (1 << 62)
                menu_hash, destination_hash = "a" * 64, "b" * 64
                preview = ("script step=3 tap x=1022 y=80 frame=1 at_ms=10\n"
                           f"panel receipt={serial} alpha=1.0 time=15\n"
                           f"script step=6 snapshot=menu frame={frame} sha256={menu_hash} at_ms=18\n"
                           f"script step=7 tap x=660 y={y} frame={frame} at_ms=20\n"
                           f"script step=9 snapshot={name} frame=7 sha256={destination_hash} at_ms=30\n"
                           "script complete steps=10 at_ms=40\nrevoked\n")
                request = ("binder-capture dir=request sender=org.fossify.math "
                           f"target={target} interface=android.app.IActivityTaskManager code=1 ")
                reply = "binder-capture dir=reply status=0 objects=- hex=" + "00" * 8
                lines = [request + "id=1 hex=00", reply + " id=1",
                         request + "id=2 hex=" + component.encode("utf-16le").hex(), reply + " id=2"]
                verify(name, regime, preview, lines)
                for broken in (preview.replace("frame=7", "frame=1"),
                               preview.replace(f"frame={frame}", "frame=2"),
                               preview.replace("snapshot=" + name, "snapshot=foreign"),
                               preview.replace(destination_hash, menu_hash),
                               preview.replace(f"receipt={serial}", f"receipt={serial + 1}"),
                               preview.replace("revoked\n", "")):
                    with self.assertRaises(ValueError):
                        verify(name, regime, broken, lines)
                for bad in (lines[:-1], lines[:-1] + [lines[-1].replace("status=0", "status=1")],
                            lines[:2] + [lines[2].replace(target, "other"), lines[3]]):
                    with self.assertRaises(ValueError):
                        verify(name, regime, preview, bad)


if __name__ == "__main__":
    unittest.main()
