"""Review the physical sites of a fresh site_catalog.inspect result.

No checkout paths are opened. The external review and its evidence must
live in one stable directory. This layer cannot clear a CAT7/CAT8 gap.
"""
from collections import Counter
from graphlib import CycleError, TopologicalSorter
from hashlib import file_digest, sha256
import json
import re

if __package__:
    from .site_catalog import _unique, require, requires_expansion
else:
    from site_catalog import _unique, require, requires_expansion


VARIANT = {"target", "features", "receipt", "sources"}
OWNER = {"file", "origin", "owner"}
LOCATION = OWNER | {"place", "method", "label", "measure", "context"}
REVIEW = LOCATION | {"operation", "metric", "scope", "frequency", "volume", "dependencies"}
EDGE = OWNER | {"scope", "alternatives", "coverage"}
WITNESS = {"version", "binding", "control", "finding", "artifact", "sha256"}


def _fields(obj, fields, *, structured=()):
    require(isinstance(obj, dict) and set(obj) == fields, "invalid operation fields")
    for key in fields.difference(structured):
        require(isinstance(obj[key], str) and obj[key].strip() not in ("", "-"),
                "empty operation field")


def _document(path, fields):
    require(not path.is_symlink() and path.is_file(), "missing operation review")
    obj = json.loads(path.read_bytes(), object_pairs_hook=_unique)
    require(isinstance(obj, dict) and set(obj) == fields and type(obj["version"]) is int
            and obj["version"] == 1, "unknown operation schema")
    return obj


def _local(path, name):
    require(isinstance(name, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*", name),
            "invalid operation proof name")
    file = path.parent / name
    require(not file.is_symlink() and file.is_file() and not file.samefile(path),
            "missing or self-referential operation proof")
    return file


def _verify(path, name, variant, call, artifacts):
    witness = _local(path, name)
    proof = _document(witness, WITNESS)
    _fields(proof, WITNESS, structured={"version"})
    payload = json.dumps(dict(version=1, **variant, call=call), sort_keys=True,
                         separators=(",", ":")).encode()
    require(proof["binding"] == sha256(payload).hexdigest(), "reviewed operation changed")
    file = _local(path, proof["artifact"])
    require(not file.samefile(witness), "self-referential operation proof")
    if file not in artifacts:
        require(file.stat().st_size > 0, "empty operation proof")
        with file.open("rb") as stream:
            artifacts[file] = file_digest(stream, "sha256").hexdigest()
    require(proof["sha256"] == artifacts[file], "operation evidence changed")


def _owner(row):
    return row["file"], row["origin"], row["owner"]


def _wire(row):
    # Exported wire keys have no column and cannot separate same-line aliases.
    return row["file"], row["place"].split(":")[0], row["label"]


def _index(bodies):
    # Index every location before reading a decision. A competing transport
    # key must still block attribution when the other site has no review.
    owners = set()
    sites = {}
    wire = Counter()
    for body in bodies:
        owners.add(_owner(body))
        for location in body["calls"]:
            site = {key: body[key] for key in OWNER} | location
            key = _owner(site), site["place"]
            require(key not in sites, "duplicate physical site")
            sites[key] = site
            wire[_wire(site)] += 1
    return owners, sites, wire


def _dependencies(call, owners, graph):
    partial = 0
    caller = _owner(call)
    touched = set()
    require(isinstance(call["dependencies"], list), "invalid operation dependencies")
    for edge in call["dependencies"]:
        _fields(edge, EDGE)
        target = _owner(edge)
        require(call["measure"] == "span" and target in owners and target not in touched,
                "unknown, duplicate or instantaneous observer edge")
        require(edge["coverage"] in {"bounded", "partial"}, "invalid observation scope")
        partial += edge["coverage"] == "partial"
        touched.add(target)
        graph.add(caller, target)
    return partial


def inspect(report, path):
    """Account for one target/feature closure. None means there is no review.

    Use only the in-memory result of a verified scanner run. An association
    proves a review of one location, never the execution of its dependencies.
    """
    require(report["version"] == 1, "unknown site catalog")
    variant = {field: report[field] for field in VARIANT}
    operations = []
    if path is not None:
        doc = _document(path, VARIANT | {"version", "operations"})
        require(all(doc[k] == v for k, v in variant.items()), "wrong operation variant")
        operations = doc["operations"]
        require(isinstance(operations, list), "invalid operation list")
    owners, sites, wire = _index(report["bodies"])
    graph = TopologicalSorter()
    artifacts = {}
    metrics = {}
    elapsed = partial = dependencies = 0
    for operation in operations:
        _fields(operation, {"call", "witness"}, structured={"call"})
        call = operation["call"]
        _fields(call, REVIEW, structured={"dependencies"})
        key = _owner(call), call["place"]
        site = sites.pop(key, None)
        require(site == {k: call[k] for k in LOCATION}, "unknown or duplicate site")
        require(wire[_wire(site)] == 1, "ambiguous transport identity")
        require(not requires_expansion(site), "unverified macro expansion")
        metric = "occurrence" if site["measure"] == "point" else "elapsed"
        require(call["metric"] == metric and metrics.setdefault(call["operation"], metric) == metric,
                "operation metric mismatch")
        partial += _dependencies(call, owners, graph)
        dependencies += len(call["dependencies"])
        elapsed += metric == "elapsed"
        _verify(path, operation["witness"], variant, call, artifacts)
    try:
        graph.prepare()
    except CycleError as error:
        raise ValueError("circular observation") from error
    return dict(version=1, **variant, pending=len(sites), unassigned=list(sites.values()),
                elapsed=elapsed, occurrences=len(operations)-elapsed, partial=partial,
                dependencies=dependencies, parent_pending=report["pending"], gaps=report["gaps"],
                complete=report["complete"] and not sites and not partial)
