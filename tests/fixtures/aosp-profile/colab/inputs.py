#!/usr/bin/env python3
"""Extend the verified ART export and select only unsigned Soong packaging edges."""
import argparse
import copy
import hashlib
from pathlib import Path
import runpy
import subprocess
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
ART = HERE.parents[1] / "dex-probe/art_high_heap"
OLD = "b19f0c3052989cbe21dba95dfcbe25073048a31ad99eec6666bcb9566fc5f68a"
CURRENT = "04bbade57ec919382be70b4a2fd79882dfc4e1827a572b01df0132374025056e"
BASE_MANIFEST = "b56284d6527c9091d4489e932f8d2cbfe91954baf56caa0d0754ff07e9246fa6"
CHECKPOINTS = {
    "sources": (OLD, "sources-20261205T122707Z-hkva0M", "5e0da349e053898a4fed51e03a41b24ba7ef4e245936603411524eb27ff33531"),
    "out": (CURRENT, "out-20261206T175637Z-V809Zj", "4d37b6bd69f92e482ae765cf184e7a157e93280ccc19a5f5001713f3b236ce7d"),
}
ARTIFACTS = Path(CURRENT) / "artifacts-20261206T180034Z-hyIiIp"
EXTRA = """frameworks/base frameworks/libs/systemui packages/services/Car packages/apps/Launcher3
packages/modules/Permission packages/modules/AdServices packages/modules/ExtServices
packages/modules/StatsD packages/modules/SdkExtensions prebuilts/module_sdk/Permission
prebuilts/module_sdk/AdServices prebuilts/module_sdk/SdkExtensions external/libtextclassifier
external/tensorflow external/flatbuffers external/icing""".split()
APPS = {
    "PermissionController": ("packages/modules/Permission", "com.android.permission"),
    "ExtServices-tplus": ("packages/modules/ExtServices", "com.android.extservices_tplus"),
    "SdkSandbox": ("packages/modules/AdServices", "com.android.adservices"),
    "SafetyCenterResources": ("packages/modules/Permission", "com.android.permission"),
}


def checked(path, sha):
    if hashlib.sha256(path.read_bytes()).hexdigest() != sha:
        raise ValueError(f"unexpected digest: {path.name}")


def inventory(drive):
    base = drive / ARTIFACTS / "manifest.resolved.xml"
    checked(base, BASE_MANIFEST)
    projects = ET.parse(base).getroot().findall("project")
    paths = {p.get("path", p.get("name")) for p in projects}
    print(f"persisted_projects={len(paths)} candidate_additions={len(set(EXTRA) - paths)}")
    for kind, (identity, name, digest) in CHECKPOINTS.items():
        checkpoint = drive / identity / name
        header = (checkpoint / "complete").read_text().splitlines()
        if header != [identity, kind, BASE_MANIFEST if kind == "out" else "-"]:
            raise ValueError(f"incomplete checkpoint: {name}")
        index = checkpoint / "parts.sha256"
        checked(index, digest)
        parts = [checkpoint / line.split()[1] for line in index.read_text().splitlines()]
        if set(parts) != set(checkpoint.glob("part-*")):
            raise ValueError(f"checkpoint parts missing or unexpected: {name}")
        print(f"{kind}={name} parts={len(parts)} compressed_bytes={sum(p.stat().st_size for p in parts)}")
    return base


def additions(base, r1, dest, supplied):
    checked(base, BASE_MANIFEST)
    existing = {p.get("path", p.get("name")) for p in ET.parse(base).getroot().findall("project")}
    available = {p.get("path", p.get("name")): p for p in r1.findall("project")}
    result = ET.Element("manifest")
    names = sorted((set(EXTRA) | set(supplied)) - existing)
    for path in names:
        entry = copy.deepcopy(available[path])
        entry.set("revision", "refs/tags/android-15.0.0_r1")
        result.append(entry)
    ET.indent(result)
    ET.ElementTree(result).write(dest, encoding="utf-8", xml_declaration=True)
    return names


def select(ninja, graph, tree):
    command = [ninja, "-f", graph, "-t"]
    targets = subprocess.check_output([*command, "targets", "all"], cwd=tree, text=True)
    candidates = {app: [] for app in APPS}
    for line in targets.splitlines():
        path = line.partition(": ")[0]
        if not path.endswith("-unsigned.apk"):
            continue
        parts = Path(path).parts
        if len(parts) < 6 or parts[-3] not in APPS:
            continue
        app = parts[-3]
        source, apex = APPS[app]
        if not path.startswith(f"out/soong/.intermediates/{source}/") or not parts[-2].startswith("android_common"):
            continue
        # APEX variations can be consolidated as apexNN. Follow the actual
        # dependency path instead of selecting whichever APK happens to exist.
        check = subprocess.run([*command, "path", apex, path], cwd=tree, text=True, capture_output=True)
        if check.returncode == 0 and check.stdout.splitlines()[-1:] == [path]:
            candidates[app].append(path)
        elif "does not depend on" not in check.stderr:
            raise RuntimeError(check.stderr)
    result = {}
    for app, paths in candidates.items():
        if len(paths) != 1:
            raise ValueError(f"{app}: expected one unsigned dependency of its APEX, found {paths}")
        result[app] = paths[0]
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="cmd", required=True)
    for stage in ("inventory", "additions"):
        cmd = sub.add_parser(stage)
        cmd.add_argument("drive", type=Path)
        if stage == "additions":
            cmd.add_argument("output", type=Path)
            cmd.add_argument("extra", nargs="*")
    cmd = sub.add_parser("edges")
    cmd.add_argument("tree", type=Path)
    args = p.parse_args()
    if args.cmd == "edges":
        mapping = select("prebuilts/build-tools/linux-x86/bin/ninja", "out/combined-module_arm64.ninja", args.tree)
        for app, path in mapping.items():
            print(app, path, sep="\t")
    elif args.cmd == "inventory":
        inventory(args.drive)
    else:
        upstream = runpy.run_path(str(ART / "mainline-manifest.py"))
        r1 = upstream["load_manifest"](upstream["ANDROID_R1"])
        for path in additions(inventory(args.drive), r1, args.output, args.extra):
            print(path)


if __name__ == "__main__":
    main()
