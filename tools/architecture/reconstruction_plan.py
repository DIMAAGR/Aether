"""Validate an explicit projection of a reviewed checkout. No execution or discovery."""
from copy import deepcopy
from graphlib import TopologicalSorter
from hashlib import sha256
import json
from pathlib import Path
import re

from . import focused, python_case, reconstruction_catalog


def fingerprint(snapshot):
    return sha256(json.dumps(snapshot, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def _check(condition, message):
    if not condition:
        raise ValueError(message)


def _label(value):
    return isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.:-]*", value)


def _unique(values, predicate):
    return (isinstance(values, list) and all(predicate(v) for v in values)
            and len(values) == len(set(values)))


def _relative(value):
    return (isinstance(value, str) and value not in ("", ".") and not Path(value).is_absolute()
            and ".." not in Path(value).parts and Path(value).as_posix() == value)


def _projection(snapshot, specification):
    _check(isinstance(snapshot, dict) and set(snapshot) == {"revision", "local", "files"}
           and isinstance(snapshot["revision"], str)
           and re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", snapshot["revision"]), "invalid snapshot")
    files = snapshot["files"]
    _check(isinstance(files, dict) and all(_relative(p) and isinstance(h, str)
           and re.fullmatch(r"[a-f0-9]{64}", h) for p, h in files.items())
           and _unique(snapshot["local"], lambda p: _relative(p) and p in files), "invalid sources")
    _check(isinstance(specification, dict) and set(specification) == {"snapshot_sha256", "cases"}
           and isinstance(specification["cases"], list)
           and fingerprint(snapshot) == specification["snapshot_sha256"], "snapshot drift")
    return files


def _validate_row(row, catalog, files, expected):
    _check(isinstance(row, dict) and set(row) == {
        "id", "group", "needs", "tools", "inputs", "timeout_s", "scratch_bytes", "oracle", "fatal", "rust"
    }, "invalid plan entry")
    key = row["id"]
    _check(_label(key) and key in catalog and _label(row["group"])
           and _unique(row["tools"], _label)
           and _unique(row["needs"], lambda k: _label(k) and k in catalog)
           and _unique(row["inputs"], lambda p: _relative(p) and p in files)
           and type(row["timeout_s"]) is int and row["timeout_s"] > 0
           and type(row["scratch_bytes"]) is int and row["scratch_bytes"] >= 0,
           "invalid dependencies or bounds")
    fatal = row["fatal"]
    if row["oracle"] == "negative":
        _check(catalog[key][0] == "python" and isinstance(fatal, list) and len(fatal) == 3
               and isinstance(fatal[1], str), "unsupported negative control")
        expected[key] = python_case._contract((fatal[0], fatal[1].encode(), fatal[2]))
    else:
        _check(row["oracle"] == "single_pass" and fatal is None, "invalid oracle")


def _verify_sources(root, files, positions):
    # One scan here per input, regardless of how many cases use it. Count
    # physical lines only for Rust positions, from those same hashed bytes.
    for path, digest in files.items():
        file = reconstruction_catalog._source(root, root / path)
        current = sha256()
        lines, partial = 0, False
        with file.open("rb") as stream:
            for chunk in iter(lambda: stream.read(65536), b""):
                current.update(chunk)
                if path in positions:
                    lines += chunk.count(b"\n")
                    partial = not chunk.endswith(b"\n")
        _check(current.hexdigest() == digest, "source drift")
        _check(lines + partial >= positions.get(path, 0), "invalid Rust position")


def prepare(root, specification, *, snapshot):
    """Bind the plan to independent checkout metadata supplied by the coordinator."""
    root = root.resolve()
    files = _projection(snapshot, specification)
    methods = reconstruction_catalog.inspect(root)
    manifest = "tests/reconstrucao/cases.tsv"
    exceptions = "tools/architecture/diagnostic_methods.tsv"
    catalog = focused._cases(root / manifest)
    used = {manifest, exceptions}
    _check(files.get(manifest) == methods["manifest_sha256"]
           and files.get(exceptions) == methods["diagnostics_sha256"], "catalog drift")
    for records in (methods["python"], methods["diagnostics"]):
        for method in records.values():
            used.add(method["source"])
            _check(files.get(method["source"]) == method["module_sha256"], "module drift")
            if "note" in method:
                used.add(method["note"])

    cases, groups, expected, positions = {}, {}, {}, {}
    for row in deepcopy(specification["cases"]):
        _validate_row(row, catalog, files, expected)
        key = row["id"]
        _check(key not in cases, "duplicate case")
        target, name, features = catalog[key]
        row.update(target=target, name=name, features=features)
        used.update(row["inputs"])
        if target == "python":
            _check(row["rust"] is None, "unexpected Rust position")
            row.update(methods["python"][key])
        else:
            rust = row["rust"]
            _check(isinstance(rust, list) and len(rust) == 2 and _relative(rust[0])
                   and rust[0] in files and rust[0].endswith(".rs")
                   and type(rust[1]) is int and rust[1] >= 1, "missing Rust source")
            path, line = rust
            row.update(source=path, line=line, module_sha256=files[path])
            used.add(path)
            positions[path] = max(positions.get(path, 0), line)
            flags = () if features == "-" else tuple(sorted(features.split(",")))
            groups.setdefault((target, flags), []).append(key)
        cases[key] = row

    _check(cases.keys() == catalog.keys(), "incomplete case coverage")
    _check(used == files.keys(), "missing or unreferenced inputs")
    order = list(TopologicalSorter({k: row["needs"] for k, row in cases.items()}).static_order())
    _verify_sources(root, files, positions)
    return dict(snapshot_sha256=specification["snapshot_sha256"], cases=cases, order=order,
                rust_groups=groups, expected=expected)


def readiness(plan, results, available):
    """Classify an already recorded prefix. No implied success or scheduling."""
    _check(results.keys() <= plan["cases"].keys(), "unknown result")
    states = {}
    for key in plan["order"]:
        row = plan["cases"][key]
        prior = {states[p] for p in row["needs"]}
        if key in results:
            _check(prior <= {"passed"} and results[key] in ("passed", "failed", "skipped", "timeout"),
                   "inconsistent result")
            states[key] = results[key]
        elif prior - {"ready", "waiting", "passed"} or not set(row["tools"]) <= available:
            states[key] = "blocked"
        elif prior - {"passed"}:
            states[key] = "waiting"
        else:
            states[key] = "ready"
    return states
