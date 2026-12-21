"""Own variant fixture and lifecycle report controls, no Android process."""
import re
import runpy
from pathlib import Path
import struct
import tempfile
import unittest

from appsearch_activity import CLIENT, EXPECTED, PIN, ROOT, URI_BUCKET, icing_crc, report, uri_bucket_state


def transcript(pid, phase):
    prefix = f"12-21 00:00:00.000  {pid}  10 I "
    rows = [prefix + "AetherActivityProbe: " + entry for entry in EXPECTED]
    rows.insert(4, prefix + "AetherAppSearchProbe: "
                + f"phase={phase} schema=1 documents={int(phase < 2)} hits={int(phase < 2)}"
                + f" usage={int(phase == 0)} removed={int(phase == 1)}")
    return "\n".join(rows) + "\n"


class OwnAppSearchTest(unittest.TestCase):
    def test_uri_bucket_integrity_without_changing_contents(self):
        with tempfile.TemporaryDirectory() as directory:
            store = Path(directory)
            bucket = store / URI_BUCKET
            self.assertEqual(uri_bucket_state(store), {"state": "absent"})
            bucket.parent.mkdir(parents=True)
            data = struct.pack("<ii", -1, -1)
            fields = struct.pack("<IiiI", 0x8bbbe237, 4, 2, icing_crc(data))
            valid = fields + struct.pack("<II", icing_crc(fields), 0) + data
            bucket.write_bytes(valid)
            self.assertEqual(uri_bucket_state(store)["state"], "valid")
            changed = valid[:-1] + b"\x00"
            bucket.write_bytes(changed)
            state = uri_bucket_state(store)
            self.assertEqual((state["state"], state["header_crc"], state["vector_crc"]), ("invalid", True, False))
            self.assertEqual(bucket.read_bytes(), changed)
            bucket.write_bytes(valid[:16] + b"\x00" * 4 + valid[20:])
            self.assertFalse(uri_bucket_state(store)["header_crc"])
            bucket.write_bytes(valid[:-1])
            self.assertEqual(uri_bucket_state(store)["state"], "invalid")
            bucket.unlink()
            other = store / "other"
            other.write_bytes(valid)
            bucket.symlink_to(other)
            with self.assertRaises(ValueError):
                uri_bucket_state(store)

    def test_exact_own_variant_only_in_lab(self):
        script = ROOT / "tools/android_session/session.py"
        lab = runpy.run_path(str(script))["verify_activity"]
        hosted = runpy.run_path(str(script), init_globals={"HOSTED": ("worker", "window")})["verify_activity"]
        self.assertTrue(re.fullmatch("[a-f0-9]{64}", lab(CLIENT, PIN)))
        with self.assertRaises(ValueError):
            hosted(CLIENT, PIN)
        with self.assertRaises(ValueError):
            lab(CLIENT, "0" * 64)
        self.assertTrue(re.fullmatch("[a-f0-9]{64}", lab(
            ROOT / "target/differential/activity-installer-qgk-030",
            "6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826")))

    def test_result_while_resumed(self):
        for phase in range(3):
            report(transcript(31, phase), 31, phase)
        valid = transcript(31, 1)
        lines = valid.splitlines()
        late = lines.pop(4)
        for bad in (valid.replace("phase=1", "phase=0"), valid.replace("documents=1", "documents=0"),
                    valid.replace("AetherAppSearchProbe:", "DifferentTag:"),
                    "\n".join(lines + [late]) + "\n", valid + valid,
                    valid + 'Exception in thread "test"\n'):
            with self.assertRaises(ValueError):
                report(bad, 31, 1)
        with self.assertRaises(ValueError):
            report(valid, 32, 1)


if __name__ == "__main__":
    unittest.main()
