"""Check the owner_trace wire fixture, never sample the machine running this test."""
from pathlib import Path
import unittest


class CycleContract(unittest.TestCase):
    def test_owner_cycle(self):
        from .gate_cycle import check

        wire = (Path(__file__).parent / "fixtures/health.jsonl").read_bytes()
        err = (b"health: callback 7 registered\nhealth: callback 8 registered\n"
               b"health: callback 7 died\nhealth: callback 8 died\n"
               b"health: callback 9 registered\nhealth: callback 9 unregistered\n")
        run = dict(mode="O3", pid=42, unit="uptime_ns", started=7, ended=13,
                   completed=1, lost=0, events=7, written=len(wire))
        check(run, wire, err, 0)
        # Clock ties are possible. Order is still the order of the owner.
        other = wire.replace(b'"pid":42', b'"pid":103').replace(
            b'"monotonic_ns":8,', b'"monotonic_ns":7,')
        check(dict(run, pid=103, written=len(other)), other, err, 0)
        for mode in ("R", "D"):
            off = dict(run, mode=mode, events=0, written=0)
            check(off, b"", err, 0)
            with self.assertRaises(ValueError):
                check(off, wire, err, 0)

        for key, value in dict(pid=43, mode="O2", lost=1, written=1, events=6,
                               unit="ticks", started=8, ended=12, completed=True).items():
            with self.subTest(field=key), self.assertRaises(ValueError):
                check(dict(run, **{key: value}), wire, err, 0)
        rows = wire.splitlines(keepends=True)
        for bad in (wire[:-1], wire + wire, b"".join(rows[:-1]), b"".join(rows[::-1]),
                    wire.replace(b'"generation":2', b'"generation":1'),
                    wire.replace(b'"monotonic_ns":9,', b'"monotonic_ns":7,'),
                    wire.replace(b'"pid":42', b'"pid":42,"pid":42', 1),
                    wire.replace(b'"pid":42', b'"pid":43', 1)):
            with self.assertRaises(ValueError):
                check(dict(run, written=len(bad)), bad, err, 0)
        for bad in (err[:-1], err.replace(b"7 died", b"8 died"), err + b"SIGABRT\n",
                    err + b"health: cannot let go of 9: failure\n",
                    err + b"health: qgk trace lost: error\n",
                    err + b"health: cannot tell 7: error\n"):
            with self.assertRaises(ValueError):
                check(run, wire, bad, 0)
        with self.assertRaises(ValueError):
            check(run, wire, err, -15)
