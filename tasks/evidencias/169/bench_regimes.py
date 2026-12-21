"""AET-169 G. Interleaved production openings with full diagnostics, no warmup."""
import argparse
from functools import partial
import json
import os
from pathlib import Path
import re
import secrets
import statistics
import subprocess
import sys

from measure import ROOT, idle
from donos_g11 import check_bench

sys.path.insert(0, str(ROOT / "tests/support"))
import batch
import suite_store

REGIMES = ("systemserver", "hybrid", "quickcore")
COLUMNS = ("startup_ns", "shutdown_ns", "peak_bytes", "idle_bytes", "shared_bytes",
           "peak_processes", "peak_threads", "idle_processes", "idle_threads",
           "max_processes", "max_threads", "preparation_ns", "services_ns", "spawn_ns",
           "process_to_attach_ns", "attach_to_bind_ns", "bind_to_finish_attach_ns",
           "activity_dispatch_ns", "activity_to_frame_ns", "frame_to_metal_ns",
           "max_fds", "peak_fds", "idle_fds", "complete_fd_samples", "total_fd_samples")
HEADER = re.compile(
    r"bench · (\w+) · (\d+\.\d+\.\d+ \(build [1-9]\d*\)) · PID ([1-9]\d*) · "
    r"pressão inicial (Normal|Warning|Critical) · energia ao fim "
    r"((?:(?:low|high)?powermode=\d+)(?: (?:low|high)?powermode=\d+)*)")


def parse(output, regime):
    lines = output.splitlines()
    headers = [line for line in lines if line.startswith("bench · ")]
    header = HEADER.fullmatch(headers[0]) if len(headers) == 1 else None
    if not header or header[1] != regime or len(lines) < 4:
        raise ValueError("missing or inconsistent bench conditions")
    counts = re.fullmatch(r"bench maxima (\d+) (\d+)", lines[-3])
    memory = re.fullmatch(r"bench memory (\d+) (\d+) (na|\d+) (\d+) (\d+) (\d+) (\d+)", lines[-2])
    timing = re.fullmatch(r"bench startup_ns=(\d+) shutdown_ns=(\d+)", lines[-1])
    phases = re.fullmatch(r"bench phases_ns ([0-9]+(?: [0-9]+){8})", lines[-4])
    if not phases or not counts or not memory or not timing:
        raise ValueError("incomplete bench result")
    values = [None if value == "na" else int(value)
              for group in (timing, memory, counts) for value in group.groups()]
    start, _, peak, rest, _, pp, pt, ip, it, mp, mt = values
    if not (start > 0 and peak >= rest > 0 and mt >= pt >= pp > 0 and mt >= it >= ip > 0
            and mt >= mp >= max(pp, ip)):
        raise ValueError("inconsistent counters")
    intervals = list(map(int, phases[1].split()))
    if sum(intervals) != start or start > 2**63 - 1:
        raise ValueError("inconsistent startup phases")
    values.extend(intervals)
    fd_records = [line for line in lines if line.startswith("bench fds")]
    if not fd_records:
        values.extend([None] * 5)
    else:
        record = re.fullmatch(r"bench fds (na|[0-9]+) (na|[0-9]+) (na|[0-9]+) ([0-9]+) ([0-9]+)", fd_records[0])
        if len(fd_records) != 1 or len(lines) < 5 or lines[-5] != fd_records[0] or not record:
            raise ValueError("invalid FD sample record")
        descriptors = [None if field == "na" else int(field) for field in record.groups()]
        maximum, peak_fds, idle_fds, complete, total = descriptors
        if not (0 <= complete <= total and total > 0 and (maximum is not None) == (complete > 0)
                and all(value is None or (maximum is not None and value <= maximum)
                        for value in (peak_fds, idle_fds))
                and (complete < total or (peak_fds is not None and idle_fds is not None))
                and all(value is None or value <= 2**63 - 1 for value in descriptors)):
            raise ValueError("inconsistent FD sample coverage")
        values.extend(descriptors)
    return (header[2], header[4], header[5]), dict(zip(COLUMNS, values, strict=True)), int(header[3])


def summary(values):
    if any(value is None for value in values):
        return None
    ordered = sorted(values)
    def rank(p):
        return ordered[(len(ordered) * p - 1) // 100]
    return dict(n=len(values), minimum=ordered[0], mean=statistics.mean(values),
                median=statistics.median(values), p95=rank(95), p99=rank(99),
                maximum=ordered[-1], population_sd=statistics.pstdev(values))


def opening(target, regime, path):
    if idle() < 60:
        raise batch.Blocked("menos de 60 s de ociosidade")
    path.mkdir(mode=0o700)
    command = [str(ROOT / "target/release/aether"), "run", target, "--regime", regime, "--bench", "-l"]
    (path / "argv.json").write_text(json.dumps(command))
    with (path / "stdout.log").open("xb") as out, (path / "stderr.log").open("xb") as err:
        env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
        with subprocess.Popen(command, stdout=out, stderr=err, cwd=ROOT, env=env) as child:
            code = child.wait()
    (path / "cli.pid").write_text(f"{child.pid}\n")
    (path / "exit.txt").write_text(f"{code}\n")
    if code:
        raise subprocess.CalledProcessError(code, command)
    _, session = batch.sessions(path)
    if session.parent != suite_store.ROOT or not (session / "preview.stdout").is_file():
        raise ValueError("missing local presentation")
    manifest = json.loads((session / "regime.json").read_text())
    owner = "quickcore" if regime == "quickcore" else "system_server"
    if manifest["regime"] != regime or manifest["default_owner"] != owner:
        raise ValueError("mismatched session")
    conditions, _, app_pid = parse((path / "stdout.log").read_text(), regime)
    build = int(conditions[0].partition("(build ")[2].rstrip(")"))
    check_bench(session, manifest, child.pid, app_pid, build)


def compare(cases, path):
    rows = {regime: [] for regime in REGIMES}
    conditions = set()
    for name, regime in cases:
        meta, values, _ = parse((path.parent / name / "stdout.log").read_text(), regime)
        conditions.add(meta)
        rows[regime].append(values)
    if len(conditions) != 1:
        raise ValueError("build, initial pressure or final power mode changed")
    report = {regime: {key: summary([row[key] for row in group]) for key in COLUMNS}
              for regime, group in rows.items()}
    path.mkdir(mode=0o700)
    build, pressure, power = conditions.pop()
    (path / "report.json").write_text(json.dumps(
        dict(build=build, pressure=pressure, power=power, full_logs=True, results=report),
        indent=2, allow_nan=False) + "\n")


def plan(target, rounds):
    cases = [(f"{i:03}-{regime}", regime) for i in range(1, rounds + 1) for regime in REGIMES]
    groups = [[batch.Case(name, "AET-169", "CLI até Metal", partial(opening, target, regime))]
              for name, regime in cases]
    groups.append([batch.Case("comparison", "AET-169", "Condições e séries",
                              partial(compare, cases), needs=tuple(name for name, _ in cases))])
    return groups


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target")
    parser.add_argument("--rounds", required=True, type=int)
    args = parser.parse_args()
    if args.rounds < 1 or not args.target or args.target.startswith("-"):
        parser.error("expected an app and a positive round count")
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    sys.exit(batch.run(plan(args.target, args.rounds), folder, workers=1))
