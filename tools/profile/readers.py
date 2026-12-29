"""Local allocation journals from the CLI. Host tools stay in collect.py.

This reader accepts the original unversioned JSONL stream. Preserve the
bundle schema for earlier reports, including optional exit counters.
"""
import json
import re
from collections import defaultdict
from heapq import nlargest
from pathlib import Path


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


def _series(samples):
    # Preserve the historical grouping, including stable ties and the last
    # observation. The divisor is a target, not a strict point limit.
    step = len(samples) // 250
    if step < 2:
        return samples
    compact = [
        max(samples[i : i + step], key=lambda row: row["live"])
        for i in range(0, len(samples), step)
    ]
    if compact[-1] != samples[-1]:
        compact.append(samples[-1])
    return compact


def _symbols(meta, addresses, resolve, demangle):
    """One symbol record per selected address, including unresolved frames."""
    resolved = resolve(meta.get("exe", ""), meta.get("load_addr", "0x0"), addresses)
    raw_fns = {addr: raw.split(" (in ", 1)[0].strip() for addr, raw in resolved.items()}
    demangled = demangle(list(raw_fns.values()))
    symbols = {}
    for addr in addresses:
        raw = resolved.get(addr, addr)
        match = re.search(r"\(([^():]+):(\d+)\)", raw)
        loc = f"{match.group(1)}:{match.group(2)}" if match else ""
        raw_fn = raw_fns.get(addr, addr)
        fn = demangled.get(raw_fn, raw_fn)
        symbols[addr] = {"addr": addr, "fn": fn, "loc": loc, "raw": f"{fn} {loc}"}
    return symbols


def read_allocations(path: Path, *, resolve, demangle, classify) -> dict:
    if not path.is_file():
        return {}
    meta = {}
    stacks = {}
    stack_stats = defaultdict(
        lambda: {
            "alloc_bytes": 0, "alloc_count": 0, "free_bytes": 0, "free_count": 0,
            "live_bytes": 0, "live_count": 0, "peak_bytes": 0,
        }
    )
    samples = []
    survivors = defaultdict(lambda: {"bytes": 0, "count": 0})
    survivor_bytes = survivor_count = 0
    exit_info = {}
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
            elif kind == "alloc":
                sid = ev["sid"]
                sz = ev["sz"]
                # Keep the required fields, but never index every allocation
                # by ID. Free and survivor records already name their stack.
                if "id" not in ev:
                    raise KeyError("id")
                if "t_ns" not in ev:
                    raise KeyError("t_ns")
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
                if "t_ns" not in ev:
                    raise KeyError("t_ns")
                group = survivors[ev["sid"]]
                group["bytes"] += ev["sz"]
                group["count"] += 1
                survivor_bytes += ev["sz"]
                survivor_count += 1
            elif kind == "exit":
                exit_info = ev

    # Keep first-seen order at equal totals. A redefined stack uses its
    # final frames. Classification can depend on frames beyond the display.
    top = nlargest(120, stack_stats.items(), key=lambda pair: pair[1]["alloc_bytes"])
    addresses = sorted({addr for sid, _ in top for addr in stacks.get(sid, ())})
    symbols = _symbols(meta, addresses, resolve, demangle)
    top_alloc_stacks = []
    for sid, st in top:
        remaining = survivors.get(sid)
        frames = [symbols[addr] for addr in stacks.get(sid, ())]
        aether_frames = [
            fr for fr in frames
            if "aether::" in fr["fn"] and "alloc_profile" not in fr["fn"]
        ]
        first_aether = aether_frames[0] if aether_frames else (frames[0] if frames else {"fn": "?", "loc": "", "raw": ""})
        top_alloc_stacks.append(
            {
                "sid": sid,
                "subsystem": classify(" ".join(fr["raw"] for fr in aether_frames[:4])),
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
                "survivor_bytes": remaining["bytes"] if remaining else 0,
                "survivor_count": remaining["count"] if remaining else 0,
            }
        )

    buckets = []
    for i, b in enumerate(exit_info.get("buckets", [])):
        buckets.append({"label": BUCKET_LABELS[i] if i < len(BUCKET_LABELS) else f"b{i}", **b})

    return {
        "meta": meta,
        "exit": exit_info,
        "buckets": buckets,
        "samples": _series(samples),
        "top_alloc_stacks": top_alloc_stacks,
        "survivor_total_bytes": survivor_bytes,
        "survivor_total_count": survivor_count,
    }
