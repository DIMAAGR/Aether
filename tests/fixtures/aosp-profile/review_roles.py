#!/usr/bin/env python3
"""Review the unsigned role package exports before their hashes enter roles.APPROVED.

Usage: review_roles.py EXPORTS FRAMEWORK_RES REPORT

EXPORTS is the directory of one resolved manifest, with <module>/<sha256>/ exports.
FRAMEWORK_RES is the session's framework-res.apk. For each role package of the
definitive profile the review:
- reinspects the export with export.py and aapt2;
- requires the declared package, a non-debuggable and non-test manifest and no
  shared user ID;
- checks every privileged permission declared by `android` that a priv-app
  requests against the module's r1 allowlist, as PermissionManagerServiceImpl
  does at boot with ro.control_privapp_permissions=enforce;
- checks the embedded JNI with roles.check_native on the `zipalign -P 16 4`
  copy the signer produces;
- records the component set and the permissions that protect exported
  components, for the written review.

It prints the report and exits non-zero on any violation. It approves nothing:
the reviewer copies the reviewed hashes into roles.APPROVED.
"""
import hashlib
import json
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BUILD = runpy.run_path(str(HERE / "build.py"))
ROLES = runpy.run_path(str(HERE / "roles.py"))
AAPT2 = BUILD["TOOLS"] / "aapt2"
CACHE = ROOT / "target/m05-aosp-profile/sources"
NAME = re.compile(r':name\(0x01010003\)="([^"]+)"')
LEVEL = re.compile(r':protectionLevel\(0x01010009\)=0x([0-9a-f]+)')
BOOLEAN = re.compile(r':(debuggable|testOnly)\(0x[0-9a-f]+\)=0x([0-9a-f]+)')
EXPORTED = re.compile(r':exported\(0x01010010\)=0x([0-9a-f]+)')
PERMISSION = re.compile(r':permission\(0x01010006\)="([^"]+)"')
SHARED_USER = re.compile(r':sharedUserId\(0x0101000b\)=')
COMPONENTS = ("activity", "activity-alias", "service", "receiver", "provider")
PRIVILEGED = 0x10
SIGNATURE_OR_SYSTEM = 0x3


def elements(text):
    """(tag, depth, attribute lines) for each element of aapt2 xmltree output."""
    out = []
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("E: "):
            out.append((stripped[3:].split(" ")[0], len(line) - len(stripped), []))
        elif stripped.startswith("A: ") and out:
            out[-1][2].append(stripped)
    return out


def attribute(attrs, pattern):
    return next((m for a in attrs if (m := pattern.search(a))), None)


def manifest(apk):
    text = subprocess.run([AAPT2, "dump", "xmltree", "--file", "AndroidManifest.xml", apk],
                          check=True, capture_output=True, text=True).stdout
    return elements(text)


def framework_levels(framework_res):
    levels = {}
    for tag, _, attrs in manifest(framework_res):
        if tag == "permission":
            name = attribute(attrs, NAME)
            level = attribute(attrs, LEVEL)
            levels[name[1]] = int(level[1], 16) if level else 0
    return levels


def privileged(level):
    return bool(level & PRIVILEGED) or (level & 0xf) == SIGNATURE_OR_SYSTEM


def allowlist(name, work):
    BUILD["sources"](CACHE, work, {name: ROLES["ROLE_SOURCES"][name]})
    root = ET.parse(work / name).getroot()
    groups = list(root.iter("privapp-permissions"))
    if len(groups) != 1:
        raise ValueError(f"{name}: expected one privapp-permissions group")
    group = groups[0]
    return (group.get("package"), {p.get("name") for p in group.iter("permission")},
            {p.get("name") for p in group.iter("deny-permission")})


def find_export(exports, module):
    found = [d for d in (exports / module).iterdir() if d.is_dir()] if (exports / module).is_dir() else []
    if len(found) != 1:
        raise ValueError(f"{module}: expected one export, found {len(found)}")
    return found[0]


def review(exports, framework_res, work):
    sys.path.insert(0, str(HERE / "colab"))
    try:
        from export import inspect
    finally:
        sys.path.remove(str(HERE / "colab"))
    levels = framework_levels(framework_res)
    report = {"framework_res": hashlib.sha256(framework_res.read_bytes()).hexdigest(),
              "framework_permissions": len(levels), "modules": {}}
    violations = []
    for module, spec in ROLES["ROLE_PACKAGES"].items():
        directory = find_export(exports, module)
        record = inspect(directory, AAPT2)
        apk = directory / "candidate.apk"
        digest = hashlib.sha256(apk.read_bytes()).hexdigest()
        tree = manifest(apk)
        entry = {"sha256": digest, "apex": record["apex"], "dir": spec["dir"]}
        root = tree[0][2]
        package = next((re.search(r'package="([^"]+)"', a)[1] for a in root if 'package="' in a), None)
        entry["package"] = package
        if package != spec["package"]:
            violations.append(f"{module}: package {package}, expected {spec['package']}")
        if attribute(root, SHARED_USER):
            violations.append(f"{module}: sharedUserId declared")
        for tag, _, attrs in tree:
            if tag == "application":
                for flag in (m for a in attrs if (m := BOOLEAN.search(a))):
                    if int(flag[2], 16):
                        violations.append(f"{module}: android:{flag[1]} set")
        requested = sorted({attribute(attrs, NAME)[1] for tag, _, attrs in tree
                            if tag in ("uses-permission", "uses-permission-sdk-23")})
        declared = sorted({attribute(attrs, NAME)[1] for tag, _, attrs in tree if tag == "permission"})
        entry["requested"] = len(requested)
        entry["declared"] = declared
        components = {}
        exported = []
        for tag, _, attrs in tree:
            if tag in COMPONENTS:
                components[tag] = components.get(tag, 0) + 1
                flag = attribute(attrs, EXPORTED)
                if flag and int(flag[1], 16):
                    guard = attribute(attrs, PERMISSION)
                    exported.append(f"{tag} {attribute(attrs, NAME)[1]} {guard[1] if guard else '-'}")
        entry["components"] = components
        entry["exported"] = exported
        framework_privileged = sorted(p for p in requested if p in levels and privileged(levels[p]))
        entry["framework_privileged"] = framework_privileged
        entry["undeclared_here"] = sorted(p for p in requested if p not in levels and p not in declared)
        if spec["dir"] == "priv-app":
            # A priv-app without an allowlist file must not request any of them.
            owner, allowed, denied = (allowlist(spec["allowlist"], work) if spec["allowlist"]
                                      else (package, set(), set()))
            if owner != package:
                violations.append(f"{module}: allowlist for {owner}")
            missing = sorted(set(framework_privileged) - allowed - denied)
            entry["allowlist"] = {"entries": len(allowed), "denied": sorted(denied),
                                  "missing": missing, "not_requested": sorted(allowed - set(requested))}
            violations += [f"{module}: privileged {p} not in the r1 allowlist" for p in missing]
        elif framework_privileged and spec["dir"] == "app":
            # A non-privileged app never receives privileged-only permissions.
            entry["not_grantable"] = framework_privileged
        # The signer checks JNI after `zipalign -P 16 4`; review the same bytes.
        aligned = work / f"{module}-aligned.apk"
        subprocess.run([BUILD["TOOLS"] / "zipalign", "-f", "-P", "16", "4", apk, aligned], check=True)
        entry["aligned_sha256"] = hashlib.sha256(aligned.read_bytes()).hexdigest()
        try:
            entry["jni"] = ROLES["check_native"](aligned, module)
        except ValueError as error:
            entry["jni"] = None
            violations.append(str(error))
        report["modules"][module] = entry
    report["violations"] = violations
    return report


def main():
    if len(sys.argv) != 4:
        raise SystemExit(__doc__)
    exports, framework_res, output = (Path(a) for a in sys.argv[1:])
    with tempfile.TemporaryDirectory() as work:
        report = review(exports, framework_res, Path(work))
    output.write_text(json.dumps(report, indent=1, sort_keys=True) + "\n")
    print(json.dumps(report, indent=1, sort_keys=True))
    raise SystemExit(1 if report["violations"] else 0)


if __name__ == "__main__":
    main()
