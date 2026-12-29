#!/usr/bin/env python3
"""Permanent dynamic execution & memory profiler collector for Aether (AET-206).

Captures, per app, without altering runtime semantics:
1. Uninstrumented release `--bench` baseline (for instrumentation overhead delta).
2. Instrumented release (`--features keystore,alloc-profile` + line-tables-only)
   with exact Rust heap allocation/retention/survivor JSONL (`AETHER_ALLOC_PROFILE`),
   1 ms CPU `sample` flame graphs for CLI, ART app worker, and angle_display,
   per-process `vmmap -wide`, `footprint -f bytes`, and `heap -s` for every live
   process in the session tree, and `--trace` Binder/QGK/SurfaceFlinger logs.
3. Exact `atos` symbol + file:line resolution (preserving inline markers when emitted).
4. Optional GitNexus static metadata note (strictly labeled STATIC, never dynamic).
"""
import argparse
import json
import os
import re
import stat
import subprocess
import sys
import tempfile
import threading
import time
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BASELINE_BIN = ROOT / "target/release/aether"
PROFILE_BIN = ROOT / "target/profile-build/release/aether"
ANDROID_HOME = "/Users/italomatos/Library/Android/sdk"
PERSONAL_HOME = Path("/Users/italomatos")
MICROG_SCRATCH = Path(
    "/Users/italomatos/.gemini/antigravity/brain/6927a21a-6dfd-4877-8110-f8a300af921e/scratch/microg"
)
UPTODOWN_APK = (
    PERSONAL_HOME
    / "Library/Application Support/Aether/Applications/com.uptodown.aet/package/base.apk"
)

APP_MAP = {
    "counter": ("dev.aether.probes.counter", "personal", 4096),
    "math": ("org.fossify.math", "personal", 16384),
    "notes": ("org.fossify.notes", "personal", 16384),
    "files": ("me.zhanghai.android.files", "personal", 32768),
    "vlc": ("org.videolan.vlc", "personal", 65536),
    "uptodown": ("com.uptodown", "personal", 32768),
    "microg": ("com.google.android.gms", "lab", 65536),
}

BUCKET_LABELS = [
    "<=64B",
    "65..256B",
    "257B..1K",
    "1K..4K",
    "4K..16K",
    "16K..64K",
    "64K..256K",
    "256K..1M",
    "1M..4M",
    "4M..16M",
    "16M..64M",
    ">64M",
]


def classify_subsystem(symbol_or_file: str) -> str:
    s = symbol_or_file.lower()
    if any(k in s for k in ["system_profile", "platform_apk", "platform_manifest", "installation_image"]):
        return "system_profile"
    if any(k in s for k in ["signature", "apksig", "verify_bytes", "verify_snapshot"]):
        return "signature"
    if any(k in s for k in ["neighbors", "visible_packages", "owner_of"]):
        return "neighbors"
    if any(k in s for k in ["package/", "zip/", "axml", "manifest", "resource_table", "inspection", "doctor", "admission_check", "miniz_oxide", "sha2"]):
        return "package/zip"
    if any(k in s for k in ["binder", "servicemanager", "context_transport", "parcel"]):
        return "binder"
    if any(k in s for k in ["angle", "egl", "gles", "metal", "surface_flinger", "surfaceflinger", "graphics_allocator", "presenter"]):
        return "graphics/angle"
    if any(k in s for k in ["aether-window", "android_window", "appkit"]):
        return "window"
    if any(k in s for k in ["app_worker", "linux-launch", "libart", "art/", "bionic"]):
        return "ART/worker"
    if any(k in s for k in ["direct_domain", "binder_services", "binder_grants", "binder_policy", "volume", "app_snapshot", "boot_files", "role_apex"]):
        return "QGK/services"
    if any(k in s for k in ["regime", "visual", "container", "external", "startup", "catalog"]):
        return "CLI/session"
    return "other"


def parse_size_to_bytes(val: str) -> int:
    m = re.match(r"^\s*([0-9.]+)\s*([BKMGT]?)(?:i?B)?\s*$", val)
    if not m:
        return 0
    num = float(m.group(1))
    unit = m.group(2)
    mult = {"": 1, "B": 1, "K": 1024, "M": 1024**2, "G": 1024**3, "T": 1024**4}[unit]
    return int(num * mult)


def host_snapshot():
    def cmd_out(cmd):
        return subprocess.run(cmd, capture_output=True, text=True).stdout.strip()

    mp = cmd_out(["memory_pressure"])
    free_pct = next((l.strip() for l in mp.splitlines() if "free percentage" in l), "")
    return {
        "memory_pressure": free_pct,
        "swap": cmd_out(["sysctl", "-n", "vm.swapusage"]),
        "power": cmd_out(["pmset", "-g", "batt"]).replace("\n", " | "),
        "disk": cmd_out(["df", "-h", "/System/Volumes/Data"]).splitlines()[-1],
    }


_TIMES = r"^bench startup_ns=([0-9]{1,19}) shutdown_ns=([0-9]{1,19})"
_TERMINAL = re.compile(_TIMES + r"\r?\n?\Z", re.MULTILINE)
_EMBEDDED = re.compile(_TIMES + r"\r?$", re.MULTILINE)


def parse_bench(text: str, *, terminal=False) -> dict:
    # zephyr_z00 passes merged streams. For comparisons the caller passes
    # stdout alone and requires the closing record, even after other logs.
    res = {}
    m = (_TERMINAL if terminal else _EMBEDDED).search(text)
    if m:
        startup, shutdown = map(int, m.groups())
        if 0 < startup < 2**63 and shutdown < 2**63:
            res["startup_ms"] = startup / 1e6
            res["shutdown_ms"] = shutdown / 1e6
    m = re.search(r"bench phases_ns (.+)", text)
    if m:
        fields = m.group(1).split()
        if len(fields) != 9:
            raise ValueError("invalid bench phases")
        vals = [int(x) / 1e6 for x in fields]
        keys = ["prep", "svcs", "spawn", "art", "attach", "finA", "fin2act", "a2fr", "f2mt"]
        res["phases_ms"] = dict(zip(keys, vals))
    m = re.search(r"bench memory (.+)", text)
    if m:
        fields = m.group(1).split()
        if len(fields) != 7:
            raise ValueError("invalid bench memory")
        vals = [None if i == 2 and x == "na" else int(x) for i, x in enumerate(fields)]
        res.update(
            {
                "peak_mib": vals[0] / (1024 * 1024),
                "idle_mib": vals[1] / (1024 * 1024),
                "shared_idle_mib": None if vals[2] is None else vals[2] / (1024 * 1024),
                "peak_procs": vals[3],
                "peak_threads": vals[4],
                "idle_procs": vals[5],
                "idle_threads": vals[6],
            }
        )
    m = re.search(r"bench fds (\d+) (\d+) (\d+) (\d+) (\d+)", text)
    if m:
        res.update(
            {
                "fds_max": int(m.group(1)),
                "fds_peak": int(m.group(2)),
                "fds_idle": int(m.group(3)),
                "samples_ok": int(m.group(4)),
                "samples_total": int(m.group(5)),
            }
        )
    m = re.search(r"pressão inicial (\S+) · energia ao fim lowpowermode=(\d+)", text)
    if m:
        res["pressure"] = m.group(1)
        res["lowpowermode"] = int(m.group(2))
    m = re.search(r"bench · quickcore · (\S+ \(build \d+\))", text)
    if m:
        res["build"] = m.group(1)
    paths = re.finditer(r"^evidência ([^\r\n]+)\r?$", text, re.MULTILINE)
    path = next(paths, None)
    if path is not None and next(paths, None) is None:
        res["evidence_dir"] = path[1]
    procs = []
    for line in text.splitlines():
        pm = re.match(
            r"\s+(\d+)\s+([0-9.]+)\s+([0-9.]+)\s+([0-9.]+)\s+([0-9.]+)\s+(\d+)\s+/(\d+)\s+(\d+)\s+/(\d+)\s+(.+)$",
            line,
        )
        if pm:
            procs.append(
                {
                    "pid": int(pm.group(1)),
                    "peak_mib": float(pm.group(2)),
                    "at_total_peak_mib": float(pm.group(3)),
                    "idle_mib": float(pm.group(4)),
                    "rss_idle_mib": float(pm.group(5)),
                    "threads_peak": int(pm.group(6)),
                    "threads_idle": int(pm.group(7)),
                    "fds_peak": int(pm.group(8)),
                    "fds_idle": int(pm.group(9)),
                    "role": pm.group(10).strip(),
                }
            )
    res["procs"] = procs
    return res


def get_descendants(root_pid: int):
    """Return [(pid, ppid, comm_args)] for root_pid and all descendants."""
    out = subprocess.run(
        ["ps", "-axo", "pid=,ppid=,command="], capture_output=True, text=True
    ).stdout
    children = defaultdict(list)
    cmds = {}
    for line in out.splitlines():
        parts = line.strip().split(None, 2)
        if len(parts) < 3:
            continue
        pid, ppid, cmd = int(parts[0]), int(parts[1]), parts[2]
        children[ppid].append(pid)
        cmds[pid] = cmd
    tree = []
    queue = [(root_pid, 0)]
    seen = set()
    while queue:
        pid, ppid = queue.pop(0)
        if pid in seen or pid not in cmds:
            continue
        seen.add(pid)
        tree.append((pid, ppid, cmds[pid]))
        for c in children.get(pid, []):
            queue.append((c, pid))
    return tree


def label_process(pid: int, root_pid: int, cmd: str) -> str:
    if pid == root_pid:
        return "aether (CLI)"
    if "aether-window" in cmd:
        return "aether-window"
    if "angle_display" in cmd:
        return "angle_display"
    if "check-policy" in cmd:
        return "check-policy"
    if "binder-service-manager" in cmd:
        return "servicemanager"
    if "graphics-allocator" in cmd:
        return "graphics-allocator"
    if "vold" in cmd:
        return "vold"
    if "installd" in cmd:
        return "installd"
    if "linux-launch dex-high-heap" in cmd:
        return "aether (app/ART)"
    if "background-session" in cmd:
        return "background-session"
    return Path(cmd.split()[0]).name


def parse_vmmap_summary(text: str) -> dict:
    res = {"regions": [], "footprint_bytes": 0, "footprint_peak_bytes": 0, "malloc_large_empty": {}}
    m = re.search(r"Physical footprint:\s+([0-9.]+[BKMGT]?)", text)
    if m:
        res["footprint_bytes"] = parse_size_to_bytes(m.group(1))
    m = re.search(r"Physical footprint \(peak\):\s+([0-9.]+[BKMGT]?)", text)
    if m:
        res["footprint_peak_bytes"] = parse_size_to_bytes(m.group(1))
    in_table = False
    for line in text.splitlines():
        if line.strip().startswith("REGION TYPE") or line.strip().startswith("Region Type"):
            in_table = True
            continue
        if in_table:
            if line.strip().startswith("=====") or line.strip().startswith("MALLOC ZONE"):
                in_table = False
                continue
            rm = re.match(
                r"^([A-Za-z0-9_() .+/*,-]+?)\s+([0-9.]+[BKMGT]?)\s+([0-9.]+[BKMGT]?)\s+([0-9.]+[BKMGT]?)\s+([0-9.]+[BKMGT]?)\s+([0-9.]+[BKMGT]?)\s+([0-9.]+[BKMGT]?)\s+([0-9.]+[BKMGT]?)\s+(\d+)",
                line,
            )
            if rm:
                name = rm.group(1).strip()
                row = {
                    "type": name,
                    "virtual": parse_size_to_bytes(rm.group(2)),
                    "resident": parse_size_to_bytes(rm.group(3)),
                    "dirty": parse_size_to_bytes(rm.group(4)),
                    "swapped": parse_size_to_bytes(rm.group(5)),
                    "reclaimable": parse_size_to_bytes(rm.group(6)),
                    "count": int(rm.group(9)),
                }
                res["regions"].append(row)
                if name == "Malloc Large (empty)":
                    res["malloc_large_empty"] = row
    return res


def parse_footprint(text: str) -> dict:
    res = {"raw_head": "\n".join(text.splitlines()[:45]), "categories": []}
    for line in text.splitlines():
        m = re.match(r"^\s*([A-Za-z0-9_() ./+-]+?)\s{2,}(\d+)\s+(\d+)\s+(\d+)\s+(\d+)", line)
        if m:
            res["categories"].append(
                {
                    "category": m.group(1).strip(),
                    "dirty": int(m.group(2)),
                    "clean": int(m.group(3)),
                    "reclaimable": int(m.group(4)),
                    "regions": int(m.group(5)),
                }
            )
    return res


def demangle_batch(names: list[str]) -> dict[str, str]:
    unique = sorted({n for n in names if n and n.startswith("_R") or n.startswith("_Z")})
    if not unique:
        return {}
    p = subprocess.run(["c++filt"], input="\n".join(unique) + "\n", capture_output=True, text=True)
    out = p.stdout.splitlines()
    if len(out) == len(unique):
        return {k: v.strip() for k, v in zip(unique, out)}
    return {}


def parse_heap_summary(text: str) -> dict:
    m_live = re.search(r"All zones:\s+(\d+)\s+nodes malloced\s+-\s+Sizes:\s+(.+)", text)
    top_sizes = []
    nodes = 0
    if m_live:
        nodes = int(m_live.group(1))
        for tok in m_live.group(2).split()[:20]:
            sm = re.match(r"([0-9.]+[A-Z]*)\[(\d+)\]", tok)
            if sm:
                top_sizes.append({"size": sm.group(1), "count": int(sm.group(2))})
    m_tot = re.search(
        r"TOTAL\s+([0-9.]+[BKMGT]?)\s+([0-9.]+[BKMGT]?)\s+([0-9.]+[BKMGT]?)\s+([0-9.]+[BKMGT]?)\s+(\d+)\s+([0-9.]+[BKMGT]?)\s+([0-9.]+[BKMGT]?)\s+(\d+%)",
        text,
    )
    zone = {}
    if m_tot:
        zone = {
            "virtual": parse_size_to_bytes(m_tot.group(1)),
            "resident": parse_size_to_bytes(m_tot.group(2)),
            "dirty": parse_size_to_bytes(m_tot.group(3)),
            "swapped": parse_size_to_bytes(m_tot.group(4)),
            "nodes": int(m_tot.group(5)),
            "allocated": parse_size_to_bytes(m_tot.group(6)),
            "frag": parse_size_to_bytes(m_tot.group(7)),
            "frag_pct": m_tot.group(8),
        }
    return {"nodes": nodes, "top_sizes": top_sizes, "zone": zone}


def parse_sample_file(path: Path) -> dict:
    """Parse macOS `sample` Call graph into a folded-stack list and tree stats."""
    if not path.is_file():
        return {"total_samples": 0, "folded": [], "top_self": []}
    lines = path.read_text(errors="replace").splitlines()
    in_graph = False
    folded_counts = defaultdict(int)
    self_counts = defaultdict(int)
    total_samples = 0
    stack2 = []
    entries = []
    for line in lines:
        if line.startswith("Call graph:"):
            in_graph = True
            entries = []
            continue
        if in_graph:
            if line.startswith("Total number in stack") or line.startswith("Binary Images:"):
                break
            m = re.match(r"^(\s+[+!:|]*)\s*(\d+)\s+(.+)$", line)
            if not m:
                continue
            indent = len(m.group(1))
            count = int(m.group(2))
            rest = m.group(3).strip()
            lm = re.search(r"([A-Za-z0-9_./-]+\.(?:rs|c|h|cc|cpp|swift|m)):(\d+)", rest)
            loc = f"{lm.group(1)}:{lm.group(2)}" if lm else ""
            mm = re.search(r"\(in ([^)]+)\)", rest)
            mod = mm.group(1) if mm else ""
            fn = re.split(r"\s+\(in ", rest, 1)[0].strip()
            if fn.startswith("Thread_"):
                total_samples += count
            entries.append((indent, count, fn, mod, loc))
    demangled = demangle_batch([fn for _, _, fn, _, _ in entries])
    for i, (indent, count, fn, mod, loc) in enumerate(entries):
        if fn.startswith("Thread_"):
            stack2 = []
            continue
        dfn = demangled.get(fn, fn)
        while stack2 and stack2[-1][0] >= indent:
            stack2.pop()
        stack2.append((indent, count, dfn, mod, loc))
        next_indent = entries[i + 1][0] if i + 1 < len(entries) and not entries[i + 1][2].startswith("Thread_") else -1
        if next_indent <= indent:
            # Leaf in sampled stack
            path_key = ";".join(f"{f}|{lo or mo}" for _, _, f, mo, lo in stack2)
            folded_counts[path_key] += count
            self_counts[(dfn, mod, loc)] += count
    top_self = sorted(
        [
            {
                "fn": fn,
                "module": mod,
                "loc": loc,
                "self_samples": c,
                "subsystem": classify_subsystem(f"{fn} {mod} {loc}"),
            }
            for (fn, mod, loc), c in self_counts.items()
        ],
        key=lambda x: x["self_samples"],
        reverse=True,
    )[:80]
    folded = [
        {"stack": k, "samples": v}
        for k, v in sorted(folded_counts.items(), key=lambda x: x[1], reverse=True)[:400]
    ]
    return {"total_samples": total_samples, "top_self": top_self, "folded": folded}


def resolve_atos(exe: str, load_addr: str, addrs: list[str]) -> dict:
    """Resolve raw return addresses with macOS `atos` (exact file:line when debuginfo exists)."""
    if not addrs or not Path(exe).is_file():
        return {}
    mapping = {}
    chunk = 200
    for i in range(0, len(addrs), chunk):
        batch = addrs[i : i + chunk]
        p = subprocess.run(
            ["atos", "-o", exe, "-l", load_addr] + batch,
            capture_output=True,
            text=True,
        )
        out = p.stdout.splitlines()
        if len(out) == len(batch):
            for addr, sym in zip(batch, out):
                mapping[addr] = sym.strip()
    return mapping


def parse_alloc_jsonl(path: Path, t0_bench_phase_ns: int = 0) -> dict:
    if not path.is_file():
        return {}
    meta = {}
    stacks = {}
    events_alloc = {}
    stack_stats = defaultdict(
        lambda: {"alloc_bytes": 0, "alloc_count": 0, "free_bytes": 0, "free_count": 0, "live_bytes": 0, "live_count": 0, "peak_bytes": 0}
    )
    samples = []
    survivors_raw = []
    exit_info = {}
    all_addrs = set()
    with path.open() as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                ev = json.loads(line)
            except json.JSONDecodeError:
                continue
            kind = ev.get("ev")
            if kind == "meta":
                meta = ev
            elif kind == "stack":
                frames = ev.get("frames", [])
                stacks[ev["id"]] = frames
                all_addrs.update(frames)
            elif kind == "alloc":
                sid = ev["sid"]
                sz = ev["sz"]
                events_alloc[ev["id"]] = (sid, sz, ev["t_ns"])
                st = stack_stats[sid]
                st["alloc_bytes"] += sz
                st["alloc_count"] += 1
                st["live_bytes"] += sz
                st["live_count"] += 1
                if st["live_bytes"] > st["peak_bytes"]:
                    st["peak_bytes"] = st["live_bytes"]
            elif kind == "free":
                sid = ev["sid"]
                sz = ev["sz"]
                st = stack_stats[sid]
                st["free_bytes"] += sz
                st["free_count"] += 1
                st["live_bytes"] = max(0, st["live_bytes"] - sz)
                st["live_count"] = max(0, st["live_count"] - 1)
            elif kind == "sample":
                samples.append(
                    {
                        "t_ms": (ev["t_ns"] - meta.get("t0_ns", ev["t_ns"])) / 1e6,
                        "live": ev["live"],
                        "peak": ev["peak"],
                        "alloc": ev["alloc"],
                        "free": ev["free"],
                        "count": ev["count"],
                    }
                )
            elif kind == "survivor":
                survivors_raw.append(ev)
            elif kind == "exit":
                exit_info = ev

    resolved = resolve_atos(meta.get("exe", ""), meta.get("load_addr", "0x0"), sorted(all_addrs))
    raw_fns = [v.split(" (in ", 1)[0].strip() for v in resolved.values()]
    demangled = demangle_batch(raw_fns)
    resolved_stacks = {}
    for sid, frames in stacks.items():
        syms = []
        for a in frames:
            raw = resolved.get(a, a)
            lm = re.search(r"\(([^():]+):(\d+)\)", raw)
            loc = f"{lm.group(1)}:{lm.group(2)}" if lm else ""
            raw_fn = raw.split(" (in ", 1)[0].strip()
            fn = demangled.get(raw_fn, raw_fn)
            syms.append({"addr": a, "fn": fn, "loc": loc, "raw": f"{fn} {loc}"})
        resolved_stacks[sid] = syms

    # Compute survivors at T8 (if startup_ms known via caller) and at exit.
    survivors_by_stack = defaultdict(lambda: {"bytes": 0, "count": 0, "min_t_ms": 1e9, "max_t_ms": 0.0})
    t0 = meta.get("t0_ns", 0)
    for sv in survivors_raw:
        sid = sv["sid"]
        item = survivors_by_stack[sid]
        item["bytes"] += sv["sz"]
        item["count"] += 1
        t_ms = (sv["t_ns"] - t0) / 1e6
        item["min_t_ms"] = min(item["min_t_ms"], t_ms)
        item["max_t_ms"] = max(item["max_t_ms"], t_ms)

    top_alloc_stacks = []
    for sid, st in sorted(stack_stats.items(), key=lambda kv: kv[1]["alloc_bytes"], reverse=True)[:120]:
        frames = resolved_stacks.get(sid, [])
        # Pick deepest aether frame (excluding allocator/panic/std plumbing) for subsystem classification
        aether_frames = [
            fr for fr in frames
            if "aether::" in fr["fn"] and "alloc_profile" not in fr["fn"]
        ]
        first_aether = aether_frames[0] if aether_frames else (frames[0] if frames else {"fn": "?", "loc": "", "raw": ""})
        top_alloc_stacks.append(
            {
                "sid": sid,
                "subsystem": classify_subsystem(" ".join(fr["raw"] for fr in aether_frames[:4])),
                "top_fn": first_aether["fn"],
                "top_loc": first_aether["loc"],
                "frames": frames[:16],
                "alloc_bytes": st["alloc_bytes"],
                "alloc_count": st["alloc_count"],
                "free_bytes": st["free_bytes"],
                "free_count": st["free_count"],
                "live_bytes_end": st["live_bytes"],
                "live_count_end": st["live_count"],
                "peak_bytes": st["peak_bytes"],
                "survivor_bytes": survivors_by_stack[sid]["bytes"],
                "survivor_count": survivors_by_stack[sid]["count"],
            }
        )

    buckets = []
    for i, b in enumerate(exit_info.get("buckets", [])):
        buckets.append({"label": BUCKET_LABELS[i] if i < len(BUCKET_LABELS) else f"b{i}", **b})

    # Downsample time series cleanly to <=250 points keeping local peaks.
    if len(samples) > 250:
        step = max(1, len(samples) // 250)
        compact = []
        for i in range(0, len(samples), step):
            chunk = samples[i : i + step]
            peak_pt = max(chunk, key=lambda x: x["live"])
            compact.append(peak_pt)
        if compact[-1] != samples[-1]:
            compact.append(samples[-1])
        samples = compact

    return {
        "meta": meta,
        "exit": exit_info,
        "buckets": buckets,
        "samples": samples,
        "top_alloc_stacks": top_alloc_stacks,
        "survivor_total_bytes": sum(sv["sz"] for sv in survivors_raw),
        "survivor_total_count": len(survivors_raw),
    }


# Lab excerpts, not a replay of the Admin gate reader. Each journal gets its
# own prefix so high Binder traffic cannot displace the activation sample.
JOURNAL_BYTES = 4 << 20
REGIME_BYTES = 64 << 10
LINE_BYTES = 4096
SAMPLE_ROWS = 250
SERVICE_CHARS = 256 << 10
SERVICE_ROWS = 100
SERVICES = ("surfaceflinger", "angle", "power", "audio")
_SERVICE = re.compile(r"^(surfaceflinger|power|audio):|^(angle)", re.MULTILINE)
MARKS = {"session.prepare", "session.core.collected", "activity.authorized",
         "environment.admitted", "storage.admitted", "storage.revoked", "angle.request",
         "angle.withdrawn", "zygote.boot_completed", "qgk.snapshot"}
GATES = {"power.health.notifications", "power.suspend.blockers"}
LABEL = re.compile(r"[a-zA-Z0-9._/-]{1,127}")
_BINDER = re.compile(
    r"(?P<kind>binder-(?:offer|first|interest)) us=(?P<us>[0-9]{1,20}) pid=(?P<pid>[0-9]{1,10})"
    r"(?: role=(?P<role>[a-zA-Z0-9._:-]{1,127}))? name=(?P<name>[a-zA-Z0-9._/-]{1,127})"
    r"(?: code=(?P<code>[0-9]{1,10}))?(?: since_offer_us=(?P<since>[0-9]{1,20}))?"
)


def evidence_path(record):
    # Only a development build launched by this collector can supply the path.
    path = Path(record.get("evidence_dir", ""))
    if (record.get("valid") and path.parent == (ROOT / "target/differential").resolve()
            and re.fullmatch(r"activity-[0-9a-f]{32}", path.name)):
        return path
    return None


def _binder(line):
    if not line.startswith("binder-"):
        return None
    match = _BINDER.fullmatch(line)
    if not match:
        raise ValueError
    kind, us, pid, role, name, code, since = match.groups()
    us, pid = int(us), int(pid)
    if (us >= 2**64 or not 0 < pid < 2**31
            or (role is None) != (kind == "binder-offer")
            or (code is None) != (kind == "binder-offer")
            or (since is not None) != (kind == "binder-first")
            or (since and int(since) > us) or (code and int(code) >= 2**32)):
        raise ValueError
    return {"kind": kind, "t_ms": us / 1000, "pid": pid, "role": role or "", "name": name,
            "code": int(code) if code else None, "since_offer_ms": int(since) / 1000 if since else None}


def _unique(items):
    row = dict(items)
    if len(row) != len(items):
        raise ValueError
    return row


def _activation(line):
    row = json.loads(line, object_pairs_hook=_unique)
    if not isinstance(row, dict):
        raise ValueError
    event, stamp = row.get("event"), row.get("monotonic_ns")
    if not isinstance(event, str) or not event or type(stamp) is not int or not 0 <= stamp < 2**64:
        raise ValueError
    # Only classify the declared event. State, ownership and completeness
    # require the Admin reader and cannot be inferred from a bounded excerpt.
    result = {"event": event if event in MARKS else "other", "monotonic_ns": str(stamp)}
    gate = row.get("gate")
    if event == "qgk.snapshot" and isinstance(gate, str) and gate in GATES:
        result["gate"] = gate
    return result


def _source():
    return {"status": "read", "invalid": 0, "omitted": 0, "truncated": False}


def _journal(stream, parse, info):
    rows = []
    skipping = False
    while info["bytes"] < JOURNAL_BYTES:
        chunk = stream.readline(min(LINE_BYTES + 1, JOURNAL_BYTES - info["bytes"]))
        if not chunk:
            break
        info["bytes"] += len(chunk)
        complete = chunk.endswith(b"\n")
        if skipping:
            skipping = not complete
            continue
        if len(chunk) > LINE_BYTES or not complete:
            info["invalid"] += 1
            skipping = not complete
            continue
        try:
            sample = parse(chunk[:-1].decode("utf-8"))
        except (ValueError, RecursionError):
            info["invalid"] += 1
            continue
        if sample is not None:
            if len(rows) < SAMPLE_ROWS:
                rows.append(sample)
            else:
                info["omitted"] += 1
    return rows


def _offers(stream, info):
    raw = stream.read(REGIME_BYTES)
    info["bytes"] = len(raw)
    manifest = json.loads(raw.decode("utf-8"), object_pairs_hook=_unique)
    if not isinstance(manifest, dict):
        raise ValueError
    names = manifest.get("facade_offers", manifest.get("offers"))
    if not isinstance(names, list) or any(not isinstance(n, str) or not LABEL.fullmatch(n) for n in names):
        raise ValueError
    info["omitted"] = max(0, len(names) - SAMPLE_ROWS)
    return names[:SAMPLE_ROWS]


def _read_source(directory, name, parse, sources):
    info = sources[name] = _source()
    info["bytes"] = 0
    if directory is None:
        info["status"] = "unavailable"
        return []
    try:
        flags = os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW
        with os.fdopen(os.open(name, flags, dir_fd=directory), "rb") as stream:
            before = os.fstat(stream.fileno())
            if not stat.S_ISREG(before.st_mode) or before.st_nlink != 1 or before.st_uid != os.geteuid():
                raise OSError
            if parse is None and before.st_size > REGIME_BYTES:
                info.update(status="oversize", truncated=True)
                return []
            rows = _offers(stream, info) if parse is None else _journal(stream, parse, info)
            after = os.stat(name, dir_fd=directory, follow_symlinks=False)
            if (not os.path.samestat(before, after) or before.st_size != after.st_size
                    or before.st_ctime_ns != after.st_ctime_ns or before.st_mtime_ns != after.st_mtime_ns):
                raise OSError
            info["truncated"] = bool(info["omitted"] or info["bytes"] < before.st_size)
            return rows
    except FileNotFoundError:
        info["status"] = "missing"
    except OSError:
        info["status"] = "unavailable"
    except (ValueError, RecursionError):
        info["status"] = "invalid"
    return []


def parse_binder_and_qgk(ev_dir: Path | None, stderr: str) -> dict:
    sources = {}
    directory = None
    if ev_dir is not None:
        try:
            directory = os.open(ev_dir, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
        except OSError:
            pass
    try:
        binder = _read_source(directory, "authority.stderr", _binder, sources)
        activations = _read_source(directory, "activation.jsonl", _activation, sources)
        offers = _read_source(directory, "regime.json", None, sources)
    finally:
        if directory is not None:
            os.close(directory)

    # communicate has already decoded stderr. Bound this *secondary* scan
    # in characters and retain only categories, never the diagnostic payload.
    info = sources["stderr"] = _source()
    info["chars"] = min(len(stderr), SERVICE_CHARS)
    info["truncated"] = len(stderr) > SERVICE_CHARS
    categories = []
    for match in _SERVICE.finditer(stderr, 0, info["chars"]):
        if len(categories) < SERVICE_ROWS:
            categories.append(match[1] or match[2])
        else:
            info["omitted"] += 1
            info["truncated"] = True
    return {"regime": {"facade_offers": offers}, "binder_events": binder,
            "activations": activations, "service_log_tail": categories, "sources": sources}


# These are disqualifiers, never content to copy into the public summary.
# The host's diagnostic stream can report a fatal guest exit even at rc 0.
_FATAL = re.compile(
    r"SIGABRT|Fatal signal |JNI DETECTED ERROR|JNI FATAL|Runtime aborting|FATAL EXCEPTION"
    r"|^Exception in thread |^linux: syscall pendente |fora do perfil"
    r"|^\s*\d\d-\d\d\s+\S+:\S+\s+\d+\s+\d+\s+F\s", re.MULTILINE
)


def bench_record(stdout: str, stderr: str, rc: int) -> dict:
    """Only the final stdout record is authoritative, as in cli/bench.rs."""
    try:
        result = parse_bench(stdout, terminal=True)
    except (ValueError, OverflowError):
        return {"rc": rc, "valid": False, "reason": "malformed_metrics"}
    result["rc"] = rc
    if rc:
        result["reason"] = "exit_status"
    elif _FATAL.search(stdout) or _FATAL.search(stderr):
        result["reason"] = "fatal_log"
    elif "startup_ms" not in result:
        result["reason"] = "invalid_terminal_record"
    result["valid"] = "reason" not in result
    return result


def profile_app(app_key: str, out_dir: Path, lab_home: Path | None) -> dict:
    pkg, home_kind, bt_min = APP_MAP[app_key]
    # A failed or skipped sampler must never inherit a previous run's files.
    out_dir = Path(tempfile.mkdtemp(prefix=f"{app_key}-", dir=out_dir))
    home = lab_home if home_kind == "lab" else PERSONAL_HOME
    env = os.environ.copy()
    env["HOME"] = str(home)
    env["ANDROID_HOME"] = ANDROID_HOME

    print(f"\n=== [{app_key}] 1/2 Uninstrumented baseline ({BASELINE_BIN.name}) ===", flush=True)
    p_base = subprocess.run(
        [str(BASELINE_BIN), "run", pkg, "--bench", "--regime", "quickcore"],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
    )
    base_bench = bench_record(p_base.stdout, p_base.stderr, p_base.returncode)
    print(
        f"  baseline: rc={p_base.returncode} T0->T8={base_bench.get('startup_ms', -1):.1f} ms "
        f"peak={base_bench.get('peak_mib', -1):.1f} idle={base_bench.get('idle_mib', -1):.1f} "
        f"procs={base_bench.get('idle_procs', -1)}",
        flush=True,
    )
    if p_base.returncode != 0:
        print(f"  baseline stderr: {(p_base.stderr or p_base.stdout).strip()[-400:]}", flush=True)
    time.sleep(1.0)

    # 2. Instrumented run with alloc-profile + sample + vmmap + footprint + heap
    print(f"=== [{app_key}] 2/2 Instrumented profile (bt_min={bt_min}) ===", flush=True)
    alloc_path = out_dir / f"{app_key}-cli-alloc.jsonl"
    cli_sample = out_dir / f"{app_key}-cli.sample"
    art_sample = out_dir / f"{app_key}-art.sample"
    angle_sample = out_dir / f"{app_key}-angle.sample"
    env_prof = env.copy()
    env_prof["AETHER_ALLOC_PROFILE"] = str(alloc_path)
    env_prof["AETHER_ALLOC_BT_MIN"] = str(bt_min)

    proc = subprocess.Popen(
        [str(PROFILE_BIN), "run", pkg, "--bench", "--regime", "quickcore", "-l"],
        cwd=ROOT,
        env=env_prof,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    cli_pid = proc.pid
    snapshots = {}
    sample_threads = {}
    completed = set()

    def run_sample(pid: int, dur: int, dest: Path):
        r = subprocess.run(
            ["sample", str(pid), str(dur), "1", "-file", str(dest)],
            capture_output=True,
            text=True,
        )
        if r.returncode == 0 and dest.is_file():
            completed.add(dest)
        else:
            print(f"  [sample pid={pid} -> {dest.name}] rc={r.returncode} err={r.stderr.strip()[:200]}", flush=True)

    def start_sample(pid, duration, dest):
        # Reserve the role before starting its thread. File creation is
        # asynchronous and two workers can have the same label.
        if dest not in sample_threads:
            thread = threading.Thread(target=run_sample, args=(pid, duration, dest))
            sample_threads[dest] = thread
            thread.start()

    # Sample CLI during startup (first 4–8 seconds depending on app).
    cli_dur = 4 if app_key in ("counter", "math", "notes") else 8
    start_sample(cli_pid, cli_dur, cli_sample)

    # Wait until the app worker and angle_display are alive and settled in idle.
    wait_s = (
        4.5
        if app_key in ("counter", "math", "notes")
        else (6.5 if app_key in ("files", "uptodown") else (10.5 if app_key == "vlc" else 15.0))
    )
    time.sleep(wait_s)
    if proc.poll() is None:
        from concurrent.futures import ThreadPoolExecutor
        tree = [
            (pid, parent, command, label_process(pid, cli_pid, command))
            for pid, parent, command in get_descendants(cli_pid)
        ]
        # Kick off ART and angle_display CPU sampling BEFORE running vmmap/footprint/heap across 8 PIDs.
        for pid, _, _, role in tree:
            if role == "aether (app/ART)":
                start_sample(pid, 2, art_sample)
            elif role == "angle_display":
                start_sample(pid, 2, angle_sample)

        def snap_one(item):
            pid, ppid, cmd, role = item
            vm_txt = subprocess.run(["vmmap", "-wide", "-summary", str(pid)], capture_output=True, text=True).stdout
            fp_txt = subprocess.run(["footprint", "-f", "bytes", str(pid)], capture_output=True, text=True).stdout
            hp_txt = subprocess.run(["heap", "-s", str(pid)], capture_output=True, text=True).stdout
            (out_dir / f"{app_key}-{pid}-{re.sub(r'[^a-zA-Z0-9]+', '_', role)}.vmmap.txt").write_text(vm_txt)
            return str(pid), {
                "pid": pid,
                "ppid": ppid,
                "role": role,
                "cmd": cmd[:180],
                "vmmap": parse_vmmap_summary(vm_txt),
                "footprint": parse_footprint(fp_txt),
                "heap": parse_heap_summary(hp_txt),
            }

        with ThreadPoolExecutor(max_workers=4) as ex:
            for k, v in ex.map(snap_one, tree):
                snapshots[k] = v

    stdout_txt, stderr_txt = proc.communicate(timeout=180)
    for t in sample_threads.values():
        t.join(timeout=15)

    def sample(path):
        if path in completed:
            return parse_sample_file(path)
        return {"total_samples": 0, "folded": [], "top_self": []}

    prof_bench = bench_record(stdout_txt, stderr_txt, proc.returncode)
    binder_qgk = parse_binder_and_qgk(evidence_path(prof_bench), stderr_txt)
    prof_bench.pop("evidence_dir", None)
    base_bench.pop("evidence_dir", None)

    print(
        f"  instrumented: rc={proc.returncode} T0->T8={prof_bench.get('startup_ms', -1):.1f} ms "
        f"peak={prof_bench.get('peak_mib', -1):.1f} idle={prof_bench.get('idle_mib', -1):.1f} "
        f"snaps={len(snapshots)}",
        flush=True,
    )
    if proc.returncode != 0:
        print(f"  instrumented stderr: {(stderr_txt or stdout_txt).strip()[-400:]}", flush=True)

    alloc_data = parse_alloc_jsonl(alloc_path)
    # Keep the raw attempt intact even when a pair is ineligible.
    return {
        "app": app_key,
        "raw_dir": out_dir.name,
        "pkg": pkg,
        "home_kind": home_kind,
        "bt_min": bt_min,
        "baseline": base_bench,
        "instrumented": prof_bench,
        "overhead_ms": (
            prof_bench["startup_ms"] - base_bench["startup_ms"]
            if prof_bench["valid"] and base_bench["valid"]
            else None
        ),
        "alloc": alloc_data,
        "snapshots": list(snapshots.values()),
        "cpu_cli": sample(cli_sample),
        "cpu_art": sample(art_sample),
        "cpu_angle": sample(angle_sample),
        "binder_qgk": binder_qgk,
    }


def setup_lab(lab_home: Path):
    """Install into the empty private home owned by this invocation."""
    env = os.environ.copy()
    env["HOME"] = str(lab_home)
    env["ANDROID_HOME"] = ANDROID_HOME
    gms = MICROG_SCRATCH / "com.google.android.gms-252432038.apk"
    vending = MICROG_SCRATCH / "com.android.vending-85222538.apk"
    for apk in [gms, vending, UPTODOWN_APK]:
        if apk.is_file():
            r = subprocess.run([str(BASELINE_BIN), "install", "--yes", str(apk)], cwd=ROOT, env=env, capture_output=True, text=True)
            print(f"lab install {apk.name}: rc={r.returncode}", flush=True)
    for perm in ["android.permission.MANAGE_EXTERNAL_STORAGE", "android.permission.WRITE_EXTERNAL_STORAGE"]:
        subprocess.run([str(BASELINE_BIN), "permission", "allow", "com.uptodown", perm], cwd=ROOT, env=env, capture_output=True, text=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--apps", default="counter,uptodown")
    ap.add_argument("--out", default="target/profile/aet206-run")
    args = ap.parse_args()

    out_dir = ROOT / args.out
    out_dir.mkdir(parents=True, exist_ok=True)
    apps = [a.strip() for a in args.apps.split(",") if a.strip()]

    bundle = {
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "env_before": host_snapshot(),
        "apps": {},
    }
    # The caller can run another capture concurrently. Never reset a
    # directory by convention or remove a previous capture's home.
    scratch = tempfile.TemporaryDirectory(prefix="aether-profile-") if "microg" in apps else None
    lab_home = Path(scratch.name) if scratch else None
    try:
        if lab_home is not None:
            setup_lab(lab_home)
        for app_key in apps:
            bundle["apps"][app_key] = profile_app(app_key, out_dir, lab_home)
            # Save incrementally after every app so progress is never lost.
            (out_dir / "bundle.json").write_text(json.dumps(bundle, indent=1))
    finally:
        if scratch:
            scratch.cleanup()
        bundle["env_after"] = host_snapshot()
        (out_dir / "bundle.json").write_text(json.dumps(bundle, indent=1))
        print(f"\nSaved {out_dir / 'bundle.json'}", flush=True)

    # Preserve independent results, then let the CLI reject an invalid pair.
    if any(item["overhead_ms"] is None for item in bundle["apps"].values()):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
