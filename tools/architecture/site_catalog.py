"""Bind --sites receipts to a source snapshot and independent review decisions.

The producer owns syntax. This consumer checks provenance and joins by variant
and lexical position. A successful inspection can still contain pending work.
"""
from hashlib import sha256
import json
from pathlib import Path
import re


ROOTS = {"lib": "src/lib.rs", "bin": "src/main.rs", "admin": "interfaces/admin/src/lib.rs",
         "studio": "interfaces/studio/src/main.rs", "settings": "interfaces/settings/src/main.rs"}
HOSTED = {"tests/differential/bionic_resources.rs": "hosted::bionic_resources",
          "tests/differential/m03.rs": "hosted::m03",
          "tests/differential/hwui_catalog.rs": "hosted::m03::hwui_catalog"}
CONTEXT = {"branch", "macro-arg", "closure", "loop", "async"}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def snapshot(root):
    """Read once across variants. Only source paths may appear in the receipts."""
    root = root.resolve()
    sources = {}
    def capture(path):
        rel = path.relative_to(root).as_posix()
        require(path.resolve() == path and path.is_file(), "invalid source")
        sources[rel] = path.read_bytes()

    for folder in sorted({Path(r).parent for r in ROOTS.values()}):
        for path in (root / folder).rglob("*.rs"):
            capture(path)
    for rel in HOSTED:
        path = root / rel
        if path.exists():
            capture(path)
    return sources


def _unique(pairs):
    result = dict(pairs)
    require(len(pairs) == len(result), "duplicate key")
    return result


def load(path):
    """A reviewer supplies decisions and sibling proof files outside the checkout."""
    doc = json.loads(path.read_bytes(), object_pairs_hook=_unique)
    require(isinstance(doc, dict) and set(doc) == {"version", "variants"}
            and type(doc["version"]) is int and doc["version"] == 1
            and isinstance(doc["variants"], list), "invalid review schema")
    variants = {}
    proofs = {}
    for entry in doc["variants"]:
        require(isinstance(entry, dict) and set(entry) == {"target", "features", "receipt",
                "sources", "decisions"} and isinstance(entry["decisions"], list),
                "invalid variant")
        target, features = entry["target"], entry["features"]
        require(isinstance(target, str) and target in ROOTS and isinstance(features, list)
                and all(isinstance(f, str) and f for f in features)
                and features == sorted(set(features)), "invalid feature closure")
        key = target, tuple(features)
        require(key not in variants, "duplicate variant")
        for row in entry["decisions"]:
            require(isinstance(row, dict) and all(isinstance(v, str) and v.strip()
                    and v.strip() != "-" for v in row.values()), "empty review field")
            name = row.get("proof", "")
            require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*", name), "invalid proof name")
            if name not in proofs:
                file = path.parent / name
                require(not file.is_symlink() and file.is_file() and file.stat().st_size > 0
                        and not file.samefile(path), "missing proof")
                proofs[name] = sha256(file.read_bytes()).hexdigest()
            require(proofs[name] == row.get("proof_sha256"), "changed proof")
        variants[key] = entry
    return variants


def requires_expansion(site):
    """A syntactic argument may be discarded, delayed or duplicated.

    The current receipt and review schemas do not witness macro expansion.
    Check the entire context stack, including nested guards and closures.
    """
    return "macro-arg" in site["context"].split(",")


def _decide(bodies, decisions):
    required = {"file", "origin", "owner", "status", "operation", "reason", "frequency",
                "volume", "dependencies", "proof", "proof_sha256"}
    for row in decisions:
        status = row.get("status")
        require(status in {"direct", "partial", "excluded"}, "unknown decision")
        extra = {"alternative", "revisit"} if status == "excluded" else set()
        require(set(row) == required | extra, "incomplete decision")
        body = bodies.get((row["file"], row["origin"]))
        require(body and body["owner"] == row["owner"] and body["status"] == "pending",
                "orphan or duplicate decision")
        require(bool(body["calls"]) == (status != "excluded"), "decision contradicts sites")
        require(status != "direct" or not any(map(requires_expansion, body["calls"])),
                "unverified macro expansion")
        body["status"] = status


def _point(position, lines):
    require(re.fullmatch(r"[1-9][0-9]*:[1-9][0-9]*", position), "invalid position")
    line, col = map(int, position.split(":"))
    require(line <= len(lines) and col <= len(lines[line-1]), "position outside file")
    return line, col


def _files(sources, target, rows):
    files, text = {}, {}
    entry = ROOTS[target]
    for row in rows:
        if row[0] != "site-file":
            continue
        _, path, size, module = row
        local = path.startswith(str(Path(entry).parent) + "/")
        allowed = local or (target == "bin" and HOSTED.get(path) == module)
        if target == "admin" and path == "src/release.rs":
            allowed = module == "release_label"
        require(allowed and path not in files and path in sources
                and (path == entry) == (not module), "wrong site origin")
        data = sources[path]
        require(str(len(data)) == size, "source length mismatch")
        files[path] = dict(module=module, size=len(data), sha256=sha256(data).hexdigest())
        text[path] = data.decode("utf-8-sig").split("\n")
    require(entry in files, "missing root")
    return files, text


def inspect(sources, target, features, data, decisions=None):
    """Check framing before joining. Never turn a missing body into an exclusion."""
    require(data.endswith(b"\n") and b"\r" not in data, "incomplete receipt")
    rows = [line.split("\t") for line in data.decode().split("\n")[:-1]]
    require(rows[0] == ["site-run", "1", target, ",".join(features)]
            and rows[-1] == ["site-end", str(len(rows)-1)], "wrong variant or total")
    rows = rows[1:-1]
    files, text = _files(sources, target, rows)
    bodies, bounds = {}, {}
    for row in rows:
        if row[0] != "site-body":
            continue
        _, file, origin, owner, end, kind, parent = row
        key = file, origin
        require(file in files and key not in bodies and owner and kind in {"ffi", "async", "fn"},
                "invalid body")
        start, finish = _point(origin, text[file]), _point(end, text[file])
        require(start < finish and text[file][finish[0]-1][finish[1]-1] == "}", "body bounds")
        bounds[key] = start, finish
        bodies[key] = dict(file=file, origin=origin, owner=owner, end=end, kind=kind,
                           parent=parent, status="pending", calls=[])
    for key, body in bodies.items():
        if body["parent"] != "-":
            parent = body["file"], body["parent"]
            require(parent in bodies and bounds[parent][0] < bounds[key][0]
                    and bounds[parent][1] > bounds[key][1], "orphan body")
    gaps = 0
    transport = {}
    flagged = set()
    for row in rows:
        if row[0] in {"site-file", "site-body"}:
            continue
        if row[:2] == ["site-gap", "imports"]:
            require(len(row) == 3 and row[2].strip(), "invalid import gap")
            gaps += 1
            continue
        kind, file, origin, owner, place, *detail = row
        require(file in files, "unknown origin")
        point = _point(place, text[file])
        key = file, origin
        if origin != "-":
            require(key in bodies and bounds[key][0] <= point <= bounds[key][1], "orphan site")
        if kind == "site-gap":
            require(len(detail) == 1 and detail[0], "invalid gap")
            gaps += 1
            if detail == ["transport-collision"]:
                flagged.add((key, place))
        elif kind == "site-inactive":
            require(detail in (["cfg"], ["test"]), "invalid inactive")
        elif kind in {"site-forwarder", "site-call"}:
            require(key in bodies and bodies[key]["owner"] == owner, "wrong owner")
            if kind == "site-forwarder":
                require(not detail and file == "src/platforms/macos/stages.rs"
                        and owner == "platforms::macos::stages::timed", "invalid forwarder")
                continue
            method, label, measure, context = detail
            require(method in {"mark", "timed", "timed_bytes", "timed_result"}
                    and (context == "direct" or set(context.split(",")) <= CONTEXT)
                    and measure == ("point" if method == "mark" else "span")
                    and re.fullmatch(r"[a-z0-9_.]+", label), "invalid site")
            wire = file, point[0], label
            transport.setdefault(wire, []).append((key, place))
            bodies[key]["calls"].append(dict(place=place, method=method, label=label,
                                             measure=measure, context=context))
        else:
            raise ValueError("unknown record")
    # Producer sorts records after discovering collisions. Preserve the
    # caller locations without assuming that sorted order is call order.
    for locations in transport.values():
        require(sum(loc not in flagged for loc in locations) <= 1, "unreported collision")
    receipt = sha256(data).hexdigest()
    digest = sha256(json.dumps(files, sort_keys=True).encode()).hexdigest()
    if decisions is not None:
        require(decisions["target"] == target and decisions["features"] == list(features)
                and decisions["receipt"] == receipt and decisions["sources"] == digest,
                "stale review")
        _decide(bodies, decisions["decisions"])
    pending = sum(b["status"] in {"pending", "partial"} for b in bodies.values())
    return dict(version=1, target=target, features=list(features), receipt=receipt, sources=digest,
                files=files, bodies=list(bodies.values()), pending=pending, gaps=gaps,
                complete=bool(bodies) and not pending and not gaps)
