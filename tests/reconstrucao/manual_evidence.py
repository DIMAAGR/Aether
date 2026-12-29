"""Independent capture controls, with no Android, installation or benchmark."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parent
COMPARE = ROOT / "differential/parcel_info/compare.py"
MARKER = "AETHER_PIF5=ok 2130771968 2130771969 0 0 1073741824 1073741824 3\n"
INSTANCE = "56fbb0dd-fb4d-4b5b-9d5d-fc4032e815d5"


def captures(root):
    for side in ("android", "aether"):
        folder = root / side
        folder.mkdir()
        (folder / "status").write_text("0\n")
        (folder / "instance.id").write_text(INSTANCE if side == "android" else "app-0002")
        (folder / "apk.sha256").write_text("2" * 64)
        (folder / "probe.log").write_text(MARKER)
        (folder / "stderr.log").write_text("")


def invoke(cwd, *argv):
    return subprocess.run(argv, cwd=cwd, capture_output=True, text=True, timeout=10)


def compile_entry(directory, name):
    source = ROOT / (name + ".rs")
    if not source.is_file():
        raise AssertionError("no manual entry for " + name)
    binary = directory / name
    result = subprocess.run(["rustc", "--edition=2024", source, "-o", binary],
                            capture_output=True, text=True, timeout=60)
    if result.returncode:
        raise AssertionError(result.stderr)
    return binary


class ManualEvidence(unittest.TestCase):
    def test_independent(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            captures(root)

            def check(expected):
                result = invoke(root, sys.executable, "-I", "-B", COMPARE, root)
                self.assertEqual(result.returncode, expected, result.stdout + result.stderr)
                self.assertNotIn("Traceback", result.stderr)
                if expected:
                    self.assertIn("PIF5 FAILED", result.stderr)

            check(0)
            identity = root / "aether/instance.id"
            identity.write_text(INSTANCE)
            check(1)
            identity.write_text("app-0002")
            for source, destination in [("probe.log", "probe.log"), ("stderr.log", "stderr.log"),
                                        ("probe.log", "stderr.log")]:
                target = root / "aether" / destination
                old = target.read_bytes()
                target.unlink()
                target.hardlink_to(root / "android" / source)
                check(1)
                target.unlink()
                target.write_bytes(old)
            check(0)

    # Entries are compiled from an absolute source path and run away from the checkout.
    def test_differential(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            captures(root)
            binary = compile_entry(root, "differential")
            listing = invoke(root, binary, "--list")
            self.assertEqual((listing.returncode, listing.stdout), (0, "PIF5\n"))
            for args in ([], ["PIF5"], ["PIF5", root, "extra"], ["../legacy", root]):
                self.assertEqual(invoke(root, binary, *args).returncode, 2)
            good = invoke(root, binary, "PIF5", root)
            self.assertEqual((good.returncode, good.stdout), (0, "PIF5 matching observations\n"))
            (root / "aether/stderr.log").write_text("unexpected capability exit\n")
            bad = invoke(root, binary, "PIF5", root)
            self.assertEqual(bad.returncode, 1)
            self.assertIn("PIF5 FAILED", bad.stderr)

    def test_gate_schedule(self):
        from . import bench_capture

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            binary = compile_entry(root, "bench")
            seed = 2**64 - 1
            for bad in ("O0", "O4", "o1", "O3x", "R"):
                result = invoke(root, binary, "--plan", "30", bad, str(seed))
                self.assertEqual((result.returncode, result.stdout), (2, ""))
            for variant in ("O1", "O2", "O3"):
                result = invoke(root, binary, "--plan", "30", variant, str(seed))
                self.assertEqual(result.returncode, 0, result.stderr)
                schedule = result.stdout.encode()
                (root / "plan.tsv").write_bytes(schedule)
                cfg = dict(scope="gate", variant=variant, reference="available-off",
                           operation="cycle", process="owner", population="fixture",
                           cache="cold", seed=seed, blocks=30, iterations=1,
                           clock="uptime_ns", peak="rust_live", expected="a"*64,
                           environment="b"*64, fixture="c"*64,
                           builds={lane: {"R": "d"*64, variant: "d"*64}
                                   for lane in ("timing", "memory", "allocations")})
                raw = bench_capture.canonical(cfg)
                (root / "config.json").write_bytes(raw)
                pin = bench_capture.digest(raw + b"\0" + schedule)
                plan = bench_capture.load(root, pin)
                self.assertEqual(len(plan.orders), 30)
                self.assertEqual(set(plan.orders), {"RXXR", "XRRX"})

    def test_schedule(self):
        import json

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            binary = compile_entry(root, "bench")
            for args in ([], ["--plan", "0", "A", "42"], ["--plan", "30", "R", "42"],
                         ["--plan", "30", "P"], ["--plan", "100000000", "A", "1"]):
                self.assertEqual(invoke(root, binary, *args).returncode, 2)
            args = ["--plan", "30", "D", "42"]
            plan = invoke(root, binary, *args)
            self.assertEqual(plan.returncode, 0)
            self.assertEqual(plan.stdout, invoke(root, binary, *args).stdout)
            records = plan.stdout.splitlines()
            self.assertEqual(records[0], "seed\tmode\tblock\torder")
            self.assertEqual(len(records), 31)
            self.assertEqual({r.split("\t")[-1] for r in records[1:]}, {"RXXR", "XRRX"})
            manifest = root / "plan.tsv"
            manifest.write_text(plan.stdout)
            data = root / "measurements.tsv"
            rows = ["operation\tpopulation\tblock\tmode\titerations\telapsed\tclock\tcpu\tpeak\tallocations\tlost\tstarted"]
            for i, record in enumerate(records[1:]):
                seed, variant, block, order = record.split("\t")
                self.assertEqual((seed, variant, block), ("42", "D", str(i)))
                for mode in order.replace("X", variant):
                    rows.append(f"check\tfixture\t{i}\t{mode}\t1\t10000\t1\t300\t10\t2\t0\t{len(rows)*10000}")
            data.write_text("\n".join(rows) + "\n")
            command = [sys.executable, "-I", "-B", ROOT / "bench_report.py", data, "--plan", manifest]
            good = invoke(root, *command)
            self.assertEqual(good.returncode, 0, good.stderr)
            self.assertEqual(json.loads(good.stdout)["overhead"], "within")
            manifest.write_text(plan.stdout.replace("\tD\t", "\tA\t"))
            self.assertEqual(invoke(root, *command).returncode, 2)
            manifest.write_text(plan.stdout)
            data.write_text("\n".join(rows[:-1]) + "\n")
            self.assertEqual(invoke(root, *command).returncode, 2)
