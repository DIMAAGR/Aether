"""Temporary synthetic files only. No real worker, process counters or load."""
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from . import bench_capture as capture, health_capture as health
from .capture_contract import sample, allocation
from .gate_cycle import CALLBACKS


class HealthAuditContract(unittest.TestCase):
    def setUp(self):
        from . import health_audit
        self.audit = health_audit
        self._prepare()

    def _prepare(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.series = self.root/"series"
        self.project = self.root/"project"
        self.raw = self.root/"raw"
        self.series.mkdir(0o700)
        self.project.mkdir(0o700)
        tree = health.sources()
        for name, source in tree.items():
            path = self.project/name
            path.parent.mkdir(0o700, exist_ok=True)
            path.write_bytes(source)
        builds = {}
        for lane in ("timing", "allocations"):
            (self.project/lane).write_bytes(lane.encode())
            builds[lane] = capture.digest(lane.encode())
        builds["memory"] = builds["timing"]
        self.host = capture.digest(b"fictitious host")
        self._configure(builds, health.fixture(tree), "O2")

    def _configure(self, builds, origin, mode):
        cfg = health.configuration(builds, origin, self.host, 30, 1, variant=mode)
        rows = ["seed\tmode\tblock\torder\n"]
        state = 1
        for i in range(30):
            state = (6364136223846793005 * state + 1442695040888963407) % 2**64
            rows.append(f"1\t{mode}\t{i}\t{'XRRX' if state >= 2**63 else 'RXXR'}\n")
        schedule = "".join(rows).encode()
        data = capture.canonical(cfg)
        self.pin = capture.digest(data + b"\0" + schedule)
        (self.series/"config.json").write_bytes(data)
        (self.series/"plan.tsv").write_bytes(schedule)
        self.plan = capture.load(self.series, self.pin)

    def test_capacity(self):
        estimate = self.audit.estimate(self.plan, 4096)
        self.assertEqual((estimate.files, estimate.directories), (3006, 361))
        self.assertEqual(estimate.logical, 529601752)
        self.assertEqual(estimate.required, estimate.logical + 3006*4095 + 361*4096)
        with patch.object(self.audit.os, "fstatvfs") as space:
            fs = space.return_value
            fs.f_frsize = 4096
            fs.f_bavail = (estimate.required // 4096) + 1
            margin = fs.f_bavail * 4096 - estimate.required
            check = self.audit.preflight
            self.assertEqual(check(self.root, self.pin, self.host, reserve=margin), estimate)
            for invalid in (margin + 1, -1, True):
                with self.assertRaises(ValueError):
                    check(self.root, self.pin, self.host, reserve=invalid)
            cfg = self.plan.config
            builds = {lane: pair["R"] for lane, pair in cfg["builds"].items()}
            for mode in ("O1", "O3"):
                self._configure(builds, cfg["fixture"], mode)
                size = check(self.root, self.pin, self.host, reserve=margin)
                self.assertEqual(estimate.logical - size.logical, 483840 if mode == "O1" else 0)
            self.raw.mkdir(0o700)
            with self.assertRaises(ValueError):
                check(self.root, self.pin, self.host, reserve=margin)

    def _seal(self, *, reuse=False):
        self.raw.mkdir(0o700)
        fixture = Path(__file__).parent/"fixtures/health.jsonl"
        rows = [json.loads(line) for line in fixture.read_bytes().splitlines()]
        self.slots = []
        for lane in ("timing", "memory", "allocations"):
            for pos in range(120):
                n = len(self.slots) + 1
                ident = f"{n:032x}"
                block, slot = divmod(pos, 4)
                ticket = health.job(self.plan, lane, block, slot, ident)
                work = self.raw/f"{lane}-{block}-{slot}-{ident}"
                work.mkdir(0o700)
                self.slots.append(work)
                t = n * 3000
                journal = b""
                if ticket["mode"] == "O2":
                    journal = b"".join(json.dumps(dict(r, pid=71, monotonic_ns=t+100+r["monotonic_ns"]),
                                                   separators=(",", ":")).encode()+b"\n" for r in rows)
                birth = 1 if reuse and n == 360 else n
                run = dict(ticket, pid=71, start_ticks=birth, started=t, ended=t+2000, unit="uptime_ns",
                           clock=1, completed=1, result=self.plan.config["expected"], lost=0,
                           events=7 if journal else 0, written=len(journal))
                if lane == "memory":
                    run.update(started=t-1, ended=t+2001)
                pair = [sample(t-1), sample(t+2000, n)]
                for record in pair:
                    record["start_ticks"] = birth
                native = capture.canonical(dict(run=run, samples=pair))+b"\n"
                profile = None
                if lane == "allocations":
                    profile = b"".join(capture.canonical(item)+b"\n" for item in allocation(t+10))
                    (work/"allocator.jsonl").write_bytes(profile)
                for name, data in (("stdout", native), ("stderr", CALLBACKS), ("pid", b"71\n"),
                                   ("status", b"0\n"), ("health.jsonl", journal)):
                    (work/name).write_bytes(data)
                marker = health.complete(self.plan, ticket, pid=71, status=0, native=native,
                                         stderr=CALLBACKS, journal=journal, profile=profile)
                for ext, data in ((".out", marker), (".err", CALLBACKS), (".exit", b"0\n")):
                    (self.series/(ident+ext)).write_bytes(data)
        capture.seal(self.series, self.pin)

    def test_replay(self):
        self._seal()
        def versions():
            return {p: (p.stat().st_mtime_ns, p.stat().st_size) for p in self.root.rglob("*")}
        before = versions()
        with patch.object(health.subprocess, "Popen", side_effect=AssertionError):
            self.assertEqual(self.audit.replay(self.root, self.pin, self.host), 360)
        self.assertEqual(before, versions())

    def test_rejection(self):
        self._seal(reuse=True)
        with self.assertRaisesRegex(ValueError, "reused process"):
            self.audit.replay(self.root, self.pin, self.host)
        # Do not let a late duplicate mask unrelated corruption controls.
        self._prepare()
        self._seal()
        for pin, host in (("0"*64, self.host), (self.pin, "0"*64)):
            with self.assertRaises(ValueError):
                self.audit.replay(self.root, pin, host)
        work = self.slots[1]
        data = json.loads((work/"stdout").read_bytes())
        data["samples"][1]["user_ticks"] += 100
        for path, replacement in ((work/"stdout", capture.canonical(data)+b"\n"),
                                  (work/"stdout", (self.slots[2]/"stdout").read_bytes()),
                                  (work/"pid", b"072\n"), (work/"status", b"1\n"),
                                  (work/"health.jsonl", b""), (work/"stderr", CALLBACKS+b"error\n"),
                                  (self.slots[-1]/"allocator.jsonl", b"{}\n"),
                                  (self.project/"timing", b"replaced")):
            original = path.read_bytes()
            path.write_bytes(replacement)
            with self.assertRaises(ValueError, msg=path.name):
                self.audit.replay(self.root, self.pin, self.host)
            path.write_bytes(original)
        for extra in (self.series/"other", self.raw/"other", work/"allocator.jsonl"):
            extra.touch()
            with self.assertRaises(ValueError):
                self.audit.replay(self.root, self.pin, self.host)
            extra.unlink()
        (work/"pid").unlink()
        with self.assertRaises((ValueError, OSError)):
            self.audit.replay(self.root, self.pin, self.host)

    def test_paths(self):
        self._seal()
        def reject(root):
            with self.assertRaises((ValueError, OSError)):
                self.audit.replay(root, self.pin, self.host)
        reject(self.project/"..")
        first = self.slots[0]
        # Enforce the small entry limit even when the caller has the
        # directory open already. Never touch unexpected child payloads.
        with self.audit.receipts.directory(first) as fd:
            with self.assertRaises(ValueError):
                self.audit._entries(fd, 4)
        first.chmod(0o755)
        reject(self.root)
        first.chmod(0o700)
        for path in (first, first/"stdout", self.series/"plan.tsv", self.project/"timing"):
            copy = self.root/"saved"
            path.rename(copy)
            path.symlink_to(copy)
            reject(self.root)
            path.unlink()
            copy.rename(path)
        alias = self.root/"alias"
        os.link(first/"stdout", alias)
        reject(self.root)
        alias.unlink()
        (first/"stdout").unlink()
        os.mkfifo(first/"stdout")
        reject(self.root)
