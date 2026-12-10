#!/usr/bin/env python3
"""Measure, without building, the r1 library context of the strict system server R8.

With the SDK built from source, Soong r1 gives the R8 of a system_server_current
module the RepackagedHeaderJars of ext and framework and of the legacy core
platform libraries as -libraryjars (java.go sdkDeps, dex.go). The prebuilt SDK
product gives none of them. This tool reads the Ninja graph of the current
analysis and changes nothing in the tree or in out/:

    r8_libraries.py snapshot TREE STATE   # current R8 command and outputs
    r8_libraries.py measure TREE STATE    # closure of the header jars

snapshot copies, for the three R8 edges, the command, proguard_configuration,
proguard_dictionary, proguard_usage.zip and the dex jar into STATE/r8-before, so
the outputs can later be compared with a rebuilt context. measure lists the
header jar outputs of the four libraries, audits their Ninja closure like the
APEX roots (Soong Error rules, inputs without rule or file, validations) and
dry-runs them: steps still to run, metalava invocations and the modules and
projects those steps belong to.
"""
import argparse
import collections
import hashlib
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from inputs import closure_inputs, explain  # noqa: E402
from workspace import GRAPH  # noqa: E402

NINJA = "prebuilts/build-tools/linux-x86/bin/ninja"
# Module directory of each library the upstream R8 receives (config.go r1).
LIBRARIES = {
    "framework": ["frameworks/base"],
    "ext": ["frameworks/base"],
    "legacy.core.platform.api.stubs": ["build/soong/java/core-libraries"],
    "core-lambda-stubs": ["libcore", "prebuilts/module_sdk/art/current/sdk"],
}
R8_MODULES = {
    "service-permission": "packages/modules/Permission/service/service-permission.impl",
    "service-adservices": "packages/modules/AdServices/adservices/service/service-adservices.impl",
    "service-sdksandbox": "packages/modules/AdServices/sdksandbox/service/service-sdksandbox.impl",
}
DESCRIPTION = re.compile(r"//([^:\s]+):([^\s]+)")


def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def targets(tree):
    outputs, errors = {}, set()
    with subprocess.Popen([NINJA, "-f", GRAPH, "-t", "targets", "all"], cwd=tree, text=True,
                          stdout=subprocess.PIPE) as listing:
        for line in listing.stdout:
            path, _, rule = line.rstrip("\n").rpartition(": ")
            outputs[path] = rule
            if rule.startswith("g.") and rule.endswith(".Error"):
                errors.add(path)
        if listing.wait():
            raise RuntimeError("Ninja could not list build targets")
    return outputs, errors


def r8_edges(tree, outputs, edges):
    """(proguard_dictionary, dex jars) of the R8 variant each APEX depends on, per module.

    The R8 rule of Soong r1 writes the dex jar below <variant>/dex/ and the
    dictionary, configuration and usage beside it; the APEX consumes the dex jar.
    """
    roots = [line.split("\t")[2] for line in edges.read_text().splitlines() if line.split("\t")[0] == line.split("\t")[1]]
    found = {}
    for name, directory in R8_MODULES.items():
        cands = [p for p in outputs if p.startswith(f"out/soong/.intermediates/{directory}/")
                 and p.endswith("/proguard_dictionary")]
        used = []
        for c in cands:
            variant = str(Path(c).parent)
            jars = sorted(p for p in outputs if p.startswith(f"{variant}/dex/") and p.endswith(".jar"))
            if any(subprocess.run([NINJA, "-f", GRAPH, "-t", "path", root, j], cwd=tree, text=True,
                                  capture_output=True).returncode == 0 for root in roots for j in jars):
                used.append((c, jars))
        if len(used) != 1:
            raise ValueError(f"{name}: expected one R8 edge used by an APEX, found {used} of {cands}")
        found[name] = used[0]
    return found


def snapshot(tree, state):
    outputs, _ = targets(tree)
    dest = state / "r8-before"
    dest.mkdir(exist_ok=True)
    record = {}
    for name, (dictionary, jars) in r8_edges(tree, outputs, state / "edges.tsv").items():
        variant = Path(dictionary).parent
        query = subprocess.check_output([NINJA, "-f", GRAPH, "-t", "query", dictionary], cwd=tree, text=True)
        command = subprocess.check_output([NINJA, "-f", GRAPH, "-t", "commands", "-s", dictionary], cwd=tree, text=True)
        out = dest / name
        out.mkdir(exist_ok=True)
        (out / "query.txt").write_text(query)
        (out / "command.sh").write_text(command)
        files = {}
        for f in ("proguard_configuration", "proguard_dictionary", "proguard_usage.zip"):
            shutil.copyfile(tree / variant / f, out / f)
            files[f] = sha(out / f)
        for j in jars:
            shutil.copyfile(tree / j, out / Path(j).name)
            files[Path(j).name] = sha(out / Path(j).name)
        libs = re.findall(r"-libraryjars\s+(\S+)", (out / "proguard_configuration").read_text())
        record[name] = dict(edge=dictionary, outputs=jars, sha256=files, libraryjars=libs)
        print(f"{name}: {len(libs)} -libraryjars entries; {', '.join(f'{k}={v[:12]}' for k, v in files.items())}")
    (dest / "record.json").write_text(json.dumps(record, indent=2) + "\n")


def measure(tree, state):
    outputs, errors = targets(tree)
    report = {"libraries": {}}
    chosen = []
    for lib, dirs in LIBRARIES.items():
        cands = sorted(p for p in outputs for d in dirs
                       if p.startswith(f"out/soong/.intermediates/{d}/{lib}/") and Path(p).name == f"{lib}.jar"
                       and Path(p).parent.name in ("turbine-combined", "turbine", "combined"))
        report["libraries"][lib] = {"candidates": cands}
        print(f"{lib}: {len(cands)} header jar candidate(s)")
        for c in cands:
            print(f"  {c} ({outputs[c]})")
        header = [c for c in cands if Path(c).parent.name == "turbine-combined"] or cands
        if header:
            chosen.append(header[0])
            report["libraries"][lib]["header"] = header[0]
    command = [NINJA, "-f", GRAPH, "-t"]
    cache = {"inputs": {}, "validations": {}}
    blocked = False
    for target in chosen:
        inputs, via = closure_inputs(command, tree, target, set(outputs), cache, target)
        failed = sorted(errors.intersection(inputs | {target}))
        missing = sorted(p for p in inputs if p not in outputs and not (tree / p).exists())
        report["libraries"][next(k for k, v in report["libraries"].items() if v.get("header") == target)].update(
            inputs=len(inputs), error_rules=failed, missing=missing)
        print(f"{target}: {len(inputs)} inputs, {len(failed)} Soong Error rule(s), {len(missing)} input(s) without rule or file")
        for output in failed[:40]:
            print("  error rule:", output)
            for node in explain(command, tree, target, output, via, cache):
                print(f"    {node}")
        for path in missing[:40]:
            print("  missing:", path)
        blocked |= bool(failed or missing)
    plan = subprocess.run([NINJA, "-f", GRAPH, "-n", *chosen], cwd=tree, text=True, capture_output=True)
    (state / "r8-libraries-plan.log").write_text(plan.stdout + plan.stderr)
    steps = [l for l in plan.stdout.splitlines() if l.startswith("[")]
    verbose = subprocess.run([NINJA, "-f", GRAPH, "-n", "-v", *chosen], cwd=tree, text=True, capture_output=True)
    (state / "r8-libraries-plan-verbose.log").write_text(verbose.stdout + verbose.stderr)
    # Verbose dry runs print each command after its [k/n] status; count those running metalava.
    metalava = sum(bool(re.search(r"\bmetalava\b", re.sub(r"^\[\d+/\d+\] ", "", l)))
                   for l in verbose.stdout.splitlines() if l.startswith("["))
    modules = collections.Counter()
    for l in steps:
        m = DESCRIPTION.search(l)
        if m:
            modules[(m.group(1), m.group(2))] += 1
    dirs = collections.Counter(d for d, _ in modules.elements())
    top = collections.Counter()
    for d, n in dirs.items():
        parts = d.split("/")
        top["/".join(parts[:3] if parts[0] in ("packages", "external", "prebuilts") else parts[:2])] += n
    report.update(dry_run_status=plan.returncode, steps=len(steps), metalava_commands=metalava,
                  modules=len(modules), steps_by_project=dict(top.most_common()), blocked=blocked)
    (state / "r8-libraries.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"dry run: status {plan.returncode}, {len(steps)} steps, {metalava} commands running metalava, "
          f"{len(modules)} modules")
    for project, n in top.most_common(60):
        print(f"  {n:6d}  {project}")
    if blocked or plan.returncode:
        sys.exit(1)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("command", choices=("snapshot", "measure"))
    p.add_argument("tree", type=Path)
    p.add_argument("state", type=Path)
    a = p.parse_args()
    (snapshot if a.command == "snapshot" else measure)(a.tree, a.state)


if __name__ == "__main__":
    main()
