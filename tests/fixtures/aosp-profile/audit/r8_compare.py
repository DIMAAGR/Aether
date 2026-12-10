#!/usr/bin/env python3
"""Compare the R8 outputs of the build, the control rerun and the r1 library context.

Reads the r8-before snapshot and the r8-after rerun of r8_libraries.py. For each
module it checks that the control reproduces the build (dex, mapping, unused
list), then compares the r1-context output with the control: unused.txt entries,
mapping lines, and the dex as defined classes, members with access flags, the
referenced types, fields and methods, and the code of each method.

usage: r8_compare.py SNAPSHOT_DIR OUT.json
"""
import hashlib, io, json, os, re, struct, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dexapi


def sha(b):
    return hashlib.sha256(b).hexdigest()


WIDTH = [1] * 256
for lo, hi, w in ((0x02, 0x02, 2), (0x03, 0x03, 3), (0x05, 0x05, 2), (0x06, 0x06, 3), (0x08, 0x08, 2),
                  (0x09, 0x09, 3), (0x13, 0x13, 2), (0x14, 0x14, 3), (0x15, 0x16, 2), (0x17, 0x17, 3),
                  (0x18, 0x18, 5), (0x19, 0x1a, 2), (0x1b, 0x1b, 3), (0x1c, 0x1c, 2), (0x1f, 0x20, 2),
                  (0x22, 0x23, 2), (0x24, 0x26, 3), (0x29, 0x29, 2), (0x2a, 0x2c, 3), (0x2d, 0x3d, 2),
                  (0x44, 0x6d, 2), (0x6e, 0x72, 3), (0x74, 0x78, 3), (0x90, 0xaf, 2), (0xd0, 0xe2, 2),
                  (0xfa, 0xfb, 4), (0xfc, 0xfd, 3), (0xfe, 0xff, 2)):
    for op in range(lo, hi + 1):
        WIDTH[op] = w
# Opcode -> table of the index in the second code unit (dalvik bytecode formats 21c, 22c, 35c, 3rc).
INDEX = {0x1a: "string", 0x1c: "type", 0x1f: "type", 0x20: "type", 0x22: "type", 0x23: "type",
         0x24: "type", 0x25: "type", **{op: "field" for op in range(0x52, 0x6e)},
         **{op: "method" for op in (*range(0x6e, 0x73), *range(0x74, 0x79), 0xfa, 0xfb)},
         0xfe: "handle", 0xff: "proto", 0xfc: "callsite", 0xfd: "callsite"}


def tables(b):
    sids_size, sids_off, tids_size, tids_off = struct.unpack_from("<4I", b, 0x38)
    strings = [dexapi.mutf8(b, struct.unpack_from("<I", b, sids_off + 4 * k)[0]) for k in range(sids_size)]
    types = [strings[struct.unpack_from("<I", b, tids_off + 4 * k)[0]] for k in range(tids_size)]
    return strings, types


def code_items(b):
    """{method: normalized code}: registers, ins, outs, tries and the instructions with every
    string, type, field and method index replaced by what it names."""
    defined, fields, methods = dexapi.parse(b)
    strings, types = tables(b)
    resolve = {"string": lambda i: strings[i], "type": lambda i: types[i], "field": lambda i: fields[i],
               "method": lambda i: methods[i]}
    cds, cdo = struct.unpack_from("<2I", b, 0x60)
    out = {}
    for k in range(cds):
        data_off = struct.unpack_from("<I", b, cdo + 32 * k + 24)[0]
        if not data_off:
            continue
        i = data_off
        sf, i = dexapi.uleb(b, i); inf, i = dexapi.uleb(b, i); dm, i = dexapi.uleb(b, i); vm, i = dexapi.uleb(b, i)
        for _ in range(sf + inf):
            _, i = dexapi.uleb(b, i); _, i = dexapi.uleb(b, i)
        for count in (dm, vm):
            idx = 0
            for _ in range(count):
                d, i = dexapi.uleb(b, i); idx += d
                _, i = dexapi.uleb(b, i); co, i = dexapi.uleb(b, i)
                if not co:
                    continue
                regs, ins, outs, tries, _, size = struct.unpack_from("<4HII", b, co)
                u = struct.unpack_from(f"<{size}H", b, co + 16)
                insns, x = [], 0
                while x < size:
                    op = u[x] & 0xFF
                    if u[x] == 0x0100:
                        w = 4 + u[x + 1] * 2
                    elif u[x] == 0x0200:
                        w = 2 + u[x + 1] * 4
                    elif u[x] == 0x0300:
                        w = 4 + (u[x + 1] * (u[x + 2] | u[x + 3] << 16) + 1) // 2
                    else:
                        w = WIDTH[op]
                    unit = list(u[x:x + w])
                    if op == 0x1b and u[x] != 0x0300:  # const-string/jumbo: 32-bit index
                        unit = [unit[0], strings[unit[1] | unit[2] << 16]]
                    elif op in INDEX and u[x] not in (0x0100, 0x0200, 0x0300) and INDEX[op] in resolve:
                        unit[1] = resolve[INDEX[op]](unit[1])
                    insns.append(tuple(unit))
                    x += w
                if x != size:
                    raise ValueError(f"instruction decoding overran {methods[idx]}")
                out[methods[idx]] = (regs, ins, outs, tries, sha(repr(insns).encode()))
    return out


def dex_summary(b):
    defined, fields, methods = dexapi.parse(b)
    members = {(c, tuple(m[1]) if isinstance(m[1], tuple) else m[1], m[2]) for c, v in defined.items() for m in v["members"]}
    return dict(classes=set(defined), members=members, field_refs=set(fields), method_refs=set(methods),
                code=code_items(b))


def unused(text):
    entries, current = set(), None
    for line in text.splitlines():
        if not line.strip():
            continue
        if not line.startswith(" "):
            current = line.rstrip(":")
            entries.add((current, None) if not line.endswith(":") else (current, ":"))
        else:
            entries.add((current, line.strip()))
    return entries


def compare(a, b):
    out = {}
    for key in ("classes", "members", "field_refs", "method_refs"):
        out[key] = dict(only_control=sorted(map(str, a[key] - b[key])), only_r1=sorted(map(str, b[key] - a[key])))
    common = a["code"].keys() & b["code"].keys()
    changed = sorted(str(m) for m in common if a["code"][m] != b["code"][m])
    out["code_shape_changed"] = changed
    out["code_only_control"] = sorted(map(str, a["code"].keys() - b["code"].keys()))
    out["code_only_r1"] = sorted(map(str, b["code"].keys() - a["code"].keys()))
    return out


def main():
    snap, out_path = sys.argv[1], sys.argv[2]
    before = json.load(open(f"{snap}/r8-before/record.json"))
    after = json.load(open(f"{snap}/r8-after/record.json"))
    report = {"bootclasspath": after["bootclasspath"], "raise_jars": after["raise_jars"],
              "system_server_stubs_built": after["system_server_stubs_built"], "modules": {}}
    for name in before:
        bdir, adir = f"{snap}/r8-before/{name}", f"{snap}/r8-after/{name}"
        jar = zipfile.ZipFile(f"{bdir}/{name}.jar")
        built = {n: jar.read(n) for n in jar.namelist() if re.fullmatch(r"classes\d*\.dex", n)}
        built_unused = zipfile.ZipFile(f"{bdir}/proguard_usage.zip").read(f"{name}.impl/unused.txt").decode()
        built_map = open(f"{bdir}/proguard_dictionary", "rb").read()
        r = {}
        variants = {}
        for v in ("control", "upstream"):
            dex = {p: open(f"{adir}/{v}/dex/{p}", "rb").read() for p in sorted(os.listdir(f"{adir}/{v}/dex"))
                   if re.fullmatch(r"classes\d*\.dex", p)}
            variants[v] = dict(dex=dex, unused=open(f"{adir}/{v}/unused.txt").read(),
                               map=open(f"{adir}/{v}/proguard_dictionary", "rb").read())
        c, u = variants["control"], variants["upstream"]
        r["control_reproduces_build"] = dict(
            dex=c["dex"] == built, unused=c["unused"] == built_unused, mapping=c["map"] == built_map)
        r["r1_identical_to_control"] = dict(dex=u["dex"] == c["dex"], unused=u["unused"] == c["unused"],
                                            mapping=u["map"] == c["map"])
        ua, ub = unused(c["unused"]), unused(u["unused"])
        r["unused"] = dict(control=len(ua), r1=len(ub), only_control=sorted(map(str, ua - ub)),
                           only_r1=sorted(map(str, ub - ua)))
        ma, mb = set(c["map"].decode().splitlines()), set(u["map"].decode().splitlines())
        r["mapping"] = dict(only_control=sorted(l for l in ma - mb if not l.startswith("#")),
                            only_r1=sorted(l for l in mb - ma if not l.startswith("#")))
        sa = dex_summary(c["dex"]["classes.dex"])
        sb = dex_summary(u["dex"]["classes.dex"])
        if len(c["dex"]) != 1 or len(u["dex"]) != 1:
            raise ValueError("expected one classes.dex per output")
        r["dex"] = compare(sa, sb)
        r["dex"]["sha256"] = dict(control=sha(c["dex"]["classes.dex"]), r1=sha(u["dex"]["classes.dex"]),
                                  build=sha(built["classes.dex"]))
        report["modules"][name] = r
        d = r["dex"]
        print(f"{name}: control reproduces build {r['control_reproduces_build']}; "
              f"r1 identical {r['r1_identical_to_control']}")
        print(f"  unused: {len(r['unused']['only_control'])} only in control, {len(r['unused']['only_r1'])} only in r1")
        print(f"  mapping lines: {len(r['mapping']['only_control'])} only in control, {len(r['mapping']['only_r1'])} only in r1")
        for key in ("classes", "members", "field_refs", "method_refs"):
            print(f"  {key}: {len(d[key]['only_control'])} only in control, {len(d[key]['only_r1'])} only in r1")
        print(f"  code changed in {len(d['code_shape_changed'])} common methods; "
              f"{len(d['code_only_control'])} methods only in control, {len(d['code_only_r1'])} only in r1")
    with open(out_path, "w") as f:
        json.dump(report, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    main()
