"""Only synthetic observations and private compile-only controls. Never invoke the worker."""
import json
from pathlib import Path
import tempfile
import tomllib
import unittest
from unittest.mock import patch


class HealthCaptureContract(unittest.TestCase):
    def _plan(self, variant):
        from . import health_capture as api
        from .bench_capture import canonical, digest
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            builds = dict(timing=digest(b"base"), memory=digest(b"base"),
                          allocations=digest(b"tracking"))
            cfg = api.configuration(builds, digest(b"fixture"), digest(b"host"),
                                    30, 1, variant=variant)
            state = 1
            schedule = "seed\tmode\tblock\torder\n"
            for i in range(30):
                state = (6364136223846793005 * state + 1442695040888963407) % 2**64
                order = "XRRX" if state >= 2**63 else "RXXR"
                schedule += f"1\t{variant}\t{i}\t{order}\n"
            raw = canonical(cfg)
            pin = digest(raw + b"\0" + schedule.encode())
            (root/"config.json").write_bytes(raw)
            (root/"plan.tsv").write_text(schedule)
            return api.preflight(root, pin, builds, cfg["fixture"], cfg["environment"])

    def test_modes(self):
        from . import health_capture as api
        plans = [self._plan(mode) for mode in ("O1", "O2", "O3")]
        self.assertEqual(len({p.pin for p in plans}), 3)
        for plan, variant in zip(plans, ("O1", "O2", "O3"), strict=True):
            self.assertEqual(plan.config["reference"], "available-off")
            self.assertEqual(plan.orders, plans[0].orders)
            for lane in ("timing", "memory", "allocations"):
                for block, order in enumerate(plan.orders):
                    for slot, arm in enumerate(order):
                        ticket = api.job(plan, lane, block, slot, "c"*32)
                        self.assertEqual(ticket["mode"], "R" if arm == "R" else variant)
                        self.assertEqual(ticket["build"], plans[0].config["builds"][lane]["R"])
        for bad in ("R", "D", "O0", "T", "o1"):
            with self.assertRaises(ValueError):
                self._plan(bad)

    def test_sink(self):
        from . import health_capture as api
        from .gate_cycle import CALLBACKS
        from .capture_contract import sample, allocation
        from .bench_capture import canonical
        rows = [json.loads(row) for row in
                (Path(__file__).parent/"fixtures/health.jsonl").read_bytes().splitlines()]
        def wire(offset):
            return b"".join(json.dumps(dict(r, pid=71, monotonic_ns=r["monotonic_ns"]+offset),
                                       separators=(",", ":")).encode()+b"\n" for r in rows)
        for mode in ("O1", "O2"):
            plan = self._plan(mode)
            ticket = api.job(plan, "allocations", 0, 1, "a"*32)
            first, last = allocation(2110)
            last["t_ns"] = 2890
            profile = b"".join(canonical(item)+b"\n" for item in (first, last))
            def finish(journal, stderr=CALLBACKS, **change):
                run = dict(ticket, pid=71, start_ticks=81, clock=1, completed=1,
                           result=plan.config["expected"], events=7, written=len(journal),
                           started=2100, ended=2900, lost=0, unit="uptime_ns")
                run.update(change)
                native = canonical(dict(run=run, samples=[sample(2099), sample(2900, 1)]))+b"\n"
                return api.complete(plan, ticket, pid=71, status=0, native=native,
                                    stderr=stderr, journal=journal, profile=profile)
            ok = b"" if mode == "O1" else wire(2200)
            self.assertIn(b"AETHER_COST_V1\t", finish(ok))
            for invalid in (dict(lost=1), dict(events=6), dict(events=8), dict(mode="O3"),
                            dict(stderr=CALLBACKS[:-1]), dict(written=len(ok)+1)):
                with self.assertRaises(ValueError):
                    finish(ok, **invalid)
            for bad in ([wire(2200)] if mode == "O1" else
                        [b"", ok[:-1], wire(2100), b"".join(reversed(ok.splitlines(True)))]):
                with self.assertRaises(ValueError):
                    finish(bad)
        worker = api.sources()["main.rs"].decode()
        before, _, window = worker.partition("let first = Sample::take()?;")
        window, _, after = window.partition("let last = Sample::take()?;")
        self.assertIn('open("health.jsonl")?', before)
        self.assertIn("io::Cursor::new", before)
        self.assertIn("states.get_mut", window)
        self.assertIn("memory.publish(event", window)
        self.assertIn("sink.publish(event", window)
        self.assertNotIn("write_all(", window)
        self.assertIn("assert_eq!(states", after)
        self.assertIn("write_all(", after)
        self.assertIn("drop(sink)", after)
        self.assertIn("descriptor_count()?, baseline", after)

    def test_assembly(self):
        from . import health_capture as api
        sources = api.sources()
        self.assertEqual(sources, api.sources())
        owner = sources["owner.rs"].decode()
        self.assertIn("fn acknowledge_late(", owner)
        self.assertIn("impl Drop for Notification", owner)
        self.assertIn("notify_cancel(self.token)", owner)
        self.assertIn("fn current_usage()", owner)
        self.assertIn("fn emit(", owner)
        self.assertNotIn("SAMPLES.set", owner)
        self.assertNotIn("WORK.with", owner)
        self.assertNotIn("com.apple.system.powersources", owner)
        self.assertNotIn("IOServiceMatching", owner)
        self.assertNotIn("fn main(", owner)
        deps = tomllib.loads(sources["Cargo.lock"].decode())["package"]
        locked = tomllib.loads((api.ROOT/"Cargo.lock").read_text())["package"]
        self.assertEqual({d["name"] for d in deps if "source" not in d}, {"health_capture"})
        for dep in deps:
            if "source" in dep:
                self.assertIn(dep, locked)
        self.assertEqual(api.fixture(sources), api.fixture(api.sources()))
        self.assertNotEqual(api.fixture(sources), api.fixture({**sources, "owner.rs": b""}))

    def test_replica(self):
        from . import health_capture as api
        from .capture_contract import sample, allocation
        from .gate_cycle import CALLBACKS
        from .bench_capture import canonical, digest
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            builds = {lane: digest(lane.encode()) for lane in ("timing","memory","allocations")}
            builds["memory"] = builds["timing"]
            origin = digest(b"owner")
            cfg = api.configuration(builds, origin, digest(b"host"), 30, 1)
            raw = canonical(cfg)
            schedule = "seed\tmode\tblock\torder\n"
            state = 1
            for i in range(30):
                state = (6364136223846793005 * state + 1442695040888963407) % 2**64
                order = "XRRX" if state >= 2**63 else "RXXR"
                schedule += f"1\tO3\t{i}\t{order}\n"
            pin = digest(raw+b"\0"+schedule.encode())
            (root/"config.json").write_bytes(raw)
            (root/"plan.tsv").write_text(schedule)
            plan = api.preflight(root, pin, builds, origin, cfg["environment"])
            with self.assertRaises(ValueError):
                api.preflight(root, pin, dict(builds, timing=digest(b"other")), origin, cfg["environment"])
            wire = (Path(__file__).parent/"fixtures/health.jsonl").read_bytes()
            events = [json.loads(row) for row in wire.splitlines()]
            for row in events:
                row["pid"] = 71
                row["monotonic_ns"] += 2200
            wire = b"".join(json.dumps(e,separators=(",",":")).encode()+b"\n" for e in events)
            for lane in builds:
                for slot, mode in enumerate(("R", "O3")):
                    journal = wire if slot else b""
                    job = api.job(plan, lane, 0, slot, "a"*32)
                    self.assertEqual(job["mode"], mode)
                    run = dict(job, pid=71, start_ticks=81, clock=1, completed=1,
                               result=cfg["expected"], events=7*slot, written=len(journal),
                               started=2100, ended=2900, lost=0, unit="uptime_ns")
                    samples = [sample(2099),sample(2900,1)]
                    if lane=="memory":
                        run.update(started=2099, ended=2901)
                    native = canonical(dict(run=run, samples=samples))+b"\n"
                    profile = None
                    if lane=="allocations":
                        first, last = allocation(2110)
                        last["t_ns"] = 2890
                        profile = b"".join(canonical(item)+b"\n" for item in (first,last))
                    def finish(**overrides):
                        args = dict(pid=71, status=0, native=native, stderr=CALLBACKS,
                                    journal=journal, profile=profile)
                        return api.complete(plan, job, **{**args, **overrides})
                    marker = finish()
                    self.assertEqual(marker.count(b"AETHER_COST_V1\t"),1)
                    if lane=="allocations":
                        unbound = b"".join(canonical(item)+b"\n" for item in allocation(2000))
                        with self.assertRaisesRegex(ValueError, "unbound allocator lifetime"):
                            finish(profile=unbound)
                    for bad in (dict(status=-15), dict(pid=72), dict(native=native+native),
                                dict(journal=wire+wire), dict(stderr=CALLBACKS+b"error\n"),
                                dict(profile=b"{}"), dict(native=native.replace(b'"id":"a',b'"id":"b'))):
                        with self.assertRaises(ValueError):
                            finish(**bad)

                    # Only a mock can reach this stage. No fixture executable
                    # is present and the directory contains inert bytes.
                    binary = root/"worker"
                    binary.write_bytes(b"allocations" if profile else b"timing")
                    work = root/(lane+mode)
                    with patch.object(api.subprocess, "Popen") as spawn:
                        def simulate(*args, cwd, stdout, stderr, **options):
                            stdout.write(native)
                            stderr.write(CALLBACKS)
                            (cwd/"health.jsonl").write_bytes(journal)
                            if profile:
                                (cwd/"allocator.jsonl").write_bytes(profile)
                            process = spawn.return_value
                            process.pid = 71
                            process.returncode = 0
                            process.wait.return_value = 0
                            return process
                        spawn.side_effect = simulate
                        self.assertEqual(api._slot(work, binary, plan, job), (marker, CALLBACKS))
                        self.assertEqual((work/"status").read_bytes(), b"0\n")
                        self.assertEqual((work/"pid").read_bytes(), b"71\n")
                        with self.assertRaises(FileExistsError):
                            api._slot(work, binary, plan, job)
                        binary.write_bytes(b"different")
                        with self.assertRaises(ValueError):
                            api._slot(root/("other"+lane+mode), binary, plan, job)
                        self.assertEqual(spawn.call_count,1)

    def test_build(self):
        from . import health_capture as api
        with tempfile.TemporaryDirectory() as tmp:
            hashes = api.build(Path(tmp).resolve())
            self.assertEqual(hashes["timing"], hashes["memory"])
            self.assertNotEqual(hashes["timing"], hashes["allocations"])
            self.assertFalse(list(Path(tmp).glob("target*")))
