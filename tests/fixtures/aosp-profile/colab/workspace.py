#!/usr/bin/env python3
"""Adapt the partial r1 checkout to the M05 Soong profile without editing upstream files.

The local product compiles system_current against prebuilts/sdk. Soong still parses
every Android.bp it finds, so a consumer outside the four role packages can stop the
whole analysis. Such a consumer directory receives the upstream Finder marker
.find-ignore, recorded with the triggering error. The Ninja closure check in
inputs.py remains the authority: a pruned provider surfaces as a reachable Error rule.
"""
import argparse
import os
from pathlib import Path
import re
import sys
import tempfile
import xml.etree.ElementTree as ET

from car_sdk import CAR, MARKER as CAR_MARKER, MODULE as CAR_MODULE

HERE = Path(__file__).resolve().parent
PRODUCT = "aether_m05_arm64"
PRODUCT_DIR = "device/aether/m05"
PRODUCT_FILES = ("AndroidProducts.mk", f"{PRODUCT}.mk")
GRAPH = f"out/combined-{PRODUCT}.ninja"
SYSTEM_SDK = "prebuilts/sdk/current/system/android.jar"
PRUNED = "pruned.tsv"
MARKER = b"Aether M05: Soong consumer outside the role package closure.\n"
# Never pruned, nor any ancestor: the four packages and the frameworks/base root
# with its flag declarations. Their other subdirectories remain eligible.
REQUIRED = (
    "packages/modules/Permission/PermissionController",
    "packages/modules/Permission/SafetyCenter/Resources",
    "packages/modules/ExtServices",
    "packages/modules/AdServices/sdksandbox/SdkSandbox",
    "frameworks/base",
)
# Never pruned anywhere inside: build system, SettingsLib, prebuilt SDK and Aether inputs.
SEALED = ("build", "frameworks/base/packages/SettingsLib", "prebuilts/sdk", CAR_MODULE, PRODUCT_DIR)
ANSI = re.compile(r"\x1b\[[0-9;]*m")
BP_ERROR = re.compile(r"^error: ([^\s:]+\.bp):\d+:\d+: (.*)$")
MK_ERROR = re.compile(r"^([^\s:]+\.mk):\d+: error: (.*)$")
PANIC = re.compile(r'^internal error: panic in .*? for module "([^"]+)"')
FATAL = re.compile(r"^(FAILED: |fatal errors encountered|error: |internal error: |.*: error: )")


def project_paths(resolved):
    return {p.get("path", p.get("name")) for p in ET.parse(resolved).getroot().findall("project")}


def publish_product(tree, resolved):
    """Publish the two product makefiles in a directory that no project owns."""
    if any(p == PRODUCT_DIR or PRODUCT_DIR.startswith(p + "/") or p.startswith(PRODUCT_DIR + "/")
           for p in project_paths(resolved)):
        raise ValueError("product directory overlaps a synchronized project")
    expected = {name: (HERE / "product" / name).read_bytes() for name in PRODUCT_FILES}
    dest = tree / PRODUCT_DIR
    if dest.exists() or dest.is_symlink():
        if dest.is_symlink() or {p.name for p in dest.iterdir()} != set(PRODUCT_FILES):
            raise ValueError("unexpected product directory")
        for name, data in expected.items():
            path = dest / name
            if path.is_symlink() or not path.is_file() or path.read_bytes() != data:
                raise ValueError(f"modified product file: {name}")
        return
    dest.parent.mkdir(parents=True, exist_ok=True)
    # Stage outside the scanned tree and publish both makefiles together.
    with tempfile.TemporaryDirectory(dir=tree.parent) as tmp:
        staged = Path(tmp) / "m05"
        staged.mkdir()
        for name, data in expected.items():
            (staged / name).write_bytes(data)
        staged.rename(dest)


def load_pruned(state):
    path = state / PRUNED
    if not path.exists():
        return {}
    entries = {}
    for line in path.read_text().splitlines():
        directory, reason = line.split("\t", 1)
        entries[directory] = reason
    return entries


def protected(directory):
    return (any(r == directory or r.startswith(directory + "/") for r in REQUIRED + SEALED)
            or any(directory.startswith(s + "/") for s in SEALED))


def declaring_dirs(tree, module):
    """Directories whose Blueprint files declare the module by its literal name."""
    listing = tree / "out/.module_paths/Android.bp.list"
    pattern = re.compile(r'^\s*name:\s*"' + re.escape(module) + r'"\s*,', re.M)
    found = set()
    for directory in {str(Path(line).parent) for line in listing.read_text().splitlines()}:
        for bp in (tree / directory).glob("*.bp"):
            if pattern.search(bp.read_text(errors="replace")):
                found.add(directory)
    return found


def prune_targets(tree, log_text, pruned):
    """Map each fatal Soong or Kati diagnostic to one consumer directory, or explain why not."""
    targets, unresolved = {}, []
    lines = [ANSI.sub("", line).rstrip() for line in log_text.splitlines()]
    for line in lines:
        directory = None
        if m := BP_ERROR.match(line):
            directory = str(Path(m[1]).parent)
        elif (m := MK_ERROR.match(line)) and Path(m[1]).name == "Android.mk":
            directory = str(Path(m[1]).parent)
        elif m := PANIC.match(line):
            dirs = declaring_dirs(tree, m[1])
            if len(dirs) != 1:
                unresolved.append(f"{line} (declared in {sorted(dirs) or 'no Blueprint file'})")
                continue
            directory, = dirs
        elif FATAL.match(line) and not line.startswith(("FAILED: ", "fatal errors encountered")):
            unresolved.append(line)
            continue
        else:
            continue
        if directory in (".", "") or directory.startswith(("out/", "/", "..")):
            unresolved.append(f"{line} (outside the source tree)")
        elif protected(directory):
            unresolved.append(f"{line} (required directory {directory}: synchronize its provider instead)")
        elif directory in pruned:
            unresolved.append(f"{line} (already pruned {directory})")
        else:
            targets.setdefault(directory, line)
    if not targets and not unresolved and any(l.startswith("FAILED: ") for l in lines):
        unresolved.append("Soong or Kati failed without a recognized diagnostic")
    return targets, unresolved


def add_marker(tree, directory):
    marker = tree / directory / ".find-ignore"
    if marker.is_symlink() or marker.exists():
        raise ValueError(f"existing finder marker: {directory}")
    if not (tree / directory).is_dir() or (tree / directory).is_symlink():
        raise ValueError(f"not a source directory: {directory}")
    # Same atomic publication as the Car marker.
    with tempfile.TemporaryDirectory(dir=tree.parent) as tmp:
        staged = Path(tmp) / "marker"
        staged.write_bytes(MARKER)
        os.link(staged, marker)


def prune(tree, state, log):
    pruned = load_pruned(state)
    targets, unresolved = prune_targets(tree, log.read_text(errors="replace"), pruned)
    if unresolved:
        print("Diagnostics that pruning cannot resolve:", *unresolved, sep="\n", file=sys.stderr)
        raise ValueError(f"{len(unresolved)} unresolved Soong diagnostics")
    if not targets:
        raise ValueError("no prunable diagnostic")
    with (state / PRUNED).open("a") as record:
        for directory, reason in sorted(targets.items()):
            add_marker(tree, directory)
            record.write(f"{directory}\t{reason}\n")
            record.flush()
            print(f"pruned {directory}: {reason}", flush=True)


def unprune(tree, state, directory):
    pruned = load_pruned(state)
    if directory not in pruned:
        raise ValueError(f"not pruned by this recipe: {directory}")
    marker = tree / directory / ".find-ignore"
    if marker.exists() and marker.read_bytes() != MARKER:
        raise ValueError(f"foreign finder marker: {directory}")
    marker.unlink(missing_ok=True)
    del pruned[directory]
    (state / f"{PRUNED}.tmp").write_text("".join(f"{d}\t{r}\n" for d, r in pruned.items()))
    (state / f"{PRUNED}.tmp").rename(state / PRUNED)


def check_status(tree, state, status_lines):
    """Accept only the recipe's own finder markers among `git status` entries of all projects."""
    allowed = {f"{d}/.find-ignore": MARKER for d in load_pruned(state)}
    allowed[f"{CAR}/.find-ignore"] = CAR_MARKER
    seen, foreign = set(), []
    for line in status_lines:
        project, _, entry = line.rstrip("\n").partition("\t")
        path = f"{project}/{entry[3:]}"
        if entry[:3] == "?? " and path in allowed and (tree / path).read_bytes() == allowed[path]:
            seen.add(path)
        else:
            foreign.append(f"{project}: {entry}")
    missing = sorted(p for p in allowed if p not in seen and not p.startswith(f"{CAR}/"))
    if foreign or missing:
        raise ValueError("unexpected checkout state: " + "; ".join(foreign + [f"missing {p}" for p in missing]))
    print(f"checkout clean apart from {len(seen)} recipe finder markers", flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="cmd", required=True)
    for name in ("product", "prune", "unprune", "status"):
        cmd = sub.add_parser(name)
        cmd.add_argument("tree", type=Path)
        cmd.add_argument("state" if name != "product" else "resolved", type=Path)
        if name == "prune":
            cmd.add_argument("log", type=Path)
        if name == "unprune":
            cmd.add_argument("directory")
    args = p.parse_args()
    if args.cmd == "product":
        publish_product(args.tree, args.resolved)
    elif args.cmd == "prune":
        prune(args.tree, args.state, args.log)
    elif args.cmd == "unprune":
        unprune(args.tree, args.state, args.directory)
    else:
        check_status(args.tree, args.state, sys.stdin.readlines())


if __name__ == "__main__":
    main()
