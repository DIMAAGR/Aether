"""Manual, source-only governance report. Never launches guest code or libtest."""
import argparse
import csv
import io
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

if __package__:
    from . import site_catalog
    from .review import QUEUE_HEADER, SCOPES
else:
    import site_catalog
    from review import QUEUE_HEADER, SCOPES


def profiles(features):
    """Expand local Cargo feature edges, not optional dependency capabilities.

    Each diagnostic is inspected independently, with and without telemetry.
    Equal closures are aliases of one scan. This is not a compiler matrix.
    """
    def expand(roots):
        pending, seen = list(roots), set()
        while pending:
            feature = pending.pop()
            if feature in seen:
                continue
            if feature not in features or not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.-]*", feature):
                raise ValueError(f"unresolved local feature {feature!r}")
            seen.add(feature)
            for edge in features[feature]:
                if not edge.startswith("dep:") and "/" not in edge:
                    pending.append(edge)
        return tuple(sorted(seen))

    if "no-default" in features:
        raise ValueError("reserved profile name")
    roots = {"no-default": (), "default": ("default",) if "default" in features else ()}
    roots.update({name: (name,) for name in sorted(features) if name not in {"telemetry", "default"}})
    return {name + suffix: expand(base + extra) for name, base in roots.items()
            for suffix, extra in (("", ()), ("+telemetry", ("telemetry",)))}


def complete(data):
    """The interactive queue accepts pending work. A final report must not."""
    rows = csv.DictReader(io.StringIO(data.decode()), delimiter="\t")
    if rows.fieldnames != QUEUE_HEADER.split("\t"):
        return False
    count = 0
    for row in rows:
        if (None in row or row.get("status") not in {"kept", "changed"}
                or any(not (row[key] or "").strip() for key in rows.fieldnames)
                or row["evidence"].strip() == "-"):
            return False
        count += 1
    return count > 0


def collect(root, out, run=subprocess.run, *, require_sites=False, site_decisions=None):
    """Write one immutable set of receipts. Never read a failed producer's output."""
    out.mkdir(mode=0o700)
    tools = root / "tools/architecture"
    python = [sys.executable, "-B"]
    binary = tools / "target/debug/architecture"
    failed = False

    def step(name, command, cwd=root, *, ready=True, require_review=False, variant=None):
        nonlocal failed
        destination = out / (name + ".stdout")
        result = dict(name=name, cwd=str(cwd.relative_to(root)), argv=list(map(str, command)),
                      code=None, status="blocked")
        if ready:
            with destination.open("xb") as stdout, (out / (name + ".stderr")).open("xb") as stderr:
                try:
                    result["code"] = run(command, cwd=cwd, stdout=stdout, stderr=stderr,
                                         check=False).returncode
                except OSError as error:
                    result.update(status="unavailable", error=str(error))
                else:
                    result["status"] = "passed" if result["code"] == 0 else "failed"
            if require_review and result["code"] == 0:
                try:
                    if not complete(destination.read_bytes()):
                        result["status"] = "incomplete"
                except (UnicodeError, csv.Error) as error:
                    result.update(status="incomplete", error=str(error))
            if variant is not None and result["code"] == 0:
                try:
                    report = site_catalog.inspect(sources, *variant, destination.read_bytes(),
                                                  decisions.get(variant))
                    (out / (name + ".json")).write_text(json.dumps(report) + "\n")
                    result.update(pending=report["pending"], gaps=report["gaps"],
                                  complete=report["complete"])
                    if require_sites and not report["complete"]:
                        result["status"] = "incomplete"
                except (ValueError, OSError) as error:
                    result.update(status="incomplete", error=str(error))
        with (out / "results.jsonl").open("a", encoding="utf-8") as stream:
            print(json.dumps(result, sort_keys=True), file=stream)
        ok = result["status"] == "passed"
        failed |= not ok
        print(name, result["status"], result["code"], flush=True)
        return ok

    step("legacy", [*python, tools / "inventory.py", "check", tools / "legacy.json"])
    # A consumer can switch to a different frozen input without changing
    # either file's hash. This independent check does not require a build.
    step("consumers", [*python, tools / "consumers.py", "check"])
    step("migration", [*python, tools / "migration.py"])
    built = step("build", ["cargo", "build", "--locked", "--manifest-path", tools / "Cargo.toml",
                           "--target-dir", tools / "target", "--bin", "architecture"])
    for scope in ("core", *SCOPES):
        folder = root if scope == "core" else root / "interfaces" / scope
        calls = "calls-" + scope
        ready = step(calls, [binary, "--calls"], folder, ready=built)
        flags = [] if scope == "core" else ["--scope", scope]
        step("review-" + scope, [*python, tools / "review.py", *flags, out / (calls + ".stdout")],
             ready=ready, require_review=True)
        step("macros-" + scope, [binary, "--macro-arguments"], folder, ready=built)

    manifest = tomllib.loads((root / "Cargo.toml").read_text())
    groups = {}
    for label, names in profiles(manifest["features"]).items():
        groups.setdefault(names, []).append(label)
    matrix = {f"graph-{index}": dict(features=features, profiles=labels)
              for index, (features, labels) in enumerate(groups.items())}
    (out / "profiles.json").write_text(json.dumps(matrix, indent=2) + "\n")
    for name, entry in matrix.items():
        step(name, [binary, *entry["features"]], ready=built)

    # The executable imports the library but has its own lexical namespace.
    # Do not inject runtime feature names into independent interface crates.
    scans = {f"sites-{target}-{index}": (target, features)
             for index, features in enumerate(groups) for target in ("lib", "bin")}
    scans.update({f"sites-{scope}": (scope, ()) for scope in SCOPES})
    decisions = {}
    integrity = {"stable": False, "require_sites": require_sites}
    if site_decisions is not None:
        try:
            decisions = site_catalog.load(site_decisions)
            if set(decisions) - set(scans.values()):
                raise ValueError("orphan site variants")
        except (ValueError, OSError) as error:
            # A bad review must fail the report without hiding fresh scans.
            decisions = {}
            integrity["review_error"] = str(error)
            failed = True
    try:
        sources = site_catalog.snapshot(root) if built else {}
        for name, variant in scans.items():
            target, features = variant
            step(name, [binary, "--sites", target, *features], ready=built, variant=variant)
        integrity["stable"] = built and sources == site_catalog.snapshot(root)
    except (ValueError, OSError) as error:
        integrity["error"] = str(error)
    (out / "site-integrity.json").write_text(json.dumps(integrity) + "\n")
    failed |= not integrity["stable"]
    return int(failed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path, help="new directory outside the source tree")
    parser.add_argument("--site-decisions", type=Path, help="reviewed site decisions JSON")
    parser.add_argument("--require-sites", action="store_true", help="require complete site review")
    parser.add_argument("--requirements-base", help="incremental AET-241 review since a Git revision")
    parser.add_argument("--graph", type=Path, help="local GitNexus edge snapshot")
    parser.add_argument("--answers", type=Path, help="semantic evidence references by unit and requirement")
    args = parser.parse_args()
    if args.requirements_base:
        if args.require_sites or args.site_decisions:
            parser.error("site validation requires the full report")
        if __package__:
            from . import requirements
        else:
            import requirements
        sys.exit(requirements.report(Path(__file__).resolve().parents[2], args.report.absolute(),
                                     args.requirements_base,
                                     json.loads(args.graph.read_text()) if args.graph else None,
                                     json.loads(args.answers.read_text()) if args.answers else None))
    if args.graph or args.answers:
        parser.error("--graph and --answers require --requirements-base")
    sys.exit(collect(Path(__file__).resolve().parents[2], args.report.absolute(),
                     site_decisions=args.site_decisions, require_sites=args.require_sites))
