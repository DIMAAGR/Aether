"""Convert closed native observations to BEN9–12 receipts. Never launch a workload.

The owner must pin the plan before acquisition, retain the native sources,
and supply the real binary, instance, workload and counter identities. No
Python clock, current process statistics or default metrics are substituted.
"""
from dataclasses import dataclass
import json
import os
import re
import sys
from pathlib import Path

if __package__:
    from . import bench_receipts as receipts
else:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import bench_receipts as receipts

require = receipts.require
digest = receipts.digest
uint = receipts.bench_report._uint
RUN = ("intent id block slot lane mode build started ended unit clock pid start_ticks "
       "completed result events written lost").split()
NATIVE = b"AETHER_COST_NATIVE_V1\t"


@dataclass(frozen=True)
class Plan:
    pin: str
    config: dict
    binding: str
    orders: tuple
    schedule_hash: str


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def _load(folder, pin):
    raw = receipts.read(folder, "config.json", 65536)
    schedule = receipts.read(folder, "plan.tsv", 1 << 20)
    require(digest(raw + b"\0" + schedule) == pin, "intent differs")
    cfg = json.loads(raw.decode(), object_pairs_hook=receipts.unique)
    receipts.keys(cfg, receipts.CONFIG)
    uint(cfg["blocks"], 30)
    uint(cfg["seed"])
    uint(cfg["iterations"], 1)
    require(cfg["blocks"] <= 10000 and cfg["clock"] == "uptime_ns"
            and isinstance(cfg["scope"], str) and isinstance(cfg["variant"], str)
            and cfg["variant"] in receipts.MODES.get(cfg["scope"], ()), "unsupported capture plan")
    receipts.keys(cfg["builds"], receipts.LANES)
    for builds in cfg["builds"].values():
        receipts.keys(builds, ("R", cfg["variant"]))
        for value in builds.values():
            receipts.hash_field(value)
    for field in ("fixture", "environment", "expected"):
        receipts.hash_field(cfg[field])
    hashes = {"plan": digest(schedule)}
    orders = tuple(receipts.schedule(folder, hashes, cfg))
    return Plan(pin, cfg, digest(canonical(cfg)), orders, hashes["plan"])


def load(path, pin):
    """Load the immutable intention prepared by the campaign owner."""
    with receipts.directory(path) as folder:
        return _load(folder, pin)


def numbers(record, *names):
    require(isinstance(record, dict), "not a snapshot")
    values = tuple(record.get(name) for name in names)
    for value in values:
        uint(value)
    return values


def snapshot(run, record):
    pid, birth, first, last = numbers(record, "pid", "start_ticks", "monotonic_ns", "sample_end_ns")
    require((pid, birth) == (run["pid"], run["start_ticks"]) and first <= last
            and "errno" not in record and "unavailable" not in record, "invalid process observation")
    return first, last


def cpu(run, pair):
    # Wall time excludes both snapshots. CPU deltas cover the observations
    # bracketing that interval and may include a small boundary cost.
    require(len(pair) == 2, "expected CPU endpoints")
    before, after = pair
    require(snapshot(run, before)[1] == run["started"] and snapshot(run, after)[0] == run["ended"],
            "unbound CPU interval")
    for record in pair:
        scale = record.get("timebase")
        require(isinstance(scale, list) and len(scale) == 2, "missing Mach scale")
        for value in scale:
            uint(value, 1)
            require(value < 2**32, "invalid Mach scale")
    require(before["timebase"] == after["timebase"], "changed Mach scale")
    numerator, denominator = before["timebase"]
    names = ("user_ticks", "system_ticks")
    delta = [b - a for a, b in zip(numbers(before, *names), numbers(after, *names))]
    require(min(delta) >= 0, "CPU counter reset")
    result = sum(delta) * numerator // denominator
    uint(result)
    return [result]


def peak(run, samples, kind):
    field = {"resident_sampled": "resident_bytes", "footprint_sampled": "footprint_bytes"}.get(kind)
    require(field and len(samples) >= 2, "missing peak coverage")
    last = run["started"]
    maximum = 0
    for index, record in enumerate(samples):
        start, end = snapshot(run, record)
        require((start == last if index == 0 else start >= last and end > last)
                and end <= run["ended"], "invalid sampling order")
        value, = numbers(record, field)
        maximum = max(maximum, value)
        last = end
    require(last == run["ended"], "incomplete memory interval")
    return [maximum]


def allocator(run, pair):
    # Only a whole allocator lifetime has both cumulative count and bytes.
    # A periodic sample's "count" is live allocations, not requests.
    require(len(pair) == 2, "expected unique meta and exit records")
    meta, end = pair
    require(numbers(meta, "pid", "t0_ns") == (run["pid"], run["started"])
            and numbers(end, "t_ns", "dropped_allocs", "dropped_stacks") == (run["ended"], 0, 0)
            and meta.get("ev") == "meta" and end.get("ev") == "exit", "incomplete allocator lifetime")
    totals = numbers(end, "total_alloc_count", "total_alloc_bytes", "live_count", "live_bytes")
    maximum, = numbers(end, "peak_live_bytes")
    buckets = end.get("buckets")
    require(isinstance(buckets, list) and len(buckets) == 12, "missing allocator buckets")
    values = [numbers(b, "ac", "ab", "lc", "lb", "pb") for b in buckets]
    require(tuple(map(sum, zip(*values)))[:4] == totals and totals[3] <= maximum <= totals[1]
            and all(lc <= ac and lb <= pb <= min(ab, maximum) for ac, ab, lc, lb, pb in values),
            "inconsistent allocator totals")
    return list(totals[:2]), [maximum]


def emit(plan, run, samples, stream):
    """Write provenance and one marker after work. The caller owns the raw output stream."""
    receipts.keys(run, RUN)
    cfg = plan.config
    require(digest(canonical(cfg)) == plan.binding and run["intent"] == plan.pin
            and run["unit"] == cfg["clock"], "different intention")
    lane, identifier = run["lane"], run["id"]
    require(isinstance(lane, str) and lane in receipts.LANES and isinstance(identifier, str)
            and re.fullmatch("[0-9a-f]{32}", identifier), "invalid replica")
    for field in ("pid", "start_ticks", "clock", "completed"):
        uint(run[field], 1)
    block, slot, start, end, lost, events, written = numbers(
        run, "block", "slot", "started", "ended", "lost", "events", "written")
    require(block < len(plan.orders) and slot < 4 and end - start >= 100 * run["clock"],
            "invalid position or clock resolution")
    mode = "R" if plan.orders[block][slot] == "R" else cfg["variant"]
    build = cfg["builds"][lane][mode]
    require(run["mode"] == mode and run["build"] == build and not lost
            and run["completed"] == cfg["iterations"] and run["result"] == cfg["expected"],
            "work, build or arm differs")
    receipts.observed(mode, events, written, {})
    require(isinstance(samples, (tuple, list)) and 2 <= len(samples) <= 10000,
            "invalid native observations")
    if lane == "timing":
        metrics = cpu(run, samples)
    elif lane == "memory" and cfg["peak"] != "rust_live":
        metrics = peak(run, samples, cfg["peak"])
    else:
        allocations, live = allocator(run, samples)
        metrics = allocations if lane == "allocations" else live
    fields = [plan.binding, lane, identifier, block, slot, mode, build, start, end-start,
              run["clock"], run["completed"], run["result"], lost, events, written, *metrics]
    # Preserve a commitment to the owner's input, never the private payload or executable path.
    marker = receipts.MARK + "\t".join(map(str, fields)).encode() + b"\n"
    origin = digest(canonical([run, samples]))
    proof = [plan.pin, origin, digest(origin.encode() + marker)]
    data = NATIVE + "\t".join(proof).encode() + b"\n" + marker
    if stream.write(data) != len(data):
        raise OSError("incomplete capture marker")


def _row(folder, plan, identifier):
    out = receipts.read(folder, identifier + ".out", 4 << 20)
    err = receipts.read(folder, identifier + ".err", 4 << 20)
    require(out.count(NATIVE) == 1 and out.count(receipts.MARK) == 1 and NATIVE not in err
            and receipts.MARK not in err and not receipts.FATAL.search(out)
            and not receipts.FATAL.search(err)
            and receipts.read(folder, identifier + ".exit", 16) == b"0\n", "invalid execution")
    proof, _, marked = out.partition(NATIVE)
    require(not proof or proof.endswith(b"\n"), "partial provenance line")
    native, _, marked = marked.partition(b"\n")
    require(re.fullmatch(plan.pin.encode() + rb"(\t[0-9a-f]{64}){2}", native)
            and marked.startswith(receipts.MARK), "invalid provenance")
    line, newline, _ = marked[len(receipts.MARK):].partition(b"\n")
    require(newline and len(line) <= 1024 and b"\r" not in line, "partial receipt marker")
    _, origin, checksum = native.split(b"\t")
    require(digest(origin + receipts.MARK + line + newline).encode() == checksum, "changed marker")
    fields = line.decode("ascii").split("\t")
    require(len(fields) > 4 and fields[0] == plan.binding and fields[2] == identifier,
            "wrong binding or instance")
    lane = fields[1]
    require(lane in receipts.LANES and len(fields) == 2 + len(receipts.BASE) + len(receipts.LANES[lane]),
            "wrong replica width")
    slot = tuple(map(receipts.bench_report._number, fields[3:5]))
    row = "\t".join([*fields[2:], digest(out), digest(err)]).encode() + b"\n"
    return lane, slot, row


def _publish(folder, name, data):
    # No existing file is replaced, even if another publisher started concurrently.
    fd = os.open(name, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600, dir_fd=folder)
    with os.fdopen(fd, "wb") as stream:
        stream.write(data)
        stream.flush()
        os.fsync(stream.fileno())


def seal(path, pin):
    """Assemble a closed private set. Only a successful v1 verification completes it.

    Publication is exclusive per file. Keep a partial directory for diagnosis
    after I/O failure, then restage originals into another private folder.
    """
    with receipts.directory(path) as folder:
        info = os.fstat(folder)
        require(info.st_uid == os.geteuid() and not info.st_mode & 0o077, "not a private folder")
        plan = _load(folder, pin)
        count = 4 * len(plan.orders)
        names = set(os.listdir(folder))
        identifiers = {name[:-4] for name in names if re.fullmatch("[0-9a-f]{32}[.]out", name)}
        require(len(identifiers) == len(receipts.LANES) * count and names == (
            {"config.json", "plan.tsv"} |
            {i + suffix for i in identifiers for suffix in (".out", ".err", ".exit")}),
            "unexpected, missing or previously published files")
        rows = {lane: {} for lane in receipts.LANES}
        for identifier in identifiers:
            lane, position, row = _row(folder, plan, identifier)
            require(position not in rows[lane] and position[0] < len(plan.orders) and position[1] < 4,
                    "unexpected or repeated slot")
            rows[lane][position] = row
        hashes = {"plan": plan.schedule_hash}
        for lane, extra in receipts.LANES.items():
            header = "\t".join(receipts.BASE + extra + ["stdout", "stderr"]).encode() + b"\n"
            table = header + b"".join(rows[lane][position] for position in sorted(rows[lane]))
            require(len(table) <= 32 << 20, "replica table too large")
            hashes[lane] = digest(table)
            _publish(folder, lane + ".tsv", table)
        _publish(folder, "manifest.json", canonical(dict(version=1, config=plan.config, tables=hashes)))
    return receipts.verify(path)


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    operation = parser.add_mutually_exclusive_group(required=True)
    operation.add_argument("--seal", type=Path)
    operation.add_argument("--emit", type=Path)
    parser.add_argument("--intent", required=True)
    args = parser.parse_args()
    try:
        if args.emit is not None:
            raw = sys.stdin.buffer.read((4 << 20) + 1)
            require(len(raw) <= 4 << 20, "native observations too large")
            record = json.loads(raw.decode(), object_pairs_hook=receipts.unique)
            receipts.keys(record, ["run", "samples"])
            emit(load(args.emit, args.intent), record["run"], record["samples"], sys.stdout.buffer)
        else:
            result = seal(args.seal, args.intent)
            print(json.dumps(result, sort_keys=True, allow_nan=False))
    except (ValueError, OSError, RecursionError):
        parser.error("invalid or incomplete acquisition")
