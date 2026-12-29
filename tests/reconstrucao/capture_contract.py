"""Synthetic native counters only. The clock and allocator of this process are never sampled."""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


def digest(data):
    return sha256(data).hexdigest()


def sample(t, value=0):
    return dict(monotonic_ns=t, sample_end_ns=t+1, pid=71, start_ticks=81,
                timebase=[2, 3], user_ticks=10+value, system_ticks=20+value,
                resident_bytes=100+value, footprint_bytes=200+value)


def allocation(start):
    return [dict(ev="meta", pid=71, t0_ns=start),
            dict(ev="exit", t_ns=start+1000, dropped_allocs=0, dropped_stacks=0,
                 total_alloc_count=36, total_alloc_bytes=288, live_bytes=96,
                 live_count=12, peak_live_bytes=240,
                 buckets=[dict(ac=3, ab=24, lc=1, lb=8, pb=20) for _ in range(12)])]


class CaptureContract(unittest.TestCase):
    def setUp(self):
        from . import bench_capture
        self.api = bench_capture
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.cfg = dict(operation="reactivate", population="fixture", process="worker",
                        variant="D", scope="profile", reference="compiled-out",
                        clock="uptime_ns", cache="cold", seed=1, blocks=30, iterations=5,
                        expected=digest(b"five"), fixture=digest(b"fixture"),
                        environment=digest(b"environment"), peak="footprint_sampled",
                        builds={lane: {arm: digest((arm+lane).encode()) for arm in ("R","D")}
                                for lane in ("timing","memory","allocations")})
        plan = "seed\tmode\tblock\torder\n"
        state = 1
        self.orders = []
        for i in range(30):
            state = (state*6364136223846793005 + 1442695040888963407) % (2**64)
            order = "XRRX" if state >= 2**63 else "RXXR"
            self.orders.append(order)
            plan += f"1\tD\t{i}\t{order}\n"
        self.raw_plan = plan.encode()
        self.prepare()

    def prepare(self):
        config = json.dumps(self.cfg).encode()
        (self.root/"config.json").write_bytes(config)
        (self.root/"plan.tsv").write_bytes(self.raw_plan)
        self.pin = digest(config + b"\0" + self.raw_plan)
        self.plan = self.api.load(self.root, self.pin)

    def run_data(self, lane, slot=0, block=0, n=1):
        arm = "R" if self.orders[block][slot] == "R" else "D"
        return dict(intent=self.pin, id=f"{n:032x}", block=block, slot=slot, lane=lane,
                    mode=arm, build=self.cfg["builds"][lane][arm], started=n*2000, ended=n*2000+1000,
                    unit="uptime_ns", clock=2, pid=71, start_ticks=81, completed=5,
                    result=digest(b"five"), events=0, written=0, lost=0)

    def marker(self, run, snapshots):
        output = BytesIO()
        self.api.emit(self.plan, run, snapshots, output)
        return output.getvalue()

    def rejected(self, run, snapshots):
        output = BytesIO()
        with self.assertRaises(ValueError):
            self.api.emit(self.plan, run, snapshots, output)
        self.assertFalse(output.getvalue())

    def test_preflight(self):
        audit = self.api.receipts
        base = self.cfg
        bad = [dict(base, **{field: value}) for field, value in (
            ("operation", ""), ("population", "mixed arm"), ("process", "../worker"),
            ("reference", "available-off"), ("clock", "ticks"), ("peak", "heap"),
            ("cache", "unknown"), ("scope", "mixed"), ("iterations", False))]
        for lane in base["builds"]:
            builds = dict(base["builds"])
            builds[lane] = dict(builds[lane], D=builds[lane]["R"])
            bad.append(dict(base, builds=builds))
        tables = {name: "a"*64 for name in ("plan", *audit.LANES)}
        for index, config in enumerate(bad):
            with self.subTest(index=index), audit.directory(self.root) as folder:
                self.cfg = config
                data = dict(version=1, config=config, tables=tables)
                manifest = self.root / "manifest.json"
                manifest.write_bytes(self.api.canonical(data))
                with self.assertRaises(ValueError):
                    audit.manifest(folder)
                # A stale manifest must not be the reason preflight refuses.
                manifest.unlink()
                with self.assertRaises(ValueError):
                    self.prepare()

    def test_timing(self):
        run = self.run_data("timing")
        pair = [sample(1999), sample(3000, 2)]
        self.assertTrue(self.marker(run, pair).endswith(b"\t2\n"))
        for key, bad in (("timebase", [2,0]), ("timebase", [1,3]), ("start_ticks", 82),
                         ("pid", 72), ("user_ticks", 9), ("system_ticks", False),
                         ("monotonic_ns", 2999), ("unavailable", "exited"), ("errno", 5)):
            self.rejected(run, [pair[0],dict(pair[1], **{key: bad})])
        for key,bad in (("clock",11), ("unit","ticks"), ("intent",digest(b"other")),
                        ("slot",1), ("block",True), ("mode","A"), ("build",digest(b"wrong")),
                        ("lost",1), ("result",digest(b"other")), ("completed",4)):
            self.rejected(dict(run, **{key:bad}),pair)

    def test_memory(self):
        run = self.run_data("memory")
        snapshots = [sample(2000),sample(2450, 9),sample(2999,1)]
        self.assertTrue(self.marker(run,snapshots).endswith(b"\t209\n"))
        for key,bad in (("pid",72), ("footprint_bytes",None), ("sample_end_ns",3000)):
            self.rejected(run,[snapshots[0],dict(snapshots[1], **{key:bad}),snapshots[2]])
        self.rejected(run,snapshots[1:])
        self.rejected(run,snapshots[:-1])
        self.cfg["peak"]="resident_sampled"
        self.prepare()
        self.assertTrue(self.marker(self.run_data("memory"), snapshots).endswith(b"\t109\n"))

    def test_allocations(self):
        run = self.run_data("allocations")
        first,last = allocation(2000)
        self.assertTrue(self.marker(run,[first,last]).endswith(b"\t36\t288\n"))
        for key,bad in (("dropped_allocs",1), ("dropped_stacks",1), ("total_alloc_count",12),
                        ("buckets",[]), ("ev","sample"), ("t_ns",3001)):
            self.rejected(run,[first,dict(last,**{key:bad})])
        self.rejected(run,[dict(first,pid=72),last])
        self.rejected(run,[dict(first,t0_ns=1999),last])
        self.rejected(run,[first,last,last])
        self.cfg["peak"]="rust_live"
        self.prepare()
        self.assertTrue(self.marker(self.run_data("memory"),[first,last]).endswith(b"\t240\n"))

    def test_seal(self):
        run = self.run_data("timing")
        pair = [sample(1999), sample(3000, 2)]
        command = [sys.executable, "-IB", self.api.__file__, "--emit", str(self.root),
                   "--intent", self.pin]
        record = json.dumps(dict(run=run, samples=pair)).encode()
        produced = subprocess.run(command, input=record, capture_output=True, cwd=self.root)
        self.assertEqual(produced.returncode, 0, produced.stderr)
        self.assertEqual(produced.stdout, self.marker(run, pair))
        altered = record.replace(b'"pid": 71', b'"pid": 72, "pid": 71')
        rejected = subprocess.run(command, input=altered, capture_output=True, cwd=self.root)
        self.assertEqual(rejected.returncode, 2)
        self.assertFalse(rejected.stdout)
        n=0
        for lane in ("timing","memory","allocations"):
            for block in range(30):
                for slot in range(4):
                    n+=1
                    run=self.run_data(lane,slot,block,n)
                    t=run["started"]
                    samples={"timing":[sample(t-1),sample(t+1000,2)],
                             "memory":[sample(t),sample(t+999)],
                             "allocations":allocation(t)}[lane]
                    for suffix,data in ((".out",self.marker(run,samples)),(".err",b""),(".exit",b"0\n")):
                        (self.root / (run["id"]+suffix)).write_bytes(data)
        def denied(pin=self.pin):
            with self.assertRaises((OSError,ValueError)):
                self.api.seal(self.root,pin)
            self.assertFalse((self.root/"manifest.json").exists())
        denied(digest(b"other"))
        log=self.root/(run["id"]+".out")
        original=log.read_bytes()
        log.unlink()
        denied()
        log.write_bytes(original+b"fatal error\n")
        denied()
        log.write_bytes(original.replace(b"\t36\t288\n", b"\t37\t288\n"))
        denied()
        # The first and last slots share the same arm. Generate an internally
        # valid marker for a second copy of slot zero.
        log.write_bytes(self.marker(dict(run,slot=0),samples))
        denied()
        log.write_bytes(original)
        with tempfile.TemporaryDirectory() as outside:
            alias=Path(outside)/"copy"
            alias.write_bytes(original)
            log.unlink()
            log.symlink_to(alias)
            denied()
            log.unlink()
        log.write_bytes(original)
        before={p.name:digest(p.read_bytes()) for p in self.root.iterdir()}
        report=self.api.seal(self.root,self.pin)
        self.assertEqual(report["blocks"],30)
        self.assertEqual(report["arms"]["R"]["cpu_ns"],120)
        self.assertEqual(report["arms"]["D"]["allocations"],2160)
        self.assertEqual(report["decision"],"not-evaluated")
        with self.assertRaises((ValueError,OSError)):
            self.api.seal(self.root,self.pin)
        self.assertEqual(before,{name:digest((self.root/name).read_bytes()) for name in before})
