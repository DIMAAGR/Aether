#!/usr/bin/env python3
"""Compare Google module javalibs with the r1 API signature files.

1. References from the other Google boot and system-server jars into classes the
   module javalibs define, checked against the r1 API surfaces of the module.
2. Members the Google javalibs expose with hidden-API flag sdk, checked against
   the r1 API files (name and arity; types are not compared).
"""
import collections, glob, json, re, sys
sys.path.insert(0, __import__("os").path.dirname(__import__("os").path.abspath(__file__)))
import dexapi

audit, apidir, out = sys.argv[1], sys.argv[2], sys.argv[3]
MODULES = {
    "permission": (["capex/permission/payload/javalib/framework-permission.jar",
                    "capex/permission/payload/javalib/framework-permission-s.jar",
                    "capex/permission/payload/javalib/service-permission.jar"], "Permission-"),
    "adservices": (["capex/adservices/payload/javalib/framework-adservices.jar",
                    "capex/adservices/payload/javalib/framework-sdksandbox.jar",
                    "capex/adservices/payload/javalib/service-adservices.jar",
                    "capex/adservices/payload/javalib/service-sdksandbox.jar"], "AdServices-"),
}
PLATFORM = [f"ref/system/framework/{n}.jar" for n in
            ("framework", "framework-graphics", "framework-location", "ext", "telephony-common",
             "voip-common", "ims-common", "services")]
OTHER_APEX = sorted(set(glob.glob(f"{audit}/apex/*/p/javalib/*.jar")))

def java_name(desc):
    return desc[1:-1].replace("/", ".").replace("$", ".")

def arity(proto):
    params = proto[1:proto.index(")")]
    return len(re.findall(r"\[*(?:L[^;]+;|[ZBSCIJFD])", params))

def api_members(prefix):
    """class -> set of (kind, name, arity) from metalava signature files."""
    api = collections.defaultdict(set)
    for f in sorted(glob.glob(f"{apidir}/{prefix}*.txt")):
        pkg = cls = None
        for line in open(f):
            m = re.match(r"^package (\S+) \{", line)
            if m:
                pkg = m.group(1); continue
            m = re.match(r"^  (?:[\w@().=\", ]*?\s)?(?:class|interface|enum|@interface) ([\w.]+)", line)
            if m and pkg:
                cls = f"{pkg}.{m.group(1)}"
                api[cls].add(("C", "", 0))
                continue
            m = re.match(r"^    (method|ctor|field|enum_constant) (.*);$", line)
            if m and cls:
                kind, rest = m.groups()
                rest = re.sub(r"@[\w.]+(\((?:[^()]|\([^()]*\))*\))?\s*", "", rest)
                if kind in ("field", "enum_constant"):
                    name = rest.split("=")[0].split()[-1]
                    api[cls].add(("F", name, 0))
                else:
                    head, params = rest.split("(", 1)
                    params = params.rsplit(")", 1)[0]
                    depth, n, cur = 0, 0, ""
                    for ch in params:
                        depth += ch in "<"; depth -= ch in ">"
                        if ch == "," and depth == 0:
                            n += 1
                    n += 1 if params.strip() else 0
                    name = "<init>" if kind == "ctor" else head.split()[-1]
                    api[cls].add(("M", name, n))
    return api

def load_all(paths):
    res = []
    for p in paths:
        for d in dexapi.load(p if p.startswith("/") else f"{audit}/{p}"):
            res.append((p, d))
    return res

platform = load_all(PLATFORM) + load_all(OTHER_APEX)
report = {}
for mod, (jars, prefix) in MODULES.items():
    api = api_members(prefix)
    defined = {}
    for p, (dfn, _, _) in load_all(jars):
        for c, info in dfn.items():
            defined[c] = (p, info)
    # 1. external references into the module
    refs = collections.defaultdict(set)
    for p, (dfn, fields, methods) in platform:
        if any(p.endswith(j.rsplit("/", 1)[1]) for j in jars):
            continue
        for c, n, t in fields:
            if c in defined and c not in dfn:
                refs[("F", c, n, 0)].add(p.rsplit("/", 1)[1])
        for c, n, proto in methods:
            if c in defined and c not in dfn:
                refs[("M", c, n, arity(proto))].add(p.rsplit("/", 1)[1])
    missing_refs = []
    for (k, c, n, a), users in sorted(refs.items()):
        jc = java_name(c)
        ok = (k, n, a) in api.get(jc, set()) or (k == "M" and any(x[0] == "M" and x[1] == n for x in api.get(jc, ())) and False)
        if not ok:
            # inherited API members (e.g. Object methods) are not module contract
            missing_refs.append({"kind": k, "class": jc, "name": n, "arity": a, "users": sorted(users)})
    # 2. Google sdk-flagged members vs r1 API
    flagged = []
    for c, (p, info) in defined.items():
        for kind, ref, acc, flag in info["members"]:
            if flag != "sdk" or ref[1] in ("<clinit>",):
                continue
            a = arity(ref[2]) if kind == "M" else 0
            if (kind, ref[1], a) not in api.get(java_name(c), set()):
                flagged.append({"kind": kind, "class": java_name(c), "name": ref[1], "arity": a,
                                "jar": p.rsplit("/", 1)[1]})
    # 3. r1 API members absent from the Google javalibs
    gdef = collections.defaultdict(set)
    for c, (p, info) in defined.items():
        gdef[java_name(c)].add(("C", "", 0))
        for kind, ref, acc, flag in info["members"]:
            gdef[java_name(c)].add((kind, ref[1], arity(ref[2]) if kind == "M" else 0))
    absent = []
    for c, members in sorted(api.items()):
        for m in sorted(members):
            if m not in gdef.get(c, set()):
                absent.append({"class": c, "kind": m[0], "name": m[1], "arity": m[2]})
    report[mod] = {"classes_defined": len(defined), "external_refs": len(refs),
                   "external_refs_outside_r1_api": missing_refs,
                   "google_sdk_members_outside_r1_api": flagged,
                   "r1_api_members_absent_in_google": absent,
                   "r1_api_classes": len(api)}
    print(f"{mod}: classes={len(defined)} r1_api_classes={len(api)} external_refs={len(refs)} "
          f"refs_outside_r1_api={len(missing_refs)} google_sdk_outside_r1={len(flagged)} "
          f"r1_api_absent_in_google={len(absent)}")
json.dump(report, open(out, "w"), indent=1)
