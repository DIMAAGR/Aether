#!/usr/bin/env python3
"""Extend the verified ART export and select the r1 APEX roots and their unsigned members."""
import argparse
import copy
import hashlib
from pathlib import Path
import re
import runpy
import subprocess
import sys
import time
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
# Providers that only the r1 product's com.android.extservices (ExtServices-sminus
# links AdServices-core and libhpke_jni) and com.android.adservices reach. The audit
# of 9 December 2026 found these seven absent from the 316-project checkout, for
# both roots. They are synchronized before the first plan.
CLOSURE += """external/anonymous-counting-tokens external/cbor-java external/grpc-grpc-java
external/mobile-data-download external/opencensus-java external/perfmark
external/private-join-and-compute""".split()
# Providers of the license metadata that the com.android.extservices NOTICE reads:
# libextservices_jni links the NDK stub libandroid.ndk, whose metadata points to the
# platform libandroid (closure.py). The Colab plan of 9 December 2026 stopped at
# libandroid (missing libharfbuzz_ng, libminikin, libfmq); the closure of
# libandroid adds these thirty projects to the 316-project checkout.
CLOSURE += """external/dng_sdk external/freetype external/giflib external/harfbuzz_ng
external/image_io external/libjpeg-turbo external/libogg external/libyuv external/modp_b64
external/pdfium external/piex external/rust/crates/android_log-sys
external/rust/crates/android_logger external/rust/crates/downcast-rs
external/rust/crates/env_logger external/scrypt external/skia external/sonivox external/speex
external/webp external/wuffs-mirror-release-c frameworks/minikin hardware/libhardware
hardware/libhardware_legacy system/libfmq system/media system/memory/libdmabufheap
system/memory/libion system/memory/libmemtrack system/memory/libmemunreachable""".split()
# The next plan of 9 December 2026 passed libandroid and stopped at inputconstants-rust,
# which libinput links: the r1 AIDL Rust backend adds libstatic_assertions and the
# libasync_trait proc macro to every generated crate (aidl_rust_source_provider.go).
CLOSURE += ["external/rust/crates/async-trait", "external/rust/crates/static_assertions"]
EXTRA = EXTRA + CLOSURE
# Build lots, in order: each APEX root of the r1 product, with the directory of
# its Android.bp. Building the signed APEX builds its members.
APEXES = {
    "com.android.permission": "packages/modules/Permission",
    "com.android.extservices": "packages/modules/ExtServices/apex",
    "com.android.adservices": "packages/modules/AdServices/apex",
}
APPS = {
    "PermissionController": ("packages/modules/Permission", "com.android.permission"),
    "SafetyCenterResources": ("packages/modules/Permission", "com.android.permission"),
    "ExtServices-sminus": ("packages/modules/ExtServices", "com.android.extservices"),
    "AdServicesApk": ("packages/modules/AdServices", "com.android.adservices"),
    "SdkSandbox": ("packages/modules/AdServices", "com.android.adservices"),
}
# Exports of the earlier APK recipe that stay inspectable without being built again.
EXPERIMENTAL = {
    "ExtServices-tplus": ("packages/modules/ExtServices", "com.android.extservices_tplus"),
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


# Each Ninja tool call reloads the whole r1 graph, so calls are batched by argument
# size and their answers are shared by every root and member of one selection.
ARG_BYTES = 1_000_000


def log(message):
    print(f"{time.strftime('%H:%M:%S')} {message}", file=sys.stderr, flush=True)


def batches(targets):
    batch, size = [], 0
    for target in targets:
        if batch and size + len(target) + 1 > ARG_BYTES:
            yield batch
            batch, size = [], 0
        batch.append(target)
        size += len(target) + 1
    if batch:
        yield batch


def validations(command, tree, targets, cache):
    """Validation edges Ninja attaches to the targets (apex_sepolicy_tests and others)."""
    pending = sorted(t for t in targets if t not in cache)
    for batch in batches(pending):
        result = subprocess.run([*command, "query", *batch], cwd=tree, text=True, capture_output=True)
        if result.returncode:
            raise RuntimeError(result.stderr)
        target = section = None
        for line in result.stdout.splitlines():
            if not line.startswith(" "):
                target, section = line.rstrip(":"), None
                cache.setdefault(target, set())
            elif not line.startswith("    "):
                section = line.strip().rstrip(":")
            elif section == "validations":
                cache[target].add(line.strip())
        missing = set(batch) - cache.keys()
        if missing:
            raise RuntimeError(f"Ninja query did not answer for {sorted(missing)[:3]}")
    return set().union(*(cache[t] for t in targets)) if targets else set()


def closure_inputs(command, tree, edge, outputs, cache, name):
    """Transitive inputs of an edge, following the validations Ninja also runs."""
    def inputs(target):
        if target not in cache["inputs"]:
            cache["inputs"][target] = set(subprocess.check_output(
                [*command, "inputs", "-i", target], cwd=tree, text=True).splitlines())
        return cache["inputs"][target]
    result, queried, via = set(inputs(edge)), set(), {}
    pending = {edge}
    while True:
        built = (result | pending) & outputs - queried
        if not built:
            return result, via
        queried |= built
        log(f"{name}: {len(result)} inputs; validations of {len(built)} built targets "
            f"({len(built - cache['validations'].keys())} not yet queried)")
        validations(command, tree, built, cache["validations"])
        pending = set()
        for target in sorted(built):
            for v in cache["validations"][target]:
                # Remember which target declares each validation, to explain a blocked path.
                if v not in result and v not in via:
                    via[v] = target
                    result |= {v} | inputs(v)
                    pending.add(v)


def explain(command, tree, edge, output, via, cache):
    """Dependency chain from an edge to an output, through the validations Ninja runs."""
    def path(a, b):
        r = subprocess.run([*command, "path", a, b], cwd=tree, text=True, capture_output=True)
        return r.stdout.splitlines() if r.returncode == 0 else None

    def short(chain):
        return chain if len(chain) <= 12 else chain[:3] + ["..."] + chain[-8:]
    chain = path(edge, output)
    if chain:
        return short(chain)
    for v, owner in via.items():
        if output == v or output in cache["inputs"].get(v, ()):
            head = path(edge, owner) or [edge, "...", owner]
            tail = path(v, output) or [v, output]
            return short(head) + [f"validation of the target above: {v}"] + short(tail)[1:]
    return [edge, "...", output]


def select(ninja, graph, tree):
    """Map every APEX root and member app to its edge, refusing blocked closures."""
    command = [ninja, "-f", graph, "-t"]
    candidates = {app: [] for app in APPS}
    apex_candidates = {apex: [] for apex in APEXES}
    apex_outputs = {apex: [] for apex in APEXES}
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
            for apex, directory in APEXES.items():
                if Path(path).name != f"{apex}.apex":
                    continue
                apex_outputs[apex].append(path)
                variant = apk_variant_dir(Path(path))
                if (path.startswith(f"out/soong/.intermediates/{directory}/{apex}/")
                        and variant.parent.name == apex and variant.name.startswith("android_common")):
                    apex_candidates[apex].append(path)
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

    cache = {"inputs": {}, "validations": {}}

    def audit(name, edge):
        inputs, via = closure_inputs(command, tree, edge, outputs, cache, name)
        failed = sorted(errors.intersection(inputs | {edge}))
        # Soong invokes some host tools by path. Without their provider the input
        # has neither a rule nor a file, and Ninja stops at the first one.
        missing = sorted(p for p in inputs if p not in outputs and not (tree / p).exists())
        if missing:
            print(f"{name}: {len(missing)} input(s) without a rule or source file", file=sys.stderr)
            for path in missing:
                print(f"  {path}", file=sys.stderr)
        if failed:
            # Expand only the failing commands so the log identifies the missing
            # modules. Check every root before failing: each plan costs a full
            # Soong analysis, so one run should name all missing providers.
            print(f"{name}: {len(failed)} Soong Error rule(s) in dependency closure", file=sys.stderr)
            for output in failed:
                subprocess.run([*command, "commands", "-s", output], cwd=tree, stdout=sys.stderr, check=True)
                print("  dependency chain:", file=sys.stderr)
                for node in explain(command, tree, edge, output, via, cache):
                    print(f"    {node}", file=sys.stderr)
        if failed or missing:
            blocked.append(name)
        return inputs

    for apex, paths in apex_candidates.items():
        if len(paths) != 1:
            # Name every output with the APEX file name, so one plan shows where it is.
            raise ValueError(f"{apex}: expected one signed APEX output, found {paths}; "
                             f"outputs named {apex}.apex: {sorted(apex_outputs[apex])}")
        audit(apex, paths[0])
        result[apex] = paths[0]
    for app, paths in candidates.items():
        # APEX variations can be consolidated as apexNN. Follow the actual
        # dependency path of the signed APEX instead of selecting whichever APK exists.
        matches = []
        for path in paths:
            check = subprocess.run([*command, "path", result[APPS[app][1]], path], cwd=tree, text=True,
                                   capture_output=True)
            if check.returncode == 0 and check.stdout.splitlines()[-1:] == [path]:
                matches.append(path)
            elif "does not depend on" not in check.stderr:
                raise RuntimeError(check.stderr)
        if len(matches) != 1:
            raise ValueError(f"{app}: expected one unsigned dependency of its APEX, found {matches}")
        edge, = matches
        length = len(blocked)
        inputs = audit(app, edge)
        if len(blocked) > length:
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
        # One line per root or member: lot (the APEX), name, edge. Roots come first.
        for apex in APEXES:
            print(apex, apex, mapping[apex], sep="\t")
        for app, (_, apex) in APPS.items():
            print(apex, app, mapping[app], sep="\t")
    elif args.cmd == "inventory":
        inventory(args.drive)
    else:
        upstream = runpy.run_path(str(ART / "mainline-manifest.py"))
        r1 = upstream["load_manifest"](upstream["ANDROID_R1"])
        for path in additions(inventory(args.drive), r1, args.output, args.extra):
            print(path)


if __name__ == "__main__":
    main()
