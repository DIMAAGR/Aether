import runpy
import struct
import unittest

from services_activity import (CLIENT, EXPECTED, PIN, PINS, QUERIES, ROOT, PACKAGE,
                               query_wire_contract, report, verify_query_wire)
from parcel_read_reference import string16


def transcript(pid):
    prefix = f"12-21 07:00:00.000 {pid} 2 I "
    rows = [prefix + "AetherActivityProbe: " + value for value in EXPECTED]
    rows[4:4] = [prefix + "AetherServicesProbe: " + value for value in QUERIES]
    return "\n".join(rows) + "\n"


class ServicesActivityTest(unittest.TestCase):
    def test_exact_fixture_only_in_lab(self):
        module = runpy.run_path(str(ROOT / "tools/android_session/session.py"))
        verify = module["verify_activity"]
        verify.__globals__["LAB"] = True
        self.assertEqual(verify(CLIENT, PIN), PINS["signer"])
        with self.assertRaises(ValueError):
            verify(CLIENT, "0" * 64)
        verify.__globals__["LAB"] = False
        with self.assertRaises(ValueError):
            verify(CLIENT, PIN)

    def test_own_five_query_groups_while_resumed(self):
        valid = transcript(7)
        self.assertEqual(report(valid, 7), QUERIES)
        lines = valid.splitlines()
        for wrong in (valid.replace("enabled=false", "enabled=true"), valid.replace("type=1", "type=2"),
                      valid.replace("defaultNoOp=false", "defaultNoOp=true"), valid.replace("I AetherServicesProbe", "E AetherServicesProbe"),
                      valid.replace(" 7 2 I AetherServicesProbe", " 8 2 I AetherServicesProbe"),
                      "\n".join(lines[:3] + lines[4:9] + lines[3:4] + lines[9:]),
                      valid + 'Exception in thread "test"\n', valid + valid):
            with self.assertRaises(ValueError):
                report(wrong, 7)


    def test_wire_pairs_require_exact_own_arguments_and_replies(self):
        lines = []
        for n, ((descriptor, code), (tail, reply)) in enumerate(query_wire_contract().items(), 1):
            header = struct.pack("<Ii", 0x80000000, -1) + b"TSYS" + string16(descriptor)
            lines.extend((f"binder-capture id={n} dir=request sender={PACKAGE} target=system_server "
                          f"interface={descriptor} code={code} objects=- hex={(header + tail).hex()}",
                          f"binder-capture id={n} dir=reply status=0 objects=- hex={reply.hex()}"))
        valid = "\n".join(lines)
        self.assertEqual(verify_query_wire(valid), 10)
        for wrong in (valid.replace(f"sender={PACKAGE}", "sender=other", 1),
                      valid.replace("target=system_server", "target=other", 1),
                      valid.replace("status=0", "status=1", 1),
                      valid.replace("objects=-", "objects=0", 1),
                      valid.replace(lines[0], lines[0] + "00000000"),
                      valid.replace(lines[1], lines[1][:-2]),
                      valid.replace(lines[1], lines[1] + "00"),
                      "\n".join(lines[:-1]), valid + "\n" + lines[1],
                      valid + "\n" + lines[0],
                      "\n".join(lines[2:4] + lines[:2] + lines[4:])):
            with self.assertRaises(ValueError):
                verify_query_wire(wrong)


if __name__ == "__main__":
    unittest.main()
