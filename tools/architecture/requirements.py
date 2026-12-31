"""Incremental AET-241 review. Only deterministic findings can pass here."""
import csv
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess

if __package__:
    from . import phases, review
else:
    import phases
    import review


CATALOG = "tools/architecture/requirements.tsv"
BASELINE = "339cc23253931507d1fcbd3d835c370eb4bafd59"
PILLARS = {"constants", "contracts", "domain", "foundation", "services"}
HEADER = "id origin scope objective acceptance evidence check question exception implementation validation"
SIGNALS = {
    "event": r"event|dispatch|observer|subscribe",
    "state": r"state|transition|snapshot|persist|generation",
    "message": r"binder|parcel|ipc|channel|messag|transport|socket",
    "config": r"config|settings|default|const\b|limits?|units?|preference",
    "error": r"error|result[<:]|errno|failure|bail!|\?",
    "resource": r"\bfd\b|rawfd|ownedfd|drop\b|file|close|alloc|buffer|memory|handle|lease",
    "startup": r"quickcore|bootstrap|launch|start|supervis|worker|session",
    "sensitive": r"unsafe|permission|auth|identity|sandbox|private_files|signature|credential",
    "trace": r"trac[eis]|profil|timed|telemetry|instrument",
    "log": r"\blog|diagnostic|println!|warn!",
    "performance": r"bench|performance|profile|budget|latency",
    "studio": r"studio|inspector|perfetto|export",
    "concurrency": r"thread|join\b|lock|mutex|atomic|wait|async|sync::|pool|cancel|timeout|deadline|spawn",
    "governance": r"tools/architecture|requirements|requisitos|rules\.md|agents\.md",
}


def catalog(data, baseline):
    def parse(text):
        rows = csv.DictReader(io.StringIO(text), delimiter="\t")
        if rows.fieldnames != HEADER.split():
            raise ValueError("invalid requirements header")
        result = {}
        for row in rows:
            key = row["id"]
            if (None in row or any(not (v or "").strip() for v in row.values())
                    or key in result or not re.fullmatch("[ACG][0-9]{2}[a-z]?", key)
                    or row["implementation"] not in {"pending", "partial", "implemented"}
                    or row["validation"] != "pending"
                    or row["scope"] not in set(SIGNALS) | {
                        "tree", "campaign", "change", "code", "runtime", "large", "method"}):
                raise ValueError(f"invalid requirement {key}")
            result[key] = row
        if not result:
            raise ValueError("empty catalog")
        return result
    current = parse(data)
    for key, previous in parse(baseline).items():
        if any(current.get(key, {}).get(k) != previous[k] for k in HEADER.split()[:-2]):
            raise ValueError(f"requirement removed or rewritten: {key}")
    return current


def unexpected(paths):
    return sorted({p.split("/")[2] for p in paths if p.startswith("src/core/")}
                  - PILLARS - {"app", "mod.rs"})


def excess(rules, policy):
    allowed = {}
    for line in rules.splitlines():
        match = re.match(r"^\| \x60core/(\w+)\x60 \| (.+?) \|", line)
        if match and match[1] in PILLARS:
            destinations = re.findall(r"\x60([\w/]+)\x60", match[2])
            if not destinations or match[1] in allowed:
                raise ValueError("ambiguous RULES table")
            allowed[match[1]] = {"core/" + v if v in PILLARS else v for v in destinations}
    seen, errors = set(), []
    for row in csv.DictReader(io.StringIO(policy), delimiter="\t"):
        name = row["owner"].removeprefix("core/")
        if row["owner"] == "core/" + name and name in PILLARS:
            if name in seen or name not in allowed:
                raise ValueError("ambiguous pillar policy")
            seen.add(name)
            for edge in set(row["allowed"].split(",")) - allowed[name]:
                errors.append(f"core/{name} -> {edge}")
    if seen != PILLARS:
        raise ValueError("incomplete pillar policy")
    return sorted(errors)


def tags(path, text, method):
    selected = {"change"} if not method else {"method"}
    if path.endswith((".rs", ".py", ".swift", ".sh", ".kt", ".c", ".h", ".cpp")):
        selected.add("code")
    if path.startswith(("src/", "interfaces/")):
        selected.add("runtime")
    if path.startswith("tasks/"):
        selected.add("campaign")
    lines = text.count("\n") + int(bool(text) and not text.endswith("\n"))
    if lines >= (80 if method else 500):
        selected.add("large")
    for tag, pattern in SIGNALS.items():
        if re.search(pattern, path + " " + method + "\n" + text, re.I):
            selected.add(tag)
    return selected


def local(root, name):
    path = root / name
    if Path(name).is_absolute() or ".." in Path(name).parts or not path.resolve().is_relative_to(root.resolve()):
        raise ValueError("invalid local reference")
    return path


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else "deleted"


def signature(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def context_key(root, path, peers, version):
    return signature([version, {p: digest(local(root, p)) for p in sorted({path, *peers})}])


def supported(root, path, context, item):
    """A verifiable reference only. Even a valid answer cannot certify itself."""
    try:
        reason = item["reason"].strip().casefold()
        proof = local(root, item["receipt"])
        source = local(root, path)
        return (item["context"] == context and len(reason.split()) >= 6
                and not re.search(r"já analisado|não necessário|mantido|sem alterações", reason)
                and type(item["line"]) is int and 1 <= item["line"] <= len(source.read_bytes().splitlines())
                and proof.is_file() and proof.stat().st_size > 0 and proof.resolve() != source.resolve()
                and digest(proof) == item["sha256"])
    except (KeyError, ValueError, AttributeError, TypeError, OSError):
        return False


def assess(checks, scopes, facts):
    applicable = {k: v for k, v in checks.items() if v["scope"] in scopes}
    passed, failed, pending = [], {}, []
    for key, rule in applicable.items():
        probe = rule["check"]
        if probe not in facts or key not in {"A02a", "A06a"}:
            pending.append(key)
        elif facts[probe]:
            failed[key] = facts[probe]
        else:
            passed.append(key)
    return dict(applicable=list(applicable), satisfied=passed, violated=failed, unproven=pending,
                missing={k: applicable[k]["evidence"] for k in pending},
                questions={k: applicable[k]["question"] for k in [*pending, *failed]},
                independent=[*failed, *(k for k in pending if k in {"A02", "A04", "A08", "A11", "G01", "G04"})])


def neighbors(graph, head, name):
    if graph.get("revision") != head or name not in graph.get("paths", []):
        return None
    return sorted({b if a == name else a for a, b in graph["edges"] if name in (a, b)} - {name})


def impacted(graph, head, changed):
    """Queue unchanged callers and dependencies separately from edited bodies."""
    if graph.get("revision") != head:
        return []
    return sorted({b if a in changed else a for a, b in graph["edges"]
                   if a in changed or b in changed} - changed)


def summary(checks, units):
    def union(field):
        return {key for row in units.values() for key in row[field]}
    failed, pending = union("violated"), union("unproven")
    applicable = union("applicable")
    def declared(state):
        return sorted(k for k, v in checks.items() if v["implementation"] == state)
    relocations = sum(u.get("inventory", {}).get("legacy") == "relocate" for u in units.values())
    return dict(identified=len(checks), implemented_declared=declared("implemented"),
                partial_declared=declared("partial"), pending_declared=declared("pending"),
                applicable=sorted(applicable), outside_scope=sorted(checks.keys() - applicable),
                proven=sorted(union("satisfied") - failed - pending), violated=sorted(failed),
                unproven=sorted(pending), without_evidence=sorted(union("missing")),
                independent=sorted(union("independent")),
                methods_in_scope=sum("method" in u for u in units.values()) - relocations,
                relocations=relocations,
                methods_reviewed=None, responsibilities_consolidated=None, consumers_migrated=None,
                duplications_removed=None, computational_optimizations=None, qgk=None,
                instrumentation=None, validation=None,
                complete=bool(applicable) and not (failed or pending))


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root).decode()


def files(root, base):
    def names(*args):
        return set(git(root, *args).split("\0")) - {""}
    new = names("ls-files", "--others", "--exclude-standard", "-z")
    new = {x for x in new if not x.endswith("/")}
    changed = names("diff", "--no-renames", "--name-only", "-z", base, "--") | new
    return changed, names("ls-files", "-z") | new


def methods(root, out, changed, phase_methods=None):
    """Reuse the complete Rust receipt for each touched crate. Never update its ledger."""
    binary = root / "tools/architecture/target/debug/architecture"
    for scope, (folder, filename) in {"core": review.DEFAULT_SCOPE, **review.SCOPES}.items():
        prefix = folder + "/"
        selected = {n[len(prefix):] for n in changed if n.startswith(prefix) and n.endswith(".rs")}
        if not selected and not (folder == "src" and phase_methods is not None):
            continue
        src = root / folder
        def snapshot():
            return {p.relative_to(src).as_posix(): (p.stat().st_size, p.stat().st_mtime_ns)
                    for p in src.rglob("*.rs") if not p.is_symlink() and p.is_file()}
        before = snapshot()
        receipt = out / f"calls-{scope}.stdout"
        with receipt.open("xb") as stdout, receipt.with_suffix(".stderr").open("xb") as stderr:
            subprocess.run([binary, "--calls-with-spans"], cwd=src.parent,
                           stdout=stdout, stderr=stderr, check=True)
        with receipt.open(encoding="utf8") as stream:
            bodies = review.inventory(stream, {p: v[0] for p, v in before.items()}, require_spans=True)
        if before != snapshot():
            raise ValueError("source changed during inventory")
        if folder == "src" and phase_methods is not None:
            phase_methods.update(f"{p}#{point}#{body.name}" for (p, point), body in bodies.items())
        digests = {p: digest(src / p) for p in selected}
        ledger = review.read_ledger(root / "docs/research/reconstrucao/indices" / filename)
        subset = {k: v for k, v in ledger.items() if k[0] in selected}
        historic = review.locate(subset, digests)
        current = {k: v for k, v in bodies.items() if k[0] in selected}
        for row in review.queue(current, historic, digests):
            path, origin, name, sites, groups, repeats, opaque, loops, waits, status, proof = row
            yield prefix + path, origin, name, dict(sites=sites, groups=groups, repeats=repeats,
                opaque=opaque, loops=loops, waits=waits, legacy=status, reference=proof,
                span=current[path, origin].span)
        for path, origin in sorted(historic.keys() - current.keys()):
            yield prefix + path, origin, historic[path, origin][0], dict(legacy="relocate")


def fragment(lines, span):
    """Read a syn signature through its closing brace, both positions one-based."""
    (first, column), (last, close) = span
    if not (1 <= first <= last <= len(lines) and 1 <= column <= len(lines[first - 1])
            and 1 <= close <= len(lines[last - 1]) and lines[last - 1][close - 1] == "}"):
        raise ValueError(f"invalid method span {span}")
    selected = lines[first - 1:last]
    selected[-1] = selected[-1][:close]
    selected[0] = selected[0][column - 1:]
    return "".join(selected)


def report(root, out, base, graph=None, answers=None):
    """Report open questions even if no matching GitNexus snapshot is available."""
    graph, answers = graph or {}, answers or {}
    out.mkdir(mode=0o700)
    head = git(root, "rev-parse", "HEAD").strip()
    base = git(root, "rev-parse", "--verify", "--end-of-options", base + "^{commit}").strip()
    data = (root / CATALOG).read_text()
    checks = catalog(data, git(root, "show", BASELINE + ":" + CATALOG))
    phases.require_questions(checks)
    if git(root, "ls-tree", "HEAD", "--", CATALOG):
        catalog(data, git(root, "show", "HEAD:" + CATALOG))
    changed, tracked = files(root, base)
    rules = (root / "RULES.md").read_text()
    policy = (root / "tools/architecture/policy.tsv").read_text()
    facts = dict(roots=unexpected(tracked), policy=excess(rules, policy))
    units = {"@tree": assess(checks, {"tree", "campaign"}, facts)}
    version = signature([data, rules, policy, digest(Path(__file__)), digest(Path(review.__file__)),
                         digest(root / "tools/architecture/calls.rs"),
                         digest(root / "docs/decisions/decisoes.md")])
    dirty, _ = files(root, head)
    paths = sorted(changed)
    method_rows = {}
    phase_methods = set()
    for path, point, name, info in methods(root, out, changed, phase_methods):
        method_rows.setdefault(path, []).append((point, name, info))

    for path in paths:
        source = local(root, path)
        text = ""
        if source.is_file() and not source.is_symlink():
            text = source.read_text(errors="replace")
        peers = neighbors(graph, head, path)
        if path in dirty or dirty.intersection(peers or []):
            peers = None
        direction = sorted(edge for edge in graph.get("edges", []) if path in edge)
        context = context_key(root, path, peers or [], [version, direction])
        rows = method_rows.get(path, [])
        if path.endswith(".py") and text:
            import ast
            tree = ast.parse(text)
            rows = [(f"{n.lineno}:1", n.name, dict(end=n.end_lineno))
                    for n in ast.walk(tree) if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))]
        lines = text.splitlines(keepends=True)
        rows.sort(key=lambda row: int(row[0].split(":")[0]))
        for point, name, info in [("", "", {})] + rows:
            unit = path if not point else f"{path}:{point}:{name}"
            section = text
            if info.get("legacy") == "relocate":
                section = ""
            elif "span" in info:
                section = fragment(lines, info["span"])
            elif point:
                start = int(point.split(":")[0]) - 1
                section = "".join(lines[start:info["end"]])
            scopes = tags(path, section, name)
            if info.get("waits"):
                scopes.add("concurrency")
            row = assess(checks, scopes, {})
            if point:
                row.update(method=name, inventory=info)
            row.update(context=context, graph="observed" if peers is not None else "missing",
                       references=[], rejected=[])
            for key, answer in answers.get(unit, {}).items():
                if (key in row["unproven"] and peers is not None and info.get("legacy") != "relocate" and
                        supported(root, path, context, answer)):
                    row["references"].append(key)
                    row["missing"].pop(key)
                else:
                    row["rejected"].append(key)
            units[unit] = row

    phase_report = phases.report(root, phase_methods)
    if git(root, "rev-parse", "HEAD").strip() != head or files(root, base) != (changed, tracked):
        raise ValueError("checkout changed during report")
    result = dict(base=base, head=head, catalog=checks, units=units, summary=summary(checks, units),
                  graph_revision=graph.get("revision"), changed=paths,
                  recheck_neighbors=impacted(graph, head, changed))
    phase_report["head"] = head
    phase_report["base"] = base
    result["summary"]["phase_inventory_ready"] = phase_report["ready"]
    result["summary"]["complete"] &= phase_report["ready"]
    (out / "phases.json").write_text(json.dumps(phase_report, ensure_ascii=False, indent=2) + "\n")
    (out / "requirements.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
    return 0 if result["summary"]["complete"] else 1
