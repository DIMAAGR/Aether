#!/usr/bin/env python3
"""Adapt the partial r1 checkout to the M05 Soong profile.

The local product compiles system_current against prebuilts/sdk. Soong still parses
every Android.bp it finds, so a consumer outside the APEX roots and their members can stop the
whole analysis. Such a consumer directory receives the upstream Finder marker
.find-ignore, recorded with the triggering error. The Ninja closure check in
inputs.py remains the authority: a pruned provider surfaces as a reachable Error rule.

The recipe changes two kinds of upstream files. The first are metalava API lint
baselines. Metalava checks @RequiresPermission against the Manifest.permission fields
on its classpath, which is now the published SDK. Fields that r1 declares with
@FlaggedApi are absent there. Such a baseline only receives the entries metalava
itself wrote for exactly those permissions, appended to the upstream bytes. Any other
failure stops the build.

The second is the R8 rules file of the system server module defaults. With the SDK
built from source, R8 receives as library jars the transitive libs of
android_system_server_stubs_current, which the non-updatable module-lib stubs take
from non_updatable_api_deps_on_modules. A prebuilt SDK jar carries no transitive libs,
so the strict R8 of service-permission, service-adservices and service-sdksandbox
misses module classes such as android.net.ProxyInfo. The rules file receives
-libraryjars lines for exactly those prebuilt jars, appended to the pinned r1 bytes.
R8 keeps ignore_warnings false.
"""
import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zipfile

from car_sdk import CAR, MARKER as CAR_MARKER, MODULE as CAR_MODULE

HERE = Path(__file__).resolve().parent
PRODUCT = "aether_m05_arm64"
PRODUCT_DIR = "device/aether/m05"
PRODUCT_FILES = ("AndroidProducts.mk", f"{PRODUCT}.mk")
GRAPH = f"out/combined-{PRODUCT}.ninja"
SYSTEM_SDK = "prebuilts/sdk/current/system/android.jar"
PRUNED = "pruned.tsv"
BASELINES = "baselines.tsv"
R8_RECORD = "r8_library.tsv"
# The rules file of framework-system-server-module-optimize-defaults, the Android.bp
# that binds it, and the r1 list of module APIs the non-updatable stubs link.
R8_RULES = "packages/modules/common/proguard/system-server.pro"
R8_PINNED = {
    R8_RULES: "e108f0cd74a32cea18b15113cf77e68a5fb38ee541e19231ab165acaf7f1bd3e",
    "packages/modules/common/proguard/Android.bp": "c638ec05507793ba6f46cc13ddd8834e1e146f6a12a53d85fefe679ad413af69",
}
R8_DEPS_BP = "frameworks/base/api/Android.bp"
R8_DEPS = {
    "sdk_module-lib_current_framework-tethering": "prebuilts/sdk/current/module-lib/framework-tethering.jar",
    "sdk_module-lib_current_framework-connectivity-t": "prebuilts/sdk/current/module-lib/framework-connectivity-t.jar",
    "sdk_system_current_android": "prebuilts/sdk/current/system/android.jar",
}
R8_DEPS_LIST = re.compile(r"^non_updatable_api_deps_on_modules = \[\n((?:    \"[^\"]+\",\n)+)\]$", re.M)
# Where r1 declares Manifest.permission, and the published SDK jars metalava receives.
FRAMEWORK_API = tuple(f"frameworks/base/core/api/{n}current.txt" for n in ("", "system-", "module-lib-"))
SDK_JARS = tuple(f"prebuilts/sdk/current/{n}/android.jar" for n in ("public", "system", "module-lib"))
PERMISSION_CLASS = "android/Manifest$permission.class"
LINT_ERROR = re.compile(r'^\S+\.java:\d+: error: (Cannot find permission field for "android\.permission\.([A-Z0-9_]+)" '
                        r'required by method \S.* \(may be hidden or removed\)) \[MissingPermission\]$')
WROTE_BASELINE = re.compile(r"^metalava wrote updated baseline to (\S+)$")
BASELINE_DEST = re.compile(r'^\s*"([^"\s]+-lint-baseline\.txt)"\)$')
MARKER = b"Aether M05: Soong consumer outside the role package closure.\n"
# Never pruned, nor any ancestor: the three APEX roots, their member apps and the
# frameworks/base root with its flag declarations. Their other subdirectories remain
# eligible; a pruned provider still surfaces as an Error rule in the Ninja closure.
REQUIRED = (
    "packages/modules/Permission/PermissionController",
    "packages/modules/Permission/SafetyCenter/Resources",
    "packages/modules/ExtServices/apex",
    "packages/modules/AdServices/apex",
    "packages/modules/AdServices/adservices/apk",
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


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def load_baselines(state):
    path = state / BASELINES
    if not path.exists():
        return {}
    entries = {}
    for line in path.read_text().splitlines():
        dest, upstream, final, names = line.split("\t")
        entries[dest] = (upstream, final, names)
    return entries


def committed(tree, path):
    """Bytes of a tracked file at its project's HEAD, from the project that owns it."""
    directory = (tree / path).parent
    top = Path(subprocess.check_output(["git", "-C", directory, "rev-parse", "--show-toplevel"], text=True).strip())
    relative = (tree / path).resolve().relative_to(top.resolve())
    return subprocess.check_output(["git", "-C", top, "show", f"HEAD:{relative.as_posix()}"])


def baseline_entries(text):
    """Metalava baseline entries as {header: message lines}, in file order."""
    entries, header = {}, None
    for line in text.splitlines():
        if not line.strip() or line.startswith("// Baseline format: "):
            header = None
        elif line.startswith(" "):
            if header is None:
                raise ValueError(f"baseline message without entry: {line!r}")
            entries[header].append(line)
        else:
            if line in entries:
                raise ValueError(f"duplicate baseline entry: {line}")
            header = line
            entries[header] = []
    return entries


def flagged_permissions(tree):
    """Manifest.permission fields that r1 declares with @FlaggedApi."""
    names = set()
    for api in FRAMEWORK_API:
        inside = False
        for line in (tree / api).read_text().splitlines():
            if line.startswith("  public static final class Manifest.permission {"):
                inside = True
            elif inside and line == "  }":
                inside = False
            elif inside and (m := re.fullmatch(r'    field @FlaggedApi\("[^"]+"\) public static final String '
                                                r'([A-Z0-9_]+) = "android\.permission\.\1";', line)):
                names.add(m[1])
    return names


def sdk_fields(tree, name):
    """Whether any published SDK jar declares the permission field (UTF-8 constant entry)."""
    entry = b"\x01" + len(name).to_bytes(2, "big") + name.encode()
    found = False
    for jar in SDK_JARS:
        with zipfile.ZipFile(tree / jar) as archive:
            found |= entry in archive.read(PERMISSION_CLASS)
    return found


def lint_failures(tree, log_text):
    """Split a failed build log into metalava API lint failures; refuse anything else."""
    lines = [ANSI.sub("", line).rstrip() for line in log_text.splitlines()]
    blocks = []
    for line in lines:
        if line.startswith("FAILED: "):
            outputs = line.split()[1:]
            if not any(o.endswith("/everything/api_lint.timestamp") for o in outputs):
                raise ValueError(f"build failure other than API lint: {line[:200]}")
            blocks.append(dict(errors=set(), wrote=None, dest=None))
        elif blocks:
            block = blocks[-1]
            if m := LINT_ERROR.match(line):
                block["errors"].add((m[1], m[2]))
            elif ": error: " in line or line.startswith("error: "):
                raise ValueError(f"API lint error outside the flagged-permission rule: {line[:200]}")
            elif m := WROTE_BASELINE.match(line):
                block["wrote"] = Path(m[1])
            elif m := BASELINE_DEST.match(line):
                block["dest"] = m[1]
    if not blocks:
        raise ValueError("no failed build step in log")
    sandbox = (tree / "out/soong/.temp/sbox").resolve()
    for block in blocks:
        if not block["errors"] or not block["wrote"] or not block["dest"]:
            raise ValueError("API lint failure without errors, updated baseline or upstream baseline file")
        if not block["wrote"].resolve().is_relative_to(sandbox):
            raise ValueError(f"updated baseline outside the Soong sandbox: {block['wrote']}")
        dest = Path(block["dest"])
        if dest.is_absolute() or ".." in dest.parts or dest.parts[0] in ("out", "prebuilts", "build"):
            raise ValueError(f"unexpected baseline destination: {dest}")
    return blocks


def extend_baselines(tree, state, log):
    """Append metalava's own entries for flagged permissions absent from the published SDK."""
    blocks = lint_failures(tree, log.read_text(errors="replace"))
    recorded = load_baselines(state)
    flagged = flagged_permissions(tree)
    merged = {}
    for block in blocks:
        dest = block["dest"]
        if dest in recorded:
            raise ValueError(f"baseline already extended and still failing: {dest}")
        for _, name in block["errors"]:
            if name not in flagged:
                raise ValueError(f"android.permission.{name} is not a flagged r1 Manifest.permission field")
            if sdk_fields(tree, name):
                raise ValueError(f"android.permission.{name} exists in the published SDK")
        upstream = committed(tree, dest)
        if (tree / dest).read_bytes() != upstream:
            raise ValueError(f"modified upstream baseline: {dest}")
        current = baseline_entries(upstream.decode())
        updated = baseline_entries(block["wrote"].read_text())
        added = {h: m for h, m in updated.items() if h not in current}
        messages = {m[0].strip() for m in added.values() if len(m) == 1}
        if (any(not h.startswith("MissingPermission: ") or len(m) != 1 for h, m in added.items())
                or messages != {text for text, _ in block["errors"]}):
            raise ValueError(f"updated baseline differs from the reported lint errors: {dest}")
        text = "".join(f"{h}\n" + "".join(f"{l}\n" for l in m) + "\n" for h, m in added.items())
        data = upstream + (b"" if upstream.endswith(b"\n") else b"\n") + b"\n" + text.encode()
        names = ",".join(sorted({n for _, n in block["errors"]}))
        if dest in merged and merged[dest][0] != data:
            raise ValueError(f"conflicting baseline extensions: {dest}")
        merged[dest] = (data, sha256(upstream), names)
    with (state / BASELINES).open("a") as record:
        for dest, (data, upstream, names) in sorted(merged.items()):
            target = tree / dest
            with tempfile.NamedTemporaryFile(dir=tree.parent, delete=False) as tmp:
                tmp.write(data)
            os.chmod(tmp.name, target.stat().st_mode & 0o777)
            os.replace(tmp.name, target)
            record.write(f"{dest}\t{upstream}\t{sha256(data)}\t{names}\n")
            record.flush()
            print(f"extended {dest}: {names}", flush=True)


def r8_rules(upstream):
    """The pinned r1 rules file with the library jars appended. R8 resolves the
    paths against the directory of the rules file."""
    up = "../" * len(Path(R8_RULES).parent.parts)
    text = ("\n# Aether M05: library jars that r1 R8 receives through the transitive libs of\n"
            "# android_system_server_stubs_current when the SDK is built from source\n"
            "# (non_updatable_api_deps_on_modules in frameworks/base/api/Android.bp).\n"
            + "".join(f"-libraryjars {up}{jar}\n" for jar in R8_DEPS.values()))
    return upstream + (b"" if upstream.endswith(b"\n") else b"\n") + text.encode()


def r8_upstream(tree):
    """Bytes of the pinned r1 rules file, after checking its binding and the r1 list."""
    for path, digest in R8_PINNED.items():
        data = committed(tree, path)
        if sha256(data) != digest:
            raise ValueError(f"{path} differs from r1")
        if path != R8_RULES and (tree / path).read_bytes() != data:
            raise ValueError(f"modified upstream file: {path}")
    deps_bp = committed(tree, R8_DEPS_BP)
    if (tree / R8_DEPS_BP).read_bytes() != deps_bp:
        raise ValueError(f"modified upstream file: {R8_DEPS_BP}")
    m = R8_DEPS_LIST.search(deps_bp.decode())
    if not m or sorted(re.findall(r'"([^"]+)"', m[1])) != sorted(R8_DEPS):
        raise ValueError(f"non_updatable_api_deps_on_modules in {R8_DEPS_BP} differs from r1")
    return committed(tree, R8_RULES)


def r8_record(tree):
    upstream = r8_upstream(tree)
    jars = ",".join(f"{jar}={sha256((tree / jar).read_bytes())}" for jar in R8_DEPS.values())
    return f"{R8_RULES}\t{sha256(upstream)}\t{sha256(r8_rules(upstream))}\t{jars}\n"


def load_r8(state):
    path = state / R8_RECORD
    return path.read_text() if path.exists() else None


def apply_r8(tree, state):
    """Append the r1 library jars to the system server R8 rules, once and verifiably."""
    record = r8_record(tree)
    previous = load_r8(state)
    if previous is not None and previous != record:
        raise ValueError(f"{R8_RECORD} differs from the checkout")
    upstream = committed(tree, R8_RULES)
    data = r8_rules(upstream)
    target = tree / R8_RULES
    current = target.read_bytes()
    if current not in (upstream, data):
        raise ValueError(f"modified upstream file: {R8_RULES}")
    if current != data:
        with tempfile.NamedTemporaryFile(dir=tree.parent, delete=False) as tmp:
            tmp.write(data)
        os.chmod(tmp.name, target.stat().st_mode & 0o777)
        os.replace(tmp.name, target)
    (state / f"{R8_RECORD}.tmp").write_text(record)
    (state / f"{R8_RECORD}.tmp").rename(state / R8_RECORD)
    print(f"R8 library jars in {R8_RULES}: {', '.join(R8_DEPS.values())}", flush=True)


def check_status(tree, state, status_lines):
    """Accept only the recipe's finder markers and extended baselines among `git status` entries."""
    allowed = {f"{d}/.find-ignore": MARKER for d in load_pruned(state)}
    allowed[f"{CAR}/.find-ignore"] = CAR_MARKER
    baselines = load_baselines(state)
    seen, foreign = set(), []
    for line in status_lines:
        project, _, entry = line.rstrip("\n").partition("\t")
        path = f"{project}/{entry[3:]}"
        if entry[:3] == "?? " and path in allowed and (tree / path).read_bytes() == allowed[path]:
            seen.add(path)
        elif entry[:3] == " M " and path == R8_RULES and load_r8(state) is not None:
            if load_r8(state) != r8_record(tree) or (tree / path).read_bytes() != r8_rules(committed(tree, path)):
                foreign.append(f"{project}: {entry} (R8 rules differ from record)")
            else:
                seen.add(path)
        elif entry[:3] == " M " and path in baselines:
            upstream, final, _ = baselines[path]
            original, data = committed(tree, path), (tree / path).read_bytes()
            if sha256(original) != upstream or sha256(data) != final or not data.startswith(original):
                foreign.append(f"{project}: {entry} (baseline differs from record)")
            else:
                seen.add(path)
        else:
            foreign.append(f"{project}: {entry}")
    missing = sorted(p for p in [*allowed, *baselines] if p not in seen and not p.startswith(f"{CAR}/"))
    if foreign or missing:
        raise ValueError("unexpected checkout state: " + "; ".join(foreign + [f"missing {p}" for p in missing]))
    print(f"checkout clean apart from {len(seen)} recipe finder markers, baselines and R8 rules", flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="cmd", required=True)
    for name in ("product", "prune", "unprune", "status", "baseline", "r8"):
        cmd = sub.add_parser(name)
        cmd.add_argument("tree", type=Path)
        cmd.add_argument("state" if name != "product" else "resolved", type=Path)
        if name in ("prune", "baseline"):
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
    elif args.cmd == "baseline":
        extend_baselines(args.tree, args.state, args.log)
    elif args.cmd == "r8":
        apply_r8(args.tree, args.state)
    else:
        check_status(args.tree, args.state, sys.stdin.readlines())


if __name__ == "__main__":
    main()
