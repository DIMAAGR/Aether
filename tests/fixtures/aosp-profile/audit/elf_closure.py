#!/usr/bin/env python3
"""DT_NEEDED closure over the extracted reference image (system + APEX payloads).

usage: elfclosure.py AUDIT_DIR READELF PROJECTED_TSV out.json root=path ...
"""
import json, re, subprocess, sys
from pathlib import Path

audit, readelf, projected_tsv, out = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]), Path(sys.argv[4])
roots = [a.split("=", 1) for a in sys.argv[5:]]

def apex_name(d):
    b = (d / "apex_manifest.pb").read_bytes()
    # field 1, wire type 2
    assert b[0] == 0x0A
    n = b[1]
    return b[2:2 + n].decode()

index = {}   # soname -> list of guest paths
files = {}   # guest path -> host path
def add(guest_dir, host_dir):
    if not host_dir.is_dir():
        return
    for f in sorted(host_dir.iterdir()):
        if f.suffix == ".so" and f.is_file():
            g = f"{guest_dir}/{f.name}"
            files[g] = f
            index.setdefault(f.name, []).append(g)

add("/system/lib64", audit / "ref/system/lib64")
add("/system/system_ext/lib64", audit / "ref/system/system_ext/lib64")
add("/system/product/lib64", audit / "ref/system/product/lib64")
apexes = {}
for d in sorted((audit / "apex").iterdir()):
    name = apex_name(d)
    apexes[name] = d.name
    add(f"/apex/{name}/lib64", d / "p/lib64")
    for sub in ("bin",):
        for f in sorted((d / "p" / sub).glob("*")) if (d / "p" / sub).is_dir() else []:
            if f.is_file():
                files[f"/apex/{name}/{sub}/{f.name}"] = f
for f in sorted((audit / "ref/system/bin").glob("*")):
    if f.is_file() and not f.is_symlink():
        files[f"/system/bin/{f.name}"] = f

projected = {}
for line in projected_tsv.read_text().splitlines():
    if line.startswith("#") or not line.strip():
        continue
    cols = line.split()
    projected[cols[-1]] = cols[0]

cache = {}
def needed(g):
    if g not in cache:
        r = subprocess.run([readelf, "-d", "-W", str(files[g])], capture_output=True, text=True)
        cache[g] = re.findall(r"\(NEEDED\)\s+Shared library: \[([^\]]+)\]", r.stdout)
    return cache[g]

def pick(soname, parent):
    cands = index.get(soname, [])
    if not cands:
        return None
    # Prefer the same container as the parent, then /system, then the bionic runtime APEX.
    for pref in (parent.rsplit("/", 1)[0], "/system/lib64", "/apex/com.android.runtime/lib64"):
        for c in cands:
            if c.startswith(pref + "/"):
                return c
    return cands[0]

report = {"apexes": apexes, "roots": {}}
for label, root in roots:
    seen, missing, parent = {}, {}, {root: None}
    queue = [root]
    while queue:
        g = queue.pop(0)
        if g in seen:
            continue
        seen[g] = needed(g)
        for so in seen[g]:
            t = pick(so, g)
            if t is None:
                missing.setdefault(so, g)
                continue
            parent.setdefault(t, g)
            queue.append(t)
    libs = sorted(x for x in seen if x != root)
    report["roots"][label] = {
        "root": root,
        "libraries": len(libs),
        "projected": sorted(x for x in libs if x in projected),
        "not_projected": sorted(x for x in libs if x not in projected),
        "missing": missing,
        "edges": {k: v for k, v in seen.items()},
    }
    print(f"{label}: {len(libs)} libs, projected={len(report['roots'][label]['projected'])} "
          f"not_projected={len(report['roots'][label]['not_projected'])} missing={len(missing)}")
out.write_text(json.dumps(report, indent=1))
