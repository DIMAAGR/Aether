"""Offline capacity and replay for a private, quiescent Health capture.

Neither entry point starts a worker, rotates data, repairs evidence or
approves a budget. Keep the external intent and original artifacts.
"""
from contextlib import contextmanager
from dataclasses import dataclass
import json
import os
import re

from . import bench_capture as capture, bench_receipts as receipts, health_capture as health
from .bench_receipts import require
from .gate_cycle import CALLBACKS


@dataclass(frozen=True)
class Estimate:
    files: int
    directories: int
    logical: int
    required: int


def estimate(plan, unit):
    """Conservative reader bounds for successful slots, not writer quotas."""
    capture.uint(unit, 1)
    blocks = len(plan.orders)
    slots = 12 * blocks
    files = 8 * slots + 4 * blocks + 6
    directories = slots + 1
    # Raw stdout, callbacks twice, PID, status, normalized stdout, exit,
    # one table row. Six fixed files include plan, config and manifest.
    per_slot = 65536 + 2 * len(CALLBACKS) + 11 + 2 + 1300 + 2 + 1200
    logical = slots * per_slot + 2 * 65536 + (1 << 20) + 1024
    logical += 4 * blocks * (4 << 20)
    if plan.config["variant"] != "O1":
        logical += 6 * blocks * 7 * 384
    return Estimate(files, directories, logical,
                    logical + files * (unit - 1) + directories * unit)


def _entries(fd, limit):
    names = set()
    with os.scandir(fd) as entries:
        for entry in entries:
            require(len(names) < limit, "too many artifacts")
            names.add(entry.name)
    return names


def _private(info):
    require(info.st_uid == os.geteuid() and not info.st_mode & 0o077, "not private")
    return info.st_dev, info.st_ino, info.st_mtime_ns, info.st_ctime_ns


@contextmanager
def _folder(path):
    with receipts.directory(path) as fd:
        identity = _private(os.fstat(fd))
        yield fd
        with receipts.directory(path) as current:
            require(identity == _private(os.fstat(current)), "changed directory")


@contextmanager
def _child(parent, name):
    # The caller has matched this component against raw's bounded listing.
    # Reuse that pinned parent even for the largest allowed plan.
    fd = os.open(name, os.O_DIRECTORY | os.O_RDONLY | os.O_NOFOLLOW, dir_fd=parent)
    try:
        identity = _private(os.fstat(fd))
        yield fd
        current = os.stat(name, dir_fd=parent, follow_symlinks=False)
        require(identity == _private(current), "changed slot")
    finally:
        os.close(fd)


def _plan(root, pin, environment):
    project = root/"project"
    tree = health.sources()
    with _folder(project) as fd:
        for name, source in tree.items():
            path = project/name
            with receipts.directory(path.parent) as parent:
                require(receipts.read(parent, path.name, 4 << 20) == source, "source changed")
        timing = receipts.digest(receipts.read(fd, "timing", 64 << 20))
        tracking = receipts.digest(receipts.read(fd, "allocations", 64 << 20))
    builds = dict(timing=timing, memory=timing, allocations=tracking)
    return health.preflight(root/"series", pin, builds, health.fixture(tree), environment)


def preflight(root, pin, environment, *, reserve):
    """Call after assembling builds and freezing intent, before launching any slot."""
    capture.uint(reserve)
    with _folder(root) as parent, _folder(root/"series") as folder:
        with os.scandir(parent) as entries:
            require(all(e.name != "raw" for e in entries), "already started")
        require(_entries(folder, 2) == {"config.json", "plan.tsv"}, "nonempty series")
        require(os.fstat(parent).st_dev == os.fstat(folder).st_dev, "split volumes")
        plan = _plan(root, pin, environment)
        fs = os.fstatvfs(parent)
        size = estimate(plan, fs.f_frsize)
        require(fs.f_bavail * fs.f_frsize >= size.required + reserve, "insufficient space")
        return size


def _slot(raw, name, plan, ticket):
    expected = {"pid", "status", "stdout", "stderr", "health.jsonl"}
    tracking = ticket["lane"] == "allocations"
    if tracking:
        expected.add("allocator.jsonl")
    with _child(raw, name) as fd:
        require(_entries(fd, len(expected)) == expected, "incomplete raw slot")
        pid_text = receipts.read(fd, "pid", 11)
        require(re.fullmatch(rb"[1-9][0-9]{0,9}\n", pid_text) and
                receipts.read(fd, "status", 2) == b"0\n", "bad process receipt")
        pid = int(pid_text)
        stderr = receipts.read(fd, "stderr", 65536)
        native = receipts.read(fd, "stdout", 65536)
        marker = health.complete(
            plan, ticket, pid=pid, status=0, stderr=stderr,
            native=native,
            journal=receipts.read(fd, "health.jsonl", 7 * 384),
            profile=receipts.read(fd, "allocator.jsonl", 4 << 20) if tracking else None)
        # complete validates the worker envelope and both endpoint identities.
        # The normalized receipt does not carry the birth tick in clear text.
        birth = json.loads(native)["run"]["start_ticks"]
        return marker, stderr, (pid, birth)


def replay(root, pin, environment):
    """Check sealed tables and reconstruct the exact normalized files from raw."""
    series = root/"series"
    with _folder(root), _folder(series) as folder, _folder(root/"raw") as raw:
        plan = _plan(root, pin, environment)
        sealed = receipts.verify(series)
        require(sealed["config_sha256"] == plan.binding and
                sealed["tables"]["plan"] == plan.schedule_hash, "different intent")
        count = 4 * len(plan.orders)
        total = count * len(receipts.LANES)
        files = _entries(folder, 3 * total + 6)
        slots = _entries(raw, total)
        owners = set()
        require(len(slots) == total, "wrong raw population")
        for lane, metrics in receipts.LANES.items():
            header = receipts.BASE + metrics + ["stdout", "stderr"]
            table = receipts.table(folder, sealed["tables"], lane, header, count)
            for index, fields in enumerate(table):
                block, slot = divmod(index, 4)
                identifier = fields[0]
                name = f"{lane}-{block}-{slot}-{identifier}"
                require(name in slots, "missing raw slot")
                slots.remove(name)
                ticket = health.job(plan, lane, block, slot, identifier)
                marker, stderr, owner = _slot(raw, name, plan, ticket)
                require(owner not in owners, "reused process")
                owners.add(owner)
                for suffix, expected in ((".out", marker), (".err", stderr), (".exit", b"0\n")):
                    path = identifier + suffix
                    require(path in files and receipts.read(folder, path, len(expected)) == expected,
                            "reconstructed slot differs")
                    files.remove(path)
        require(not slots and files == {"config.json", "manifest.json", "plan.tsv",
                                        *(lane+".tsv" for lane in receipts.LANES)},
                "unexpected artifact")
        return total
