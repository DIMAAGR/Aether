"""Bind a verified single-case request to a prebuilt artifact. No Cargo or listing calls."""
from copy import deepcopy
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import re
import subprocess
import time

from . import focused, python_case


def _check(condition, reason):
    if not condition:
        raise ValueError(reason)


def _flags(features):
    return () if features == "-" else tuple(sorted(features.split(",")))


def _verify(root, item, *, executable=True):
    relative, digest = item
    path = root / relative
    _check(path.is_relative_to(root) and path.resolve() == path and path.is_file()
           and path.relative_to(root).as_posix() == relative, "unexpected artifact location")
    if executable:
        _check(relative.startswith(("target/", "tools/architecture/target/", "interfaces/admin/target/"))
               and os.access(path, os.X_OK), "expected a local executable")
    with path.open("rb") as stream:
        current = sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            current.update(block)
    _check(current.hexdigest() == digest, "artifact drift")
    return path


def _listing(binary, digest, observation, *, ignored=False):
    observed, receipt = observation
    options = ["--ignored"] if ignored else []
    _check(observed == digest and receipt.args == [str(binary), *options, "--list", "--format", "terse"]
           and receipt.returncode == 0 and receipt.stderr == b"" and isinstance(receipt.stdout, bytes),
           "unverified listing")
    listing = receipt.stdout.decode("utf-8")
    entries = {}
    for line in listing.splitlines(keepends=True):
        match = re.fullmatch(r"(\S+): (test|benchmark)\n", line)
        _check(match and match[1] not in entries, "invalid or ambiguous catalog symbol")
        entries[match[1]] = match[2]
    return listing, entries


def _verdict(child, timed_out, stable, name, stdout, stderr, budget):
    """Bound input to focused.passed even if a descendant appends after wait."""
    sizes = (stdout.stat().st_size, stderr.stat().st_size)
    exceeded = sum(sizes) > budget
    if timed_out:
        return "timeout", exceeded
    if not stable or child.returncode or exceeded:
        return "failed", exceeded
    buffers = []
    for path, size in zip((stdout, stderr), sizes):
        with path.open("rb") as stream:
            data = stream.read(size + 1)
        if len(data) != size:
            return "failed", False
        buffers.append(data)
    receipt = subprocess.CompletedProcess(child.args, child.returncode, *buffers)
    # A second name is inconsistent even if the final count claims one pass.
    markers = [line for line in receipt.stdout.splitlines()
               if line.startswith(b"test ") and b" ... " in line]
    if markers == [f"test {name} ... ok".encode()] and focused.passed(receipt, name):
        return "passed", False
    return "failed", False


class RustCases:
    """A single approved target/profile/feature combination on a stable checkout."""
    def __init__(self, root, *, snapshot_sha256, profile, build, listing, ignored):
        self.root = root.resolve()
        self._build = data = deepcopy(build)
        _check(data["returncode"] == 0 and profile and data["profile"] == profile
               and re.fullmatch("[a-f0-9]{64}", snapshot_sha256)
               and data["snapshot_sha256"] == snapshot_sha256, "build context mismatch")
        target = data["target"]
        _check(target in focused.TARGETS and (data["cli"] is not None) == (target == "test:reconstrucao"),
               "missing or unexpected CLI binding")
        self._manifest = ("tests/reconstrucao/cases.tsv", data["manifest_sha256"])
        binary = self._verify()
        path = self.root / self._manifest[0]
        flags = _flags(data["features"])
        self._selectors = {key: name for key, (kind, name, features) in focused._cases(path).items()
                           if kind == target and _flags(features) == flags}
        self.names = frozenset(self._selectors.values())
        _check(self.names, "empty target or feature combination")
        digest = data["artifact"][1]
        raw, full = _listing(binary, digest, listing)
        skipped, omitted = _listing(binary, digest, ignored, ignored=True)
        _check(omitted.items() <= full.items() and
               all(full.get(n) == "test" and n not in omitted for n in self.names),
               "unavailable or ignored registered symbol")
        if target == "test:reconstrucao":
            focused.integration_catalog(path, raw, skipped)

    def _verify(self):
        _verify(self.root, self._manifest, executable=False)
        binary = _verify(self.root, self._build["artifact"])
        if self._build["cli"] is not None:
            cli = _verify(self.root, self._build["cli"])
            _check(not cli.samefile(binary), "CLI and test must be distinct")
        return binary

    def run(self, case_id, directory, *, timeout, max_output_bytes):
        """Select by ID only. The evidence directory must be fresh and privately parented."""
        _check(case_id in self._selectors and math.isfinite(timeout) and timeout > 0
               and type(max_output_bytes) is int and max_output_bytes > 0, "invalid selector or bounds")
        name = self._selectors[case_id]
        command = [str(self._verify()), name, "--exact", "--nocapture"]
        directory.mkdir(mode=0o700)
        stdout, stderr = directory / "stdout.log", directory / "stderr.log"
        start = time.monotonic_ns()
        with stdout.open("xb") as out, stderr.open("xb") as err:
            child = subprocess.Popen(command, cwd=self.root, stdin=subprocess.DEVNULL,
                                     stdout=out, stderr=err, start_new_session=True)
            timed_out = python_case._wait(child, timeout)
        duration = time.monotonic_ns() - start
        try:
            self._verify()
            stable = True
        except (ValueError, OSError):
            stable = False
        status, limit = _verdict(child, timed_out, stable, name, stdout, stderr, max_output_bytes)
        data = self._build
        result = dict(id=case_id, name=name, status=status, pid=child.pid, elapsed_ns=duration,
                      returncode=child.returncode, stable=stable, exceeded_limit=limit,
                      target=data["target"], profile=data["profile"], features=data["features"],
                      artifact_sha256=data["artifact"][1], manifest_sha256=data["manifest_sha256"],
                      snapshot_sha256=data["snapshot_sha256"],
                      cli_sha256=data["cli"][1] if data["cli"] else None)
        with (directory / "result.json").open("x", encoding="utf-8") as stream:
            json.dump(result, stream, sort_keys=True)
        return result
