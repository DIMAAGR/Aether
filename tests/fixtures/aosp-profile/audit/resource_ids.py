#!/usr/bin/env python3
"""Compare the com.android.internal.R constants of a framework.jar with resource tables.

Every int field of the R$<type> classes (styleable arrays excluded) falls in one
class: same identifier; the identifier names the same resource under another
entry of the table (staged public alias); no static value (assigned in <clinit>
or zero); identifier of another resource; absent.

usage: resource_ids.py framework.jar candidate.apk control.apk aapt2 dexdump

Fields without a static value are read from the const/sput pairs of <clinit>.
"""
import collections, os, re, struct, subprocess, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dexapi

jar, candidate, control, aapt2, dexdump = sys.argv[1:6]

def static_values(b, off):
    out = []
    n, i = dexapi.uleb(b, off)
    for _ in range(n):
        h = b[i]; i += 1
        t, a = h & 0x1F, h >> 5
        if t in (0x1C, 0x1D):
            raise ValueError("array or annotation in static values")
        if t in (0x1E, 0x1F):  # null, boolean: no payload
            out.append(None)
            continue
        size = a + 1
        v = int.from_bytes(b[i:i + size], "little", signed=t in (0x00, 0x02, 0x04, 0x06))
        i += size
        out.append(v & 0xFFFFFFFF if t == 0x04 else None)
    return out

R, unset = {}, []
with zipfile.ZipFile(jar) as z:
    for name in sorted(z.namelist()):
        if not re.fullmatch(r"classes\d*\.dex", name):
            continue
        b = z.read(name)
        (si, so, ti, to, _, _, fi, fo, _, _, ci, co) = struct.unpack_from("<12I", b, 0x38)
        string = lambda k: dexapi.mutf8(b, struct.unpack_from("<I", b, so + 4 * k)[0])
        types = [string(struct.unpack_from("<I", b, to + 4 * k)[0]) for k in range(ti)]
        for k in range(ci):
            cidx, _, _, _, _, _, data, sv = struct.unpack_from("<8I", b, co + 32 * k)
            c = types[cidx]
            if not c.startswith("Lcom/android/internal/R$") or not data:
                continue
            typ = c[len("Lcom/android/internal/R$"):-1]
            if typ == "styleable":
                continue
            sf, i = dexapi.uleb(b, data)
            for _ in range(3):
                _, i = dexapi.uleb(b, i)
            idx, fields = 0, []
            for _ in range(sf):
                d, i = dexapi.uleb(b, i); idx += d
                acc, i = dexapi.uleb(b, i)
                _, ftype, fname = struct.unpack_from("<HHI", b, fo + 8 * idx)
                fields.append((string(fname), types[ftype], acc))
            vals = static_values(b, sv) if sv else []
            for pos, (n, t, acc) in enumerate(fields):
                if t != "I":
                    continue
                v = vals[pos] if pos < len(vals) else None
                if v is None or v == 0:
                    unset.append((typ, n, "final" if acc & 0x10 else "not final"))
                else:
                    R[(typ, n)] = v

def clinit_values():
    """(type, name) -> value assigned by const + sput in com.android.internal.R$*.<clinit>."""
    text = subprocess.run([dexdump, "-d", jar], capture_output=True).stdout.decode("utf-8", "replace")
    values, inside, reg = {}, False, {}
    for line in text.splitlines():
        if "|[" in line:
            inside = bool(re.search(r"com\.android\.internal\.R\$\w+\.<clinit>:\(\)V", line))
            reg = {}
            continue
        if not inside:
            continue
        m = re.search(r"\|\w+: const(?:/high16|/4|/16)? (v\d+), #(?:int|float) \S+ // #([0-9a-f]+)", line)
        if m:
            v = int(m.group(2), 16)
            reg[m.group(1)] = v << 16 if "/high16" in line else v
            continue
        m = re.search(r"\|\w+: sput (v\d+), Lcom/android/internal/R\$(\w+);\.(\w+):I", line)
        if m and m.group(1) in reg:
            values[(m.group(2), m.group(3))] = reg[m.group(1)]
    return values

assigned = clinit_values()
for t, n, f in list(unset):
    if (t, n) in assigned:
        R[(t, n)] = assigned[(t, n)]
        print(f"assigned in <clinit>: R.{t}.{n} = {assigned[(t, n)]:#010x}")
unset = [u for u in unset if (u[0], u[1]) not in assigned]


def table(apk):
    text = subprocess.run([aapt2, "dump", "resources", apk], capture_output=True, text=True, check=True).stdout
    by_name, by_id, typ = collections.defaultdict(set), {}, None
    for line in text.splitlines():
        m = re.match(r"\s*type (\S+) id=", line)
        if m:
            typ = m.group(1).lstrip("^").replace("attr-private", "attr")
            continue
        m = re.match(r"\s*resource 0x([0-9a-f]{8}) (\S+)", line)
        if m and typ:
            key = (typ, re.sub(r"[.:]", "_", m.group(2).split("/", 1)[-1]))
            rid = int(m.group(1), 16)
            by_name[key].add(rid)
            by_id[rid] = key
    return by_name, by_id

def compare(label, apk):
    by_name, by_id = table(apk)
    counts, detail = collections.Counter(), collections.defaultdict(list)
    for key, v in sorted(R.items()):
        if v in by_name.get(key, ()):
            counts["same"] += 1
        elif key not in by_name:
            counts["absent"] += 1; detail["absent"].append((key, hex(v)))
        elif v in by_id and by_id[v] == key:
            counts["alias"] += 1
        elif v not in by_id:
            counts["id not in table (staged public alias)"] += 1
            detail["id not in table (staged public alias)"].append((key, hex(v), [hex(x) for x in by_name[key]]))
        else:
            counts["other resource"] += 1; detail["other resource"].append((key, hex(v), by_id[v]))
    unset_present = sum(1 for (t, n, _) in unset if (t, n) in by_name)
    print(f"{label}: fields={len(R) + len(unset)} with_value={len(R)} {dict(counts)} "
          f"without_static_value={len(unset)} (present in table: {unset_present})")
    for k, rows in detail.items():
        for r in rows:
            print(f"  {k}: {r}")
    return counts, detail

for t, n, f in unset:
    print(f"without value: R.{t}.{n} ({f})")
compare("control (Google framework-res)", control)
compare("candidate (AOSP r1 framework-res)", candidate)
