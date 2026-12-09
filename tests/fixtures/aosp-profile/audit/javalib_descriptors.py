#!/usr/bin/env python3
"""Compare the Google module javalibs with the r1 API files by full JVM descriptor.

Each method, constructor and field of the r1 signature files (format 2.0) is
translated to its erased descriptor: java.lang types written without package,
nested classes resolved against the classes the javalibs and the platform
define, type variables erased to their first bound and varargs as arrays.
The result is checked against the members the Google DEX files define, and
the references from the other Google boot, system-server and APEX jars into
the module are checked against the r1 descriptors.

usage: javalib_descriptors.py AUDIT_DIR API_DIR OUT.json
"""
import collections, glob, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dexapi
from targets import MODULES, PLATFORM

audit, apidir, out = sys.argv[1], sys.argv[2], sys.argv[3]
PRIM = {"void": "V", "boolean": "Z", "byte": "B", "char": "C", "short": "S", "int": "I",
        "long": "J", "float": "F", "double": "D"}

def strip_annotations(s):
    out, i = [], 0
    while i < len(s):
        if s[i] == "@":
            m = re.match(r"@[\w.]+", s[i:])
            i += m.end()
            if i < len(s) and s[i] == "(":
                depth = 0
                while True:
                    depth += s[i] == "("; depth -= s[i] == ")"; i += 1
                    if depth == 0:
                        break
            continue
        out.append(s[i]); i += 1
    return " ".join("".join(out).split())

def split_top(s, sep=","):
    parts, depth, cur = [], 0, ""
    for ch in s:
        depth += ch == "<"; depth -= ch == ">"
        if ch == sep and depth == 0:
            parts.append(cur); cur = ""
        else:
            cur += ch
    if cur.strip():
        parts.append(cur)
    return [p.strip() for p in parts]

def erase_generics(t):
    out, depth = "", 0
    for ch in t:
        if ch == "<":
            depth += 1
        elif ch == ">":
            depth -= 1
        elif depth == 0:
            out += ch
    return out.strip()

def type_params(decl):
    """'<T extends a.B, R>' -> {'T': 'a.B', 'R': 'Object'}"""
    res = {}
    if not decl:
        return res
    for p in split_top(decl[1:-1]):
        m = re.match(r"(\w+)(?:\s+extends\s+(.+))?$", p)
        if m:
            bound = m.group(2).split("&")[0].strip() if m.group(2) else "Object"
            res[m.group(1)] = erase_generics(bound)
    return res

class Resolver:
    def __init__(self, known):
        self.known = known  # set of internal names 'a/b/C$D'

    def cls(self, name, ctx_pkg, ctx_cls):
        if "." not in name:
            for cand in (f"{ctx_cls}${name}" if ctx_cls else None, f"{ctx_pkg}/{name}", f"java/lang/{name}"):
                if cand and cand in self.known:
                    return cand
            return f"java/lang/{name}"
        parts = name.split(".")
        for k in range(len(parts) - 1, 0, -1):
            cand = "/".join(parts[:k]) + "/" + "$".join(parts[k:])
            if cand in self.known:
                return cand
        # Java naming convention: the first capitalized segment starts the class.
        k = next((i for i, p in enumerate(parts) if p[:1].isupper()), len(parts) - 1)
        return "/".join(parts[:k]) + "/" + "$".join(parts[k:])

    def desc(self, t, tvars, ctx_pkg, ctx_cls):
        t = erase_generics(strip_annotations(t)).replace("final ", "").strip()
        dims = 0
        if t.endswith("..."):
            t, dims = t[:-3].strip(), 1
        while t.endswith("[]"):
            t, dims = t[:-2].strip(), dims + 1
        if t in PRIM:
            base = PRIM[t]
        elif t in tvars:
            return "[" * dims + self.desc(tvars[t], {}, ctx_pkg, ctx_cls)
        elif t == "?":
            base = "Ljava/lang/Object;"
        else:
            base = f"L{self.cls(t, ctx_pkg, ctx_cls)};"
        return "[" * dims + base

def parse_api(prefix, resolver):
    """internal class name -> set of (kind, name, descriptor)"""
    api = collections.defaultdict(set)
    for f in sorted(glob.glob(f"{apidir}/{prefix}*.txt")):
        pkg = cls = None
        ctvars = {}
        for line in open(f):
            m = re.match(r"^package (\S+) \{", line)
            if m:
                pkg = m.group(1).replace(".", "/"); continue
            m = re.match(r"^  (.*?)\b(class|interface|enum|@interface) ([\w.]+)(<.*?>)?(?: extends| implements| \{)", line)
            if m and pkg:
                cls = f"{pkg}/{m.group(3).replace('.', '$')}"
                ctvars = type_params(m.group(4))
                api[cls].add(("C", "", ""))
                continue
            m = re.match(r"^    (method|ctor|field|enum_constant) (.*);(?: //.*)?$", line)
            if not (m and cls):
                continue
            kind, rest = m.groups()
            rest = strip_annotations(rest)
            rest = re.split(r"\s+throws\s+", rest)[0] if kind in ("method", "ctor") else rest
            if kind in ("field", "enum_constant"):
                decl = rest.split(" = ")[0].split()
                name, typ = decl[-1], " ".join(w for w in decl[:-1] if w not in
                                                ("public", "protected", "static", "final", "transient", "volatile", "deprecated"))
                if kind == "enum_constant":
                    typ = typ or cls.replace("/", ".").replace("$", ".")
                api[cls].add(("F", name, resolver.desc(typ, ctvars, pkg, cls)))
                continue
            head, params = rest.split("(", 1)
            params = params.rsplit(")", 1)[0]
            words = head.split()
            mtv = {}
            if "<" in head:
                g = re.search(r"(<.*>)\s+\S+\s+\S+$", head) if kind == "method" else re.search(r"(<.*>)\s+\S+$", head)
                if g:
                    mtv = type_params(g.group(1))
                    head = head.replace(g.group(1), " ")
                    words = head.split()
            tv = {**ctvars, **mtv}
            ps = "".join(resolver.desc(re.sub(r"\s+\w+$", "", p) if re.search(r"[\w>\]]\s+\w+$", p) and not p.endswith("...") else p,
                                        tv, pkg, cls) for p in split_top(params))
            if kind == "ctor":
                api[cls].add(("M", "<init>", f"({ps})V"))
            else:
                ret = words[-2]
                api[cls].add(("M", words[-1], f"({ps}){resolver.desc(ret, tv, pkg, cls)}"))
    return api

def load(paths):
    res = []
    for p in paths:
        for d in dexapi.load(p if p.startswith("/") else f"{audit}/{p}"):
            res.append((p, d))
    return res

OTHER_APEX = sorted(set(glob.glob(f"{audit}/apex/*/p/javalib/*.jar")))
platform = load(PLATFORM) + load(OTHER_APEX)
known = set()
for _, (dfn, _, _) in platform:
    known |= {c[1:-1] for c in dfn}
report = {}
for mod, (jars, prefix) in MODULES.items():
    mine = load(jars)
    defined = {}
    for p, (dfn, _, _) in mine:
        for c, info in dfn.items():
            defined[c[1:-1]] = (p.rsplit("/", 1)[1], info)
    resolver = Resolver(known | set(defined))
    api = parse_api(prefix, resolver)
    gdef = {c: {("C", "", "")} | {(k, r[1], r[2]) for k, r, _, _ in info["members"]} for c, (_, info) in defined.items()}
    absent = [{"class": c, "kind": k, "name": n, "descriptor": d}
              for c, ms in sorted(api.items()) for (k, n, d) in sorted(ms) if (k, n, d) not in gdef.get(c, set())]
    refs = collections.defaultdict(set)
    for p, (dfn, fields, methods) in platform:
        if any(p.endswith(j.rsplit("/", 1)[1]) for j in jars):
            continue
        for c, n, t in fields:
            if c[1:-1] in defined and c not in dfn:
                refs[("F", c[1:-1], n, t)].add(p.rsplit("/", 1)[1])
        for c, n, proto in methods:
            if c[1:-1] in defined and c not in dfn:
                refs[("M", c[1:-1], n, proto)].add(p.rsplit("/", 1)[1])
    outside = []
    for (k, c, n, d), users in sorted(refs.items()):
        if (k, n, d) in api.get(c, set()):
            continue
        defined_here = (k, n, d) in gdef.get(c, set())
        outside.append({"kind": k, "class": c, "name": n, "descriptor": d, "users": sorted(users),
                        "defined_in_google_class": defined_here})
    # Google members with hidden-API flag sdk that the r1 files do not list.
    OVERRIDES = {"equals", "hashCode", "toString", "describeContents", "writeToParcel", "createFromParcel",
                 "newArray", "onTransact", "asBinder", "close", "compareTo", "run", "accept", "apply", "test",
                 "execute", "onResult", "onError", "get", "iterator", "createService", "<clinit>"}
    extra = collections.Counter()
    extra_rest = []
    for c, (jar, info) in defined.items():
        for k, r, acc, flag in info["members"]:
            if flag != "sdk" or (k, r[1], r[2]) in api.get(c, set()):
                continue
            if "/jarjar/" in c or "ExternalSynthetic" in c or "$$" in c or r[1].startswith(("lambda$", "access$", "-$$")) \
                    or acc & 0x1000:
                extra["synthetic or jarjar"] += 1
            elif c not in api:
                extra["class outside the r1 API files"] += 1
            elif r[1] in OVERRIDES or (k == "F" and r[1] == "CREATOR"):
                extra["override or Parcelable boilerplate"] += 1
            elif acc & 0x2 or not acc & 0x5:
                extra["private or package-private member"] += 1
            else:
                extra["other"] += 1
                extra_rest.append({"class": c, "kind": k, "name": r[1], "descriptor": r[2], "access": acc})
    total = sum(len(v) - 1 for v in api.values())
    methods_api = [(c, n, dd) for c, ms in api.items() for (k, n, dd) in ms if k == "M" and dd.endswith(")V")]
    mutated = [(c, n, dd[:-1] + "I") for c, n, dd in methods_api]
    caught = sum(1 for c, n, dd in mutated if ("M", n, dd) not in gdef.get(c, set()))
    report_ctl = {"void_methods": len(mutated), "mutated_return_detected": caught}
    report[mod] = {"r1_api_members": total, "r1_api_absent_in_google": absent,
                   "external_refs": len(refs), "external_refs_outside_r1_api": outside,
                   "mutation_control": report_ctl,
                   "google_sdk_members_outside_r1": dict(extra), "google_sdk_other": extra_rest,
                   "kinds": collections.Counter(k for v in api.values() for (k, _, _) in v)}
    print(f"{mod}: r1_api_members={total} absent_in_google_by_descriptor={len(absent)} "
          f"external_refs={len(refs)} outside_r1_api_by_descriptor={len(outside)} "
          f"mutation_control={caught}/{len(mutated)} google_sdk_outside_r1={dict(extra)}")
    for x in absent[:20]:
        print("   absent", x["kind"], x["class"], x["name"], x["descriptor"])
    for x in outside:
        print("   ref", x["kind"], x["class"], x["name"], x["descriptor"], ",".join(x["users"]),
              "inherited-or-hidden" if not x["defined_in_google_class"] else "defined")
json.dump(report, open(out, "w"), indent=1)
