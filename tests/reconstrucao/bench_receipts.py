"""Link separate timing, memory and allocation replicas without starting a workload.

Each closed local receipt set has a fixed layout. Only the caller supplies a
directory, never a command or an input path inside a manifest. A valid report
checks provenance and describes associations. It does not approve a budget.
"""
from contextlib import contextmanager
from hashlib import sha256
import json
from math import fsum
import os
from pathlib import Path
import re
import stat
import sys

if __package__:
    from . import bench_report
else:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import bench_report
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/architecture"))
from focused import FATAL


LANES = {"timing": ["cpu_ns"], "memory": ["peak_bytes"], "allocations": ["count", "requested_bytes"]}
BASE = "id block slot mode build started elapsed clock completed result lost events written".split()
CONFIG = set(("scope variant reference seed blocks cache operation population clock fixture environment "
              "iterations expected process peak builds").split())
MODES = {"profile": {"D", "A", "P", "T"}, "gate": {"D", "O1", "O2", "O3"}}
MARK = b"AETHER_COST_V1\t"


def require(valid, message):
    if not valid:
        raise ValueError(message)


def unique(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate manifest key")
        result[key] = value
    return result


def keys(obj, expected):
    require(isinstance(obj, dict) and obj.keys() == set(expected), "invalid manifest fields")


def digest(data):
    return sha256(data).hexdigest()


def hash_field(value):
    require(isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value), "invalid digest")


@contextmanager
def directory(path):
    # Pin every parent. In particular do not resolve a link and then check
    # the resulting regular file as though it were the original input.
    path = Path(path)
    require(".." not in path.parts, "relative escape")
    path = path.absolute()
    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    fd = os.open(path.anchor, flags)
    try:
        for part in path.parts[1:]:
            child = os.open(part, flags, dir_fd=fd)
            os.close(fd)
            fd = child
        yield fd
    finally:
        os.close(fd)


def read(folder, name, limit):
    # name comes from a fixed set or a previously validated hexadecimal ID.
    with os.fdopen(os.open(name, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW,
                           dir_fd=folder), "rb") as stream:
        before = os.fstat(stream.fileno())
        require(stat.S_ISREG(before.st_mode) and before.st_nlink == 1 and before.st_size <= limit,
                "not a bounded private regular file")
        data = stream.read(before.st_size + 1)
        after = os.stat(name, dir_fd=folder, follow_symlinks=False)
        require(os.path.samestat(before, after) and before.st_size == after.st_size == len(data)
                and before.st_mtime_ns == after.st_mtime_ns and before.st_ctime_ns == after.st_ctime_ns,
                "receipt changed")
        return data


def manifest(folder):
    data = json.loads(read(folder, "manifest.json", 65536).decode(), object_pairs_hook=unique)
    keys(data, ["version", "config", "tables"])
    require(type(data["version"]) is int and data["version"] == 1, "unsupported version")
    keys(data["tables"], ["plan", *LANES])
    validate_config(data["config"])
    return data["config"], data["tables"]


def validate_config(config):
    """Apply the same v1 constraints before the first run and after sealing."""
    keys(config, CONFIG)
    for key in ("seed", "blocks", "iterations"):
        bench_report._uint(config[key], 0 if key == "seed" else 1)
    require(30 <= config["blocks"] <= 10000, "invalid block count")
    for key in ("operation", "population", "process"):
        require(isinstance(config[key], str) and re.fullmatch("[a-zA-Z0-9_.-]{1,128}", config[key]),
                "invalid population")
    for key in ("expected", "fixture", "environment"):
        hash_field(config[key])
    variant = config["variant"]
    require(isinstance(config["scope"], str) and isinstance(variant, str) and
            variant in MODES.get(config["scope"], ()), "incompatible scope")
    require(config["cache"] in ("cold", "warm") and config["clock"] == "uptime_ns"
            and config["peak"] in ("rust_live", "resident_sampled", "footprint_sampled"),
            "invalid metric contract")
    reference = config["reference"]
    require(reference == "compiled-out" or
            (config["scope"] == "gate" and variant != "D" and
             (reference == "available-off" or (reference == "full-off" and variant == "O3"))),
            "incompatible reference")
    keys(config["builds"], LANES)
    for builds in config["builds"].values():
        keys(builds, ["R", variant])
        for value in builds.values():
            hash_field(value)
        require((builds["R"] != builds[variant]) == (reference == "compiled-out"),
                "incompatible reference build")


def table(folder, hashes, name, header, count):
    raw = read(folder, name + ".tsv", 32 << 20)
    require(digest(raw) == hashes[name], "table digest differs")
    require(raw.endswith(b"\n") and raw.count(b"\n") == count + 1 and b"\r" not in raw,
            "invalid table length")
    lines = iter(raw[:-1].decode("ascii").split("\n"))
    require(next(lines) == "\t".join(header), "invalid table header")
    for line in lines:
        fields = line.split("\t")
        require(len(fields) == len(header), "wrong number of fields")
        yield fields


def schedule(folder, hashes, config):
    seed = state = config["seed"]
    variant = config["variant"]
    rows = table(folder, hashes, "plan", ["seed", "mode", "block", "order"], config["blocks"])
    for index, fields in enumerate(rows):
        # Match the high bit of the wrapping LCG in bench.rs.
        state = (6364136223846793005 * state + 1442695040888963407) & (2**64 - 1)
        order = "XRRX" if state >> 63 else "RXXR"
        require(fields == [str(seed), variant, str(index), order], "seed/order mismatch")
        yield order


def logs(folder, fields, binding, lane):
    name = fields[0]
    require(read(folder, name + ".exit", 16) == b"0\n", "unsuccessful run")
    expected = MARK + "\t".join([binding, lane, *fields[:-2]]).encode()
    for suffix, expected_hash in zip((".out", ".err"), fields[-2:]):
        data = read(folder, name + suffix, 4 << 20)
        require(digest(data) == expected_hash and not FATAL.search(data), "changed or fatal log")
        if suffix == ".out":
            require(data.count(MARK) == 1 and b"\n" + expected + b"\n" in b"\n" + data,
                    "missing or inconsistent measurement marker")
        else:
            require(MARK not in data, "unexpected marker")


def observed(mode, events, written, expected):
    # This contract is for a fixed positive workload, not a dormant/no-event
    # control. Output size can vary with timestamp width, event count cannot.
    if mode in ("R", "D"):
        require(not events and not written, "unexpected observation")
        return
    require(events > 0 and expected.setdefault(mode, events) == events, "different event counts")
    require((written == 0) == (mode == "O1"), "inconsistent sink")


def verify(path):
    """Check every replica before returning any aggregate. No fallback to partial totals."""
    with directory(path) as folder:
        config, hashes = manifest(folder)
        orders = list(schedule(folder, hashes, config))
        binding = digest(json.dumps(config, sort_keys=True, separators=(",", ":")).encode())
        variant = config["variant"]
        arms = {mode: dict(cpu_ns=0, peak_bytes=0, allocations=0, requested_bytes=0,
                           events=0, written=0, operations=0) for mode in ("R", variant)}
        seen = set()
        end = 0
        ratios = []
        expected_events = {}
        for lane, extra in LANES.items():
            header = BASE + extra + ["stdout", "stderr"]
            rows = table(folder, hashes, lane, header, 4 * len(orders))
            for index, fields in enumerate(rows):
                block, slot = divmod(index, 4)
                mode = "R" if orders[block][slot] == "R" else variant
                identifier = fields[0]
                require(re.fullmatch("[0-9a-f]{32}", identifier) and identifier not in seen,
                        "invalid or repeated instance")
                seen.add(identifier)
                require(fields[1:5] == [str(block), str(slot), mode, config["builds"][lane][mode]],
                        "wrong schedule or build")
                start, elapsed, clock, completed = map(bench_report._number, fields[5:9])
                require(start >= end and clock > 0 and elapsed >= 100 * clock, "invalid interval")
                end = start + elapsed
                bench_report._uint(end)
                require(completed == config["iterations"] and fields[9:11] == [config["expected"], "0"],
                        "work or loss differs")
                events, written, *metrics = map(bench_report._number, fields[11:-2])
                observed(mode, events, written, expected_events)
                logs(folder, fields, binding, lane)
                arm = arms[mode]
                if lane == "timing":
                    if not slot:
                        duration = {"R": 0, variant: 0}
                    duration[mode] += elapsed
                    if slot == 3:
                        ratios.append((duration[variant] - duration["R"]) / duration["R"])
                    arm["operations"] += completed
                    arm["cpu_ns"] += metrics[0]
                    arm["events"] += events
                    arm["written"] += written
                elif lane == "memory":
                    arm["peak_bytes"] = max(arm["peak_bytes"], metrics[0])
                else:
                    arm["allocations"] += metrics[0]
                    arm["requested_bytes"] += metrics[1]
    return dict(config=config, config_sha256=binding, tables=hashes, blocks=len(orders), arms=arms,
                mean_ratio=fsum(ratios)/len(ratios), ci=bench_report._bootstrap(ratios, config["seed"]),
                limit={"D": 0.001, "A": 0.01, "P": 0.05}.get(variant), decision="not-evaluated")


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    try:
        result = verify(args.directory)
    except (ValueError, OSError, RecursionError):
        parser.error("invalid receipt set")
    print(json.dumps(result, sort_keys=True, allow_nan=False))
