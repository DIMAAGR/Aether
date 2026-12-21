import runpy
import struct
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from services_activity import (CLIENT, EXPECTED, PIN, PINS, QUERIES, DENIAL_QUERIES, ROOT, PACKAGE,
                               query_wire_contract, report, verify_query_wire, verify_clean_shutdown)
from parcel_read_reference import string16


def transcript(pid, queries=QUERIES):
    prefix = f"12-21 07:00:00.000 {pid} 2 I "
    rows = [prefix + "AetherActivityProbe: " + value for value in EXPECTED]
    rows[4:4] = [prefix + "AetherServicesProbe: " + value for value in queries]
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

    def test_denials_variant_requires_its_own_pin_and_exact_observations(self):
        variant = ROOT / "tests/fixtures/activity-probe-denials"
        pins = {name: digest for digest, name in map(str.split, (variant / "sha256.lock").read_text().splitlines())}
        client = CLIENT.with_name("aet169-denials-own-client")
        verify = runpy.run_path(str(ROOT / "tools/android_session/session.py"))["verify_activity"]
        verify.__globals__["LAB"] = True
        self.assertEqual(verify(client, pins["signed"]), pins["signer"])
        with self.assertRaises(ValueError):
            verify(client, PIN)
        with self.assertRaises(ValueError):
            verify(CLIENT, pins["signed"])
        verify.__globals__["LAB"] = False
        with self.assertRaises(ValueError):
            verify(client, pins["signed"])
        valid = transcript(7, DENIAL_QUERIES)
        self.assertEqual(report(valid, 7, DENIAL_QUERIES), DENIAL_QUERIES)
        for wrong in (valid.replace("appOp=3", "appOp=0", 1), valid.replace("denied=true", "denied=false", 1),
                      valid.replace("result=denied", "result=returned", 1), valid.replace("empty=true", "empty=false", 1),
                      valid + 'Exception in thread "fixture"\n'):
            with self.assertRaises(ValueError):
                report(wrong, 7, DENIAL_QUERIES)
        with self.assertRaises(ValueError):
            report(valid, 7)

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


    def test_clean_shutdown_requires_order_pid_and_unique_final_property(self):
        events = [dict(event=name, monotonic_ns=n, pid=7) for n, name in enumerate((
            "user.login.committed", "session.shutdown.requested", "session.drain.completed", "session.stop.requested"), 1)]
        value = b"shutdown,aether-session"
        valid = bytes(8) + struct.pack("<I", len(value) << 24) + value.ljust(92, b"\x00") + b"sys.powerctl\x00"
        with TemporaryDirectory() as directory:
            logs = Path(directory)
            area = logs / "session/dev/__properties__/u:object_r:powerctl_prop:s0"
            area.parent.mkdir(parents=True)
            area.write_bytes(valid)
            verify_clean_shutdown(logs, events)
            for wrong in (events[:-1], events + [events[1]], [events[0], events[2], events[1], events[3]],
                          [events[0], events[1], dict(events[2], pid=8), events[3]]):
                with self.assertRaises(ValueError):
                    verify_clean_shutdown(logs, wrong)
            for wrong in (bytes(128), valid + valid, valid[:8] + struct.pack("<I", (len(value)<<24) | 1) + valid[12:],
                          valid.replace(value, b"reboot,not-the-session")):
                area.write_bytes(wrong)
                with self.assertRaises(ValueError):
                    verify_clean_shutdown(logs, events)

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
