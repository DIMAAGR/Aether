"""Local synthetic campaigns only. No execution of the workload named by a receipt."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


def digest(data):
    return sha256(data).hexdigest()


def table(rows):
    return "".join("\t".join(map(str, row)) + "\n" for row in rows).encode()


class ReceiptContract(unittest.TestCase):
    def setUp(self):
        from . import bench_receipts
        self.audit = bench_receipts
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()

    def fixture(self, scope="profile", variant="D", reference="compiled-out"):
        lanes = {"timing": ["cpu_ns"], "memory": ["peak_bytes"],
                 "allocations": ["count", "requested_bytes"]}
        self.config = dict(scope=scope, variant=variant, reference=reference, seed=1, blocks=30, cache="cold",
                           operation="reactivate", population="cohort", clock="uptime_ns",
                           fixture=digest(b"inputs"), environment=digest(b"env"), iterations=12,
                           expected=digest(b"work"), process="owner", peak="rust_live",
                           builds={lane: {mode: digest((lane + mode).encode()) for mode in ("R", variant)}
                                   for lane in lanes})
        if reference != "compiled-out":
            for builds in self.config["builds"].values():
                builds[variant] = builds["R"]
        self.bind = digest(json.dumps(self.config, sort_keys=True, separators=(",", ":")).encode())
        schedule = [["seed", "mode", "block", "order"]]
        # Schedule for seed 1, evaluated independently of the reader.
        state = 1
        for i in range(30):
            state = (6364136223846793005 * state + 1442695040888963407) % (2**64)
            schedule.append([1, variant, i, "XRRX" if state >= 2**63 else "RXXR"])
        self.tables = {"plan": schedule}
        ordinal = 0
        for lane, fields in lanes.items():
            rows = [["id", "block", "slot", "mode", "build", "started", "elapsed", "clock",
                     "completed", "result", "lost", "events", "written", *fields, "stdout", "stderr"]]
            self.tables[lane] = rows
            for _, _, block, order in schedule[1:]:
                for slot, arm in enumerate(order):
                    ordinal += 1
                    mode = "R" if arm == "R" else variant
                    observed = mode not in ("R", "D")
                    metrics = {"timing": [500], "memory": [1024], "allocations": [9, 700]}[lane]
                    rows.append([f"{ordinal:032x}", block, slot, mode, self.config["builds"][lane][mode],
                                 ordinal * 2000, 1000 + int(arm == "X"), 1, 12, digest(b"work"),
                                 0, int(observed), 19 * int(observed), *metrics, "", ""])
                    self.receipt(lane, rows[-1])

    def receipt(self, lane, row, tail=b"", err=b""):
        marker = b"AETHER_COST_V1\t" + table([[self.bind, lane, *row[:-2]]])
        out = marker + tail
        for suffix, data in (("out", out), ("err", err), ("exit", b"0\n")):
            (self.root / (row[0] + "." + suffix)).write_bytes(data)
        row[-2:] = [digest(out), digest(err)]

    def seal(self):
        hashes = {}
        for name, rows in self.tables.items():
            data = table(rows)
            (self.root / (name + ".tsv")).write_bytes(data)
            hashes[name] = digest(data)
        manifest = dict(version=1, config=self.config, tables=hashes)
        (self.root / "manifest.json").write_text(json.dumps(manifest))

    def invalid(self):
        self.seal()
        with self.assertRaises(ValueError):
            self.audit.verify(self.root)

    def test_schedule(self):
        self.fixture()
        self.seal()
        result = self.audit.verify(self.root)
        self.assertEqual(result["blocks"], 30)
        self.assertEqual(result["ci"], (0.001, 0.001))
        self.assertEqual(result["arms"]["R"], dict(cpu_ns=30000, peak_bytes=1024, allocations=540,
                         requested_bytes=42000, events=0, written=0, operations=720))
        self.assertEqual(result["decision"], "not-evaluated")
        plan = self.tables["plan"]
        self.assertEqual(plan[1][-1], "RXXR")
        plan[1][-1] = "XRRX"
        for i, arm in enumerate("XRRX"):
            for lane in ("timing", "memory", "allocations"):
                row = self.tables[lane][i + 1]
                row[3] = "D" if arm == "X" else "R"
                row[4] = self.config["builds"][lane][row[3]]
                self.receipt(lane, row)
        self.invalid()
        self.fixture()
        row = self.tables["memory"][1]
        row[5] = self.tables["timing"][-1][5]
        self.receipt("memory", row)
        self.invalid()

    def test_replica(self):
        self.fixture()
        self.config["environment"] = digest(b"different environment")
        self.invalid()
        self.config["environment"] = digest(b"env")
        row = self.tables["allocations"][1]
        for key, bad in (("count", ""), ("build", self.tables["timing"][1][4]),
                         ("started", 2**64 - 1), ("clock", 1000)):
            i = self.tables["allocations"][0].index(key)
            old, row[i] = row[i], bad
            self.receipt("allocations", row)
            self.invalid()
            row[i] = old
        self.receipt("allocations", row)
        row[0] = self.tables["memory"][1][0]
        self.invalid()

    def test_parity(self):
        self.fixture("gate", "O3")
        row = self.tables["timing"][2]
        for i, bad in ((8, 11), (9, digest(b"other")), (10, 1), (11, 0)):
            old, row[i] = row[i], bad
            self.receipt("timing", row)
            self.invalid()
            row[i] = old
        for tail, err in ((b"JNI DETECTED ERROR\n", b""), (b"", b"capability unexpectedly closed\n"),
                          (b"AETHER_COST_V1\tbad\n", b"")):
            self.receipt("timing", row, tail, err)
            self.invalid()
        self.receipt("timing", row)
        (self.root / (row[0]+".exit")).write_bytes(b"1\n")
        self.invalid()

    def test_scope(self):
        self.fixture("gate", "O3", "full-off")
        self.seal()
        before = {f.name: digest(f.read_bytes()) for f in self.root.iterdir()}
        result = self.audit.verify(self.root)
        self.assertEqual(before, {f.name: digest(f.read_bytes()) for f in self.root.iterdir()})
        self.assertEqual(result["arms"]["O3"]["events"], 60)
        self.assertEqual(result["decision"], "not-evaluated")
        self.assertIsNone(result["limit"])
        self.config["reference"] = "compiled-out"
        self.invalid()
        self.config["reference"] = "full-off"
        self.config["variant"] = "A"
        self.invalid()
        self.config["variant"] = "O3"
        self.seal()
        manifest = self.root / "manifest.json"
        original = manifest.read_text()
        for field in ('"version":1', '"path":"../other"'):
            manifest.write_text("{" + field + "," + original[1:])
            with self.assertRaises(ValueError):
                self.audit.verify(self.root)
        manifest.write_text(original)
        row = self.tables["timing"][1]
        log = self.root / (row[0]+".out")
        alias = self.root / "alias"
        alias.hardlink_to(log)
        with self.assertRaises(ValueError):
            self.audit.verify(self.root)
        alias.unlink()
        log.rename(alias)
        log.symlink_to(alias)
        outcome = subprocess.run([sys.executable, "-IB", self.audit.__file__, str(self.root)],
                                 capture_output=True, cwd=self.root)
        self.assertEqual(outcome.returncode, 2)
        self.assertEqual(outcome.stdout, b"")
        self.assertIn(b"invalid receipt", outcome.stderr)
        log.unlink()
        alias.rename(log)
        row[0] = "../escape"
        self.invalid()
        self.fixture("gate", "D", "available-off")
        self.invalid()
