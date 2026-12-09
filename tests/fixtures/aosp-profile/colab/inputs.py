#!/usr/bin/env python3
"""Extend the verified ART export and select only unsigned Soong packaging edges."""
import argparse
import copy
import hashlib
from pathlib import Path
import re
import runpy
import subprocess
import sys
import xml.etree.ElementTree as ET

from car_sdk import CAR, JAR, MODULE, UI_AAR
from workspace import GRAPH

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
EXTRA = """frameworks/base frameworks/libs/systemui packages/apps/Launcher3
packages/modules/Permission packages/modules/AdServices packages/modules/ExtServices
packages/modules/StatsD packages/modules/SdkExtensions prebuilts/module_sdk/Permission
prebuilts/module_sdk/AdServices prebuilts/module_sdk/SdkExtensions external/libtextclassifier
external/tensorflow external/flatbuffers external/icing""".split()
# Providers outside the 250-project selection in the static closure of the four
# packages over every r1 Android.bp (closure.py). The Colab plans of 8 and 9
# December 2026 confirmed eight of them: perfetto, gflags, libhwbinder, FP16,
# eigen, gemmlowp, ruy and kotlinpoet.
CLOSURE = """external/FP16 external/bzip2 external/cronet external/downloader external/eigen
external/fft2d external/gemmlowp external/gflags external/kotlinpoet external/kotlinx.atomicfu
external/kotlinx.coroutines external/kotlinx.serialization external/libphonenumber external/libpng
external/libutf external/lottie external/lua external/marisa-trie external/mime-support
external/perfetto external/rappor external/ruy external/tagsoup external/tflite-support
frameworks/av frameworks/hardware/interfaces frameworks/native hardware/interfaces
packages/modules/Bluetooth packages/modules/Media packages/modules/Virtualization
packages/modules/Wifi prebuilts/module_sdk/ConfigInfrastructure system/connectivity/wificond
system/hardware/interfaces system/incremental_delivery system/libhidl system/libhwbinder
system/security system/tools/hidl system/update_engine system/vold
prebuilts/manifest-merger""".split()
EXTRA = EXTRA + CLOSURE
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


def apk_variant_dir(path):
    directory = path.parent
    # Soong r1 can insert a configuration hash below the variant directory.
    if re.fullmatch(r"[0-9a-f]{32}", directory.name):
        return directory.parent
    return directory


def select(ninja, graph, tree):
    command = [ninja, "-f", graph, "-t"]
    candidates = {app: [] for app in APPS}
    errors = set()
    outputs = set()
    # The upstream apps-only configuration can defer missing dependencies to
    # Error rules. A dry run alone succeeds even when it would execute one.
    with subprocess.Popen([*command, "targets", "all"], cwd=tree, text=True, stdout=subprocess.PIPE) as listing:
        for line in listing.stdout:
            path, _, rule = line.rstrip("\n").rpartition(": ")
            outputs.add(path)
            if rule.startswith("g.") and rule.endswith(".Error"):
                errors.add(path)
            if path.endswith("-unsigned.apk"):
                variant = apk_variant_dir(Path(path))
                app = variant.parent.name
                if app in APPS and Path(path).name == f"{app}-unsigned.apk":
                    source, _ = APPS[app]
                    if path.startswith(f"out/soong/.intermediates/{source}/") and variant.name.startswith("android_common"):
                        candidates[app].append(path)
        if listing.wait():
            raise RuntimeError("Ninja could not list build targets")
    result = {}
    blocked = []
    for app, paths in candidates.items():
        # APEX variations can be consolidated as apexNN. Follow the actual
        # dependency path instead of selecting whichever APK happens to exist.
        matches = []
        for path in paths:
            check = subprocess.run([*command, "path", APPS[app][1], path], cwd=tree, text=True, capture_output=True)
            if check.returncode == 0 and check.stdout.splitlines()[-1:] == [path]:
                matches.append(path)
            elif "does not depend on" not in check.stderr:
                raise RuntimeError(check.stderr)
        if len(matches) != 1:
            raise ValueError(f"{app}: expected one unsigned dependency of its APEX, found {matches}")
        edge, = matches
        inputs = set(subprocess.check_output([*command, "inputs", "-i", edge], cwd=tree, text=True).splitlines())
        failed = sorted(errors.intersection(inputs | {edge}))
        # Soong invokes some host tools by path. Without their provider the input
        # has neither a rule nor a file, and Ninja stops at the first one.
        missing = sorted(p for p in inputs if p not in outputs and not (tree / p).exists())
        if missing:
            print(f"{app}: {len(missing)} input(s) without a rule or source file", file=sys.stderr)
            for path in missing:
                print(f"  {path}", file=sys.stderr)
        if failed:
            # Expand only the failing commands so the log identifies the missing
            # modules. Check every package before failing: each plan costs a
            # full Soong analysis, so one run should name all missing providers.
            print(f"{app}: {len(failed)} Soong Error rule(s) in dependency closure", file=sys.stderr)
            for output in failed:
                subprocess.run([*command, "commands", "-s", output], cwd=tree, stdout=sys.stderr, check=True)
        if failed or missing:
            blocked.append(app)
            continue
        if app == "PermissionController" and not {f"{MODULE}/{JAR}", UI_AAR} <= inputs:
            raise ValueError("PermissionController: missing public Car SDK or upstream car-ui-lib AAR in graph")
        result[app] = edge
    if blocked:
        raise ValueError(f"{', '.join(blocked)}: Soong Error rule or missing input in dependency closure")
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
        blueprints = (args.tree / "out/.module_paths/Android.bp.list").read_text().splitlines()
        paths = {str(Path(p)) for p in blueprints}
        if f"{MODULE}/Android.bp" not in paths or any(p.startswith(f"{CAR}/") for p in paths):
            raise ValueError("unexpected Car modules discovered by the Soong finder")
        mapping = select("prebuilts/build-tools/linux-x86/bin/ninja", GRAPH, args.tree)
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
