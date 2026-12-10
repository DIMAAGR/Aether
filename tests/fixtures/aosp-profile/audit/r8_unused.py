#!/usr/bin/env python3
"""Check R8 removals of the strict system server jars against hidden framework methods.

With the prebuilt SDK the R8 of service-permission, service-adservices and
service-sdksandbox sees only the API jars of the recipe (system-server android.jar
and the three -libraryjars). Upstream R8 also receives the framework, ext and core
platform implementation jars. With only the API, R8 could remove a program method
that overrides a hidden framework method, because it does not know the library
method exists.

For every instance method R8 removed from a class it kept (unused.txt), the check:
1. looks for a non-private instance method with the same name and parameter types
   in the Google implementation jars (filter, independent of the hierarchy);
2. for each hit, walks the supertypes of the class (program dex of the exported
   APEX, then the Google jars) and flags the method when a supertype declares it
   but the hierarchy known to our R8 (API jars) does not.
Classes R8 removed whole are counted apart: library knowledge does not make a
class reachable. A supertype that resolves nowhere is reported, not assumed.

Control: passing the Google jars also as --api (dex jars are read as dex) must
flag nothing, since R8 would then know every library method.

usage: r8_unused.py OUT.json --module NAME UNUSED_TXT PROGRAM_JAR [--module ...]
                    --google JAR... --api JAR... --program-lib JAR...
"""
import argparse, json, os, re, struct, sys, zipfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dexapi

PRIM = {"void": "V", "boolean": "Z", "byte": "B", "char": "C", "short": "S", "int": "I",
        "long": "J", "float": "F", "double": "D"}
ACC_PRIVATE, ACC_STATIC, ACC_CONSTRUCTOR = 0x2, 0x8, 0x10000


def descriptor(t):
    dims = t.count("[]")
    base = t.replace("[]", "")
    return "[" * dims + (PRIM.get(base) or "L" + base.replace(".", "/") + ";")


def params(proto):
    """Parameter part of a JVM method descriptor: '(IJ)V' -> '(IJ)'."""
    return proto[:proto.index(")") + 1]


def parse_unused(path):
    """Return (whole removed classes, {class: [(modifiers, name, params)]})."""
    whole, members, current = [], {}, None
    for line in open(path, encoding="utf-8"):
        line = line.rstrip("\n")
        if not line.strip():
            continue
        if not line.startswith(" "):
            if line.endswith(":"):
                current = "L" + line[:-1].replace(".", "/") + ";"
                members.setdefault(current, [])
            else:
                whole.append("L" + line.replace(".", "/") + ";")
                current = None
            continue
        if current is None or "(" not in line:
            continue  # fields cannot override
        head, args = line.strip().split("(", 1)
        words = head.split()
        name, mods = words[-1], set(words[:-2])
        args = args.rstrip(")")
        ptypes = [a.strip() for a in args.split(",")] if args.strip() else []
        members[current].append((sorted(mods), name, "(" + "".join(descriptor(a) for a in ptypes) + ")"))
    return whole, members


def dex_classes(jar):
    """{class: (super, [interfaces], {(name, params): access})} from every dex of a jar."""
    out = {}
    with zipfile.ZipFile(jar) as z:
        for n in sorted(z.namelist()):
            if not re.fullmatch(r"classes\d*\.dex", n):
                continue
            b = z.read(n)
            defined, _, _ = dexapi.parse(b)
            (_, _, type_ids_size, type_ids_off) = struct.unpack_from("<4I", b, 0x38)
            string_ids_off = struct.unpack_from("<I", b, 0x3C)[0]
            class_defs_size, class_defs_off = struct.unpack_from("<2I", b, 0x60)

            def type_name(i):
                s = struct.unpack_from("<I", b, type_ids_off + 4 * i)[0]
                return dexapi.mutf8(b, struct.unpack_from("<I", b, string_ids_off + 4 * s)[0])
            for k in range(class_defs_size):
                cidx, _, sup, ioff = struct.unpack_from("<4I", b, class_defs_off + 32 * k)
                cls = type_name(cidx)
                ifaces = []
                if ioff:
                    count = struct.unpack_from("<I", b, ioff)[0]
                    ifaces = [type_name(struct.unpack_from("<H", b, ioff + 4 + 2 * x)[0]) for x in range(count)]
                methods = {(m[1][1], params(m[1][2])): m[2] for m in defined[cls]["members"] if m[0] == "M"}
                out.setdefault(cls, (type_name(sup) if sup != 0xFFFFFFFF else None, ifaces, methods))
    return out


def class_file(b):
    """(class, super, [interfaces], {(name, params): access}) of a JVM class file."""
    if b[:4] != b"\xca\xfe\xba\xbe":
        raise ValueError("not a class file")
    count = struct.unpack_from(">H", b, 8)[0]
    pool, i, k = [None] * count, 10, 1
    while k < count:
        tag = b[i]
        if tag == 1:
            n = struct.unpack_from(">H", b, i + 1)[0]
            pool[k] = b[i + 3:i + 3 + n].decode("utf-8", "replace"); i += 3 + n
        elif tag in (7, 8, 16, 19, 20):
            pool[k] = ("ref", struct.unpack_from(">H", b, i + 1)[0]); i += 3
        elif tag in (3, 4, 9, 10, 11, 12, 17, 18):
            i += 5
        elif tag in (5, 6):
            i += 9; k += 1
        elif tag == 15:
            i += 4
        else:
            raise ValueError(f"constant pool tag {tag}")
        k += 1

    def cname(idx):
        return "L" + pool[pool[idx][1]] + ";" if idx else None
    _, this, sup, nif = struct.unpack_from(">4H", b, i)
    i += 8
    ifaces = [cname(struct.unpack_from(">H", b, i + 2 * x)[0]) for x in range(nif)]
    i += 2 * nif
    tables = []
    for _ in range(2):  # fields, then methods
        n = struct.unpack_from(">H", b, i)[0]; i += 2
        entries = []
        for _ in range(n):
            acc, ni, di, na = struct.unpack_from(">4H", b, i); i += 8
            for _ in range(na):
                i += 6 + struct.unpack_from(">I", b, i + 2)[0]
            entries.append((acc, pool[ni], pool[di]))
        tables.append(entries)
    methods = {(n, params(d)): acc | (ACC_CONSTRUCTOR if n in ("<init>", "<clinit>") else 0)
               for acc, n, d in tables[1]}
    return cname(this), cname(sup), ifaces, methods


def jar_classes(jar):
    """Class files of an API jar; a dex jar (the control run) is read as dex."""
    out = {}
    with zipfile.ZipFile(jar) as z:
        if any(re.fullmatch(r"classes\d*\.dex", n) for n in z.namelist()):
            return dex_classes(jar)
        for n in sorted(z.namelist()):
            if n.endswith(".class") and not n.startswith("META-INF/"):
                cls, sup, ifaces, methods = class_file(z.read(n))
                out.setdefault(cls, (sup, ifaces, methods))
    return out


def merge(tables):
    out = {}
    for t in tables:
        for k, v in t.items():
            out.setdefault(k, v)
    return out


def overridable(access):
    return not access & (ACC_PRIVATE | ACC_STATIC | ACC_CONSTRUCTOR)


def supertypes(cls, *worlds):
    """Every supertype reachable from cls in the first world that defines each type."""
    seen, stack, missing = [], [cls], []
    while stack:
        c = stack.pop()
        entry = next((w[c] for w in worlds if c in w), None)
        if entry is None:
            if c != cls:
                missing.append(c)
            continue
        sup, ifaces, _ = entry
        for s in ([sup] if sup else []) + ifaces:
            if s not in seen:
                seen.append(s); stack.append(s)
    return seen, missing


def declares(types, key, *worlds):
    hits = []
    for t in types:
        entry = next((w[t] for w in worlds if t in w), None)
        if entry and key in entry[2] and overridable(entry[2][key]):
            hits.append(t)
    return hits


def main():
    p = argparse.ArgumentParser()
    p.add_argument("out")
    p.add_argument("--module", nargs=3, action="append", required=True, metavar=("NAME", "UNUSED", "JAR"))
    p.add_argument("--google", nargs="+", required=True)
    p.add_argument("--api", nargs="+", required=True)
    p.add_argument("--program-lib", nargs="*", default=[])
    a = p.parse_args()

    google = merge(dex_classes(j) for j in a.google)
    api = merge(jar_classes(j) for j in a.api)
    libs = merge(dex_classes(j) for j in a.program_lib)
    by_key = {}
    for cls, (_, _, methods) in google.items():
        for key, acc in methods.items():
            if overridable(acc):
                by_key.setdefault(key, []).append(cls)

    report = dict(google=sorted(a.google), api=sorted(a.api), program_lib=sorted(a.program_lib),
                  google_classes=len(google), api_classes=len(api), modules={})
    flagged_total = 0
    for name, unused, jar in a.module:
        program = dex_classes(jar)
        whole, members = parse_unused(unused)
        removed = [(c, m) for c, ms in members.items() for m in ms]
        instance = [(c, m) for c, m in removed
                    if "static" not in m[0] and "private" not in m[0] and m[1] not in ("<init>", "<clinit>")]
        candidates, flagged, unresolved, absent = [], [], set(), []
        for cls, (mods, mname, ps) in instance:
            key = (mname, ps)
            if key not in by_key:
                continue
            candidates.append(dict(cls=cls, method=mname + ps, google=sorted(by_key[key])[:5]))
            if cls not in program:
                absent.append(cls)
                continue
            types, missing = supertypes(cls, program, libs, google)
            unresolved.update(missing)
            hidden = declares(types, key, program, libs, google)
            if not hidden:
                continue
            api_types, _ = supertypes(cls, program, libs, api)
            seen_by_r8 = declares(api_types, key, program, libs, api)
            if not seen_by_r8:
                flagged.append(dict(cls=cls, method=mname + ps, declared_in=hidden))
        flagged_total += len(flagged)
        report["modules"][name] = dict(
            unused=unused, program_jar=jar, whole_classes=len(whole), classes_with_removals=len(members),
            removed_methods=len(removed), removed_instance_methods=len(instance),
            name_and_params_in_google=len(candidates), class_absent_from_program=sorted(set(absent)),
            unresolved_supertypes=sorted(unresolved), flagged=flagged, candidates=candidates)
        print(f"{name}: {len(whole)} classes removed whole, {len(removed)} methods removed "
              f"({len(instance)} instance), {len(candidates)} share name and parameters with a Google "
              f"implementation method, {len(flagged)} override a method hidden from R8; "
              f"unresolved supertypes {len(unresolved)}, classes absent {len(set(absent))}")
    report["flagged"] = flagged_total
    with open(a.out, "w") as f:
        json.dump(report, f, indent=2, sort_keys=True)
        f.write("\n")
    print(f"flagged={flagged_total}")
    return 1 if flagged_total else 0


if __name__ == "__main__":
    sys.exit(main())
