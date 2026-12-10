#!/usr/bin/env python3
"""Measure, without building, the r1 library context of the strict system server R8.

With the SDK built from source, Soong r1 gives the R8 of a system_server_current
module the RepackagedHeaderJars of ext and framework and of the legacy core
platform libraries as -libraryjars (java.go sdkDeps, dex.go). The prebuilt SDK
product gives none of them. This tool reads the Ninja graph of the current
analysis and changes nothing in the tree or in out/:

    r8_libraries.py snapshot TREE STATE   # current R8 command and outputs
    r8_libraries.py measure TREE STATE    # closure of the header jars
    r8_libraries.py rerun TREE STATE      # the same R8, unchanged and in the r1 context

rerun runs the snapshotted r8 invocation twice into STATE/r8-after: unchanged
(control, which must reproduce the build outputs) and with the library context
of the SDK built from source, in the order of dex.go r1: the proguard-raise
header jars, the bootclasspath (android_system_server_stubs_current if Ninja
has it up to date, otherwise the prebuilt system-server jar, recorded), the
classpath without the prebuilt SDK and the transitive libs including the three
module jars of the stubs. The r1 system-server.pro from git HEAD replaces the
patched one. Neither run writes to out/ or to the checkout.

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
import os
import re
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from inputs import closure_inputs, explain  # noqa: E402
from workspace import GRAPH, R8_DEPS, R8_PINNED, R8_RULES  # noqa: E402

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


PREBUILT_SDK = ("prebuilts/sdk/current/system-server/android.jar", "prebuilts/sdk/tools/core-lambda-stubs.jar")
SYSTEM_SERVER_STUBS = "android_system_server_stubs_current"
OUTPUT_FLAGS = {"--output": "dex", "-printmapping": "proguard_dictionary",
                "-printconfiguration": "proguard_configuration", "-printusage": "unused.txt",
                "--deps-file": "deps.d"}


def r8_args(command):
    """The r8 invocation inside the shell command Soong r1 writes for an R8 edge."""
    segments = [s for s in command.strip().split(" && ") if s.startswith("out/host/linux-x86/bin/r8 ")]
    if len(segments) != 1:
        raise ValueError("expected one r8 invocation in the R8 command")
    return shlex.split(segments[0])


def library_lines(args):
    return [args[i + 1] for i, a in enumerate(args) if a == "-libraryjars"]


def upstream_args(args, raise_jars, boot, rules_copy, transitive_extra):
    """Rewrite the prebuilt-SDK R8 arguments into the r1 order of dex.go for useModule.

    proguard-raise jars first, then the bootclasspath, the classpath without the
    prebuilt SDK jars, and the transitive libs plus the stubs' own module libs.
    """
    lines = library_lines(args)
    if len(lines) != 2:
        raise ValueError(f"expected classpath and transitive -libraryjars, found {len(lines)}")
    classpath = lines[0].split(":")
    if classpath[:2] != list(PREBUILT_SDK):
        raise ValueError(f"classpath does not start with the prebuilt SDK: {classpath[:2]}")
    new_lines = [":".join(raise_jars), ":".join(boot), ":".join(classpath[2:]),
                 ":".join(lines[1].split(":") + transitive_extra)]
    out, i, replaced = [], 0, False
    while i < len(args):
        if args[i] == "-libraryjars":
            if not replaced:
                for line in new_lines:
                    out += ["-libraryjars", line]
                replaced = True
            i += 2
            continue
        if args[i] == "-include" and args[i + 1] == R8_RULES:
            out += ["-include", str(rules_copy)]
            i += 2
            continue
        out.append(args[i])
        i += 1
    return out


def redirect(args, directory):
    out = list(args)
    for i, a in enumerate(args[:-1]):
        if a in OUTPUT_FLAGS:
            out[i + 1] = str(directory / OUTPUT_FLAGS[a])
    return out


def up_to_date(tree, target):
    plan = subprocess.run([NINJA, "-f", GRAPH, "-n", target], cwd=tree, text=True, capture_output=True)
    text = plan.stdout + plan.stderr  # ninja may print its status on either stream
    return plan.returncode == 0 and "ninja: no work to do." in text, text.splitlines()[-3:]


def rerun(tree, state, java_home):
    """Run the snapshotted R8 again, unchanged and with the r1 library context, outside out/."""
    record = json.loads((state / "r8-before" / "record.json").read_text())
    measured = json.loads((state / "r8-libraries.json").read_text())
    headers = {k: v.get("header") for k, v in measured["libraries"].items()}
    if not all(headers.values()) or measured["steps"] != 0 or measured["blocked"]:
        raise ValueError(f"header jars are not all built: {headers}, steps {measured['steps']}")
    for h in headers.values():
        fresh, last = up_to_date(tree, h)
        if not fresh:
            raise ValueError(f"{h} is not up to date: {last}")
    # java.go sdkDeps r1: LegacyCorePlatformBootclasspathLibraries, then FrameworkLibraries.
    raise_jars = [headers[k] for k in ("legacy.core.platform.api.stubs", "core-lambda-stubs", "ext", "framework")]
    outputs, _ = targets(tree)
    stubs = sorted(p for p in outputs if f"/{SYSTEM_SERVER_STUBS}/" in p
                   and p.endswith(f"/turbine-combined/{SYSTEM_SERVER_STUBS}.jar"))
    stubs_fresh = [s for s in stubs if up_to_date(tree, s)[0]]
    boot = [stubs_fresh[0] if stubs_fresh else PREBUILT_SDK[0], headers["core-lambda-stubs"]]
    upstream_rules = subprocess.check_output(["git", "-C", tree / "packages/modules/common", "show",
                                              "HEAD:proguard/system-server.pro"])
    if hashlib.sha256(upstream_rules).hexdigest() != R8_PINNED[R8_RULES]:
        raise ValueError("system-server.pro at HEAD differs from the r1 pin")
    dest = state / "r8-after"
    dest.mkdir(exist_ok=True)
    rules_copy = (dest / "system-server.pro").resolve()
    rules_copy.write_bytes(upstream_rules)
    # Soong's jar-wrapper.sh runs the java of PATH.
    java_home = Path(java_home).resolve()
    if not (java_home / "bin/java").is_file():
        raise ValueError(f"no java in {java_home}")
    env = dict(os.environ, PATH=f"{java_home}/bin:{os.environ['PATH']}", JAVA_HOME=str(java_home))
    java = subprocess.run(["java", "-version"], env=env, text=True, capture_output=True).stderr.strip()
    result = dict(java=java, raise_jars=raise_jars, bootclasspath=boot, system_server_stubs=stubs,
                  system_server_stubs_built=bool(stubs_fresh), modules={})
    for name, before in record.items():
        args = r8_args((state / "r8-before" / name / "command.sh").read_text())
        variants = {"control": args,
                    "upstream": upstream_args(args, raise_jars, boot, rules_copy, list(R8_DEPS.values()))}
        result["modules"][name] = {}
        for variant, vargs in variants.items():
            out = (dest / name / variant).resolve()
            if out.exists():
                shutil.rmtree(out)
            (out / "dex").mkdir(parents=True)
            final = redirect(vargs, out)
            (out / "args.json").write_text(json.dumps(final, indent=1) + "\n")
            run = subprocess.run(final, cwd=tree, env=env, text=True, capture_output=True)
            (out / "r8.log").write_text(run.stdout + run.stderr)
            dex = {p.name: sha(p) for p in sorted((out / "dex").glob("classes*.dex"))}
            result["modules"][name][variant] = dict(status=run.returncode, dex=dex,
                                                    libraryjars=library_lines(final),
                                                    **{f: sha(out / f) for f in ("proguard_dictionary", "unused.txt")
                                                       if (out / f).exists()})
            print(f"{name} {variant}: exit {run.returncode}, " + ", ".join(f"{k}={v[:12]}" for k, v in dex.items()))
            if run.returncode:
                print(run.stderr[-3000:])
    (dest / "record.json").write_text(json.dumps(result, indent=2) + "\n")
    if any(v["status"] for m in result["modules"].values() for v in m.values()):
        sys.exit(1)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("command", choices=("snapshot", "measure", "rerun"))
    p.add_argument("tree", type=Path)
    p.add_argument("state", type=Path)
    p.add_argument("--java-home", type=Path, help="JDK for the r8 wrapper (rerun)")
    a = p.parse_args()
    if a.command == "rerun":
        rerun(a.tree, a.state, a.java_home or a.tree / "prebuilts/jdk/jdk21/linux-x86")
    else:
        (snapshot if a.command == "snapshot" else measure)(a.tree, a.state)


if __name__ == "__main__":
    main()
