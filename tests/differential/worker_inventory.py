"""Replay a public installed Counter session offline, without attaching to processes."""
from collections import Counter, defaultdict
from decimal import Decimal
import json
from pathlib import Path
import re
import sys

from visual_metrics import require_cleanup, summarize, verify_owner

PROJECTIONS = {"managed": "session", "installer": "installer-session", "activity-probe": "app-session"}
OFFER = re.compile(r"binder-offer us=(\d+) pid=(\d+) name=(\S+)")
FIRST = re.compile(r"binder-first us=(\d+) pid=(\d+) role=(\S+) name=(\S+) code=(\d+) since_offer_us=(\d+)")
COUNTERS = ("user_ticks", "system_ticks", "pageins", "disk_read", "disk_write",
            "idle_wakeups", "interrupt_wakeups", "mach_calls", "unix_calls", "switches", "energy_nj")
GAUGES = ("resident_bytes", "footprint_bytes", "wired_bytes", "threads")


def group(events):
    """One PID incarnation per file. Reject reuse because Binder records omit start_ticks."""
    workers = {}
    live = set()
    for row in events:
        pid = row.get("pid")
        event = row["event"]
        if event.startswith("worker.") and event.endswith(".started"):
            name = event[7:-8]
            if (type(pid) is not int or pid <= 0 or pid in workers
                    or not re.fullmatch("[a-z][a-z0-9-]*", name)
                    or name in (w["name"] for w in workers.values())):
                raise ValueError("ambiguous worker")
            workers[pid] = dict(name=name, pid=pid, samples=[], offers=[], first_dispatches=[])
            live.add(pid)
        if pid is None:
            continue
        if pid not in live:
            raise ValueError("sample outside process lifetime")
        worker = workers[pid]
        if event.startswith("worker.") and not event.startswith("worker." + worker["name"] + "."):
            raise ValueError("worker identity changed")
        worker["samples"].append(row)
        if event.endswith(".reaped"):
            live.remove(pid)
    if live or not workers:
        raise ValueError("missing reaps")
    return workers


def measurements(worker, origin):
    rows = worker.pop("samples")
    start, end = rows[0], rows[-1]
    worker.update(spawn_ns=start["monotonic_ns"] - origin, reap_ns=end["monotonic_ns"] - origin,
                  exit=end["returncode"], kill_requested=".kill_requested." in end["event"])
    if worker["spawn_ns"] < 0 or worker["reap_ns"] < worker["spawn_ns"]:
        raise ValueError("unordered process lifetime")
    sampled = [r for r in rows if "start_ticks" in r]
    worker["samples"] = []
    worker["delta"] = None
    worker["max_observed"] = {}
    if not sampled:
        return
    a, b = sampled[0], sampled[-1]
    n, d = a["timebase"]
    if n <= 0 or d <= 0:
        raise ValueError("invalid Mach timebase")
    previous = a
    previous_energy = None
    for row in sampled:
        if (row["timebase"] != [n, d] or row["start_ticks"] != a["start_ticks"]
                or not previous["monotonic_ns"] <= row["monotonic_ns"] <= end["monotonic_ns"]):
            raise ValueError("unstable worker or clock")
        if "energy_nj" in row:
            energy = row["energy_nj"]
            if (type(energy) is not int or not 0 <= energy < 2**64
                    or (previous_energy is not None and energy < previous_energy)):
                raise ValueError("invalid energy observation")
            previous_energy = energy
        if any(row[key] < previous[key] for key in COUNTERS if key in row and key in previous):
            raise ValueError("counter regression")
        gauges = {key: row[key] for key in GAUGES if key in row}
        worker["samples"].append(dict(event=row["event"], ns=row["monotonic_ns"] - origin, **gauges))
        for key, value in gauges.items():
            worker["max_observed"][key] = max(worker["max_observed"].get(key, 0), value)
        previous = row
    if len(sampled) >= 2:
        delta = {key: b[key] - a[key] for key in COUNTERS if key in a and key in b}
        for kind in ("user", "system"):
            delta[kind + "_ns"] = delta.pop(kind + "_ticks") * n // d
        delta["wall_ns"] = b["monotonic_ns"] - a["monotonic_ns"]
        worker["delta"] = delta


def transactions(lines, workers):
    """The broker timestamps offers on its own clock, independent from activation.jsonl."""
    offers = {}
    for line in lines:
        if line.startswith("binder-offer "):
            match = OFFER.fullmatch(line)
            if not match:
                raise ValueError("malformed Binder offer")
            at, pid, name = match.groups()
            if int(pid) not in workers or (name, int(at)) in offers:
                raise ValueError("ambiguous Binder offer")
            offers[name, int(at)] = int(pid)
            workers[int(pid)]["offers"].append([name, int(at)])
        if line.startswith("binder-first "):
            match = FIRST.fullmatch(line)
            if not match:
                raise ValueError("malformed first dispatch")
            at, pid, role, name, code, since = match.groups()
            peer = offers.get((name, int(at) - int(since)))
            if peer is None or int(pid) not in workers:
                raise ValueError("unbound first dispatch")
            workers[int(pid)]["first_dispatches"].append([int(at), role, name, int(code), peer])
    if not offers or not any(w["first_dispatches"] for w in workers.values()):
        raise ValueError("missing Binder evidence")


def manifest(path):
    """A projection with equal digests is a candidate for reuse, not proof of shared pages."""
    artifacts = set()
    for line in path.read_text().splitlines():
        fields = line.split()
        if (len(fields) >= 3 and fields[0] == "file" and fields[1].startswith(("/system/", "/apex/"))
                and fields[1].endswith((".jar", ".so")) and re.fullmatch("[0-9a-f]{64}", fields[2])):
            artifacts.add((fields[1], fields[2]))
    return artifacts


def runtime(directory, worker):
    name, pid = worker["name"], worker["pid"]
    out = (directory / (name + ".stdout")).read_text(errors="replace")
    err = (directory / (name + ".stderr")).read_text(errors="replace")
    guest = re.findall(r"^medição: carga do intérprete ns (\d+)$", out, re.M)
    if guest:
        elapsed, = guest
        sites, = re.findall(r"^processo: (\d+) acessos TLS adaptados na carga$", out, re.M)
        worker.update(interpreter_map_ns=int(elapsed), tls_sites=int(sites))
    if name == "graphics-allocator":
        worker["layout_sizes"] = [int(s) for s in re.findall(r"^allocator: allocated Layout .* size: (\d+) }$", err, re.M)]
    if name == "preview":
        worker["presentations"] = len(re.findall(r"^presented=\d+ time=", out, re.M))
    # Only count records with the worker PID in Android's log prefix.
    entries = [m[1] for m in re.finditer(rf"^\S+ +\S+ +{pid} +\d+ +\w +(.*)$", err, re.M)]
    if name not in PROJECTIONS and not any("runtime.cc:" in l for l in entries):
        return
    libraries = sorted({m[1] for line in entries
                        if (m := re.fullmatch(r"nativeloader: Load (?:\S*/)?(lib[\w.+-]+\.so) using .*: ok", line))})
    worker["art"] = dict(runtime_log=any("runtime.cc:" in l for l in entries),
                         imageless_fallback=any("fall back to imageless running" in l for l in entries),
                         framework_dex=any("DexFile /system/framework/framework.jar" in l or
                                           "caller=/system/framework/framework.jar!" in l for l in entries),
                         native_load_ok=libraries)


def inventory(directory):
    if directory.is_symlink() or not re.fullmatch("activity-[0-9a-f]{32}", directory.name):
        raise ValueError("expected a single session directory")
    metrics = summarize(directory)
    require_cleanup(metrics)
    preview = (directory / "preview.stdout").read_text()
    verify_owner(metrics, preview, (directory / "managed.stdout").read_text())
    receipt = re.search(r"^presented=1 time=(\d+\.\d+)$", preview, re.M)
    if not receipt:
        raise ValueError("missing first presentation")
    callbacks = (directory / "activity-probe.stdout").read_text().splitlines()
    if "visual: destroyed finishing dev.aether.probes.counter" not in callbacks:
        raise ValueError("missing Counter retirement")
    events = list(map(json.loads, (directory / "activation.jsonl").read_text().splitlines()))
    initial, = (e for e in events if e["event"] == "session.prepare")
    workers = group(events)
    transactions((directory / "authority.stderr").read_text().splitlines(), workers)
    projections = {name: manifest(directory / folder / "manifest.txt") for name, folder in PROJECTIONS.items()}
    if not all(projections.values()) or not set(PROJECTIONS) <= {w["name"] for w in workers.values()}:
        raise ValueError("incomplete ART projection")
    common = set.intersection(*projections.values())
    inbound = defaultdict(list)
    for w in workers.values():
        for at, _, name, code, target in w["first_dispatches"]:
            inbound[target].append([at, name, code, w["pid"]])
    for pid, w in workers.items():
        measurements(w, initial["monotonic_ns"])
        runtime(directory, w)
        w["received_first_dispatches"] = sorted(inbound[pid])
        if w["name"] in projections:
            w["projection_count"] = dict(Counter(Path(s).suffix for s, _ in projections[w["name"]]))
    first_ns = int(Decimal(receipt[1]) * 10**9) - initial["monotonic_ns"]
    presenter, = (w for w in workers.values() if w["name"] == "preview")
    if not presenter["spawn_ns"] <= first_ns <= presenter["reap_ns"]:
        raise ValueError("inconsistent presentation clock")
    return dict(session=directory.name, first_from_prepare_ns=first_ns, coverage=metrics,
                common_projection=sorted(common), workers=list(workers.values()))


if __name__ == "__main__":
    path, = sys.argv[1:]
    print(json.dumps(inventory(Path(path)), indent=2, ensure_ascii=False, allow_nan=False))
