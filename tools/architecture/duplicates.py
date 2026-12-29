"""Reconcile phase-one body signatures against a single Git index, without writing it.

--history needs only Python. --parser-check and --compare require the exact
external packages below. A body match is never a contract acceptance test.
"""
from collections import Counter, defaultdict
from dataclasses import dataclass
from hashlib import sha256
from importlib import import_module, metadata
import json
from pathlib import Path
import re
import subprocess
import sys

if __package__:
    from .consumers import Staged, migration
else:
    from consumers import Staged, migration


PIN = {
    "base": "02894e767657b263ffa1a0233a869bb654506324f940ff2b4eaabcc3ce8c0e60",
    "indices/grupos": "cdf3d3b108d51a71b6060ec33c657a751728cab44dbed916153ef8723dae0f65",
    "indices/triagem": "03d14abbf5e858d83fcfbb40a4d8b5a54ccd5301bca05dbd5a547c900672d4d1",
    "indices/funcoes": "57a13fb6719fd05497b4fb8d334cf37c5a4a890619745ccbb72a2c64f07931ed",
}
LANG = dict(rs="rust", cpp="cpp", cc="cpp", c="c", h="c", java="java", m="objc",
            swift="swift", py="python", js="javascript", mjs="javascript", sh="bash",
            dart="dart", metal="cpp", inc="cpp")
GRAMMARS = dict(rust="0.24.2", python="0.25.0", bash="0.25.1", java="0.23.5",
                c="0.24.2", cpp="0.23.4", swift="0.7.6", objc="3.0.2",
                javascript="0.25.0", dart="0.1.0")
ENGINE = "0.27.0"
PROCEDURES = set("""
function_item function_definition method_declaration constructor_declaration function_declaration
init_declaration deinit_declaration method_definition function_body
""".split())
LITERALS = set("""
nil_literal null_literal hex_integer_literal raw_string_literal ansi_c_string integer_literal
float_literal char_literal string_literal boolean_literal number_literal character_literal
number string concatenated_string template_string true false null none integer float
decimal_integer_literal hexadecimal_integer_literal octal_integer_literal binary_integer_literal
decimal_floating_point_literal hex_floating_point_literal rune_literal line_string_literal
multi_line_string_literal real_literal hex_literal oct_literal bin_literal raw_string system_lib_string
""".split())
CONTROL = set(b"""
async await self Self true false None Ok Err break continue return if else let const for while in
match switch fn pub unsafe move extern case try mut ref static dyn this final void class new super yield
""".split())


@dataclass(frozen=True)
class Body:
    path: str
    first: int
    last: int
    name: str
    size: int
    text: str
    shape: str
    error: bool

    def site(self):
        return f"{self.path}:{self.first}-{self.last}:{self.name}"

    def digest(self, kind):
        return self.text if kind == "T" else self.shape


def fingerprint(leaves):
    raw, normalized = [], []
    for kind, value in leaves:
        if "comment" in kind or not value:
            continue
        if b"\0" in value:
            raise ValueError("ambiguous token boundary")
        raw.append(value)
        if kind in LITERALS or "content" in kind or "fragment" in kind:
            value = b"#"
        elif ("identifier" in kind or kind == "variable_name") and value not in CONTROL:
            value = b"@"
        normalized.append(value)
    return (len(raw), sha256(b"\0".join(raw)).hexdigest(),
            sha256(b"\0".join(normalized)).hexdigest())


def parsers():
    versions = {"tree-sitter": ENGINE}
    versions.update({"tree-sitter-" + lang: version for lang, version in GRAMMARS.items()})
    for name, required in versions.items():
        try:
            actual = metadata.version(name)
        except metadata.PackageNotFoundError:
            actual = "missing"
        if actual != required:
            raise ValueError(f"{name}=={required} required, found {actual}")
    from tree_sitter import Language, Parser
    return {lang: Parser(Language(import_module("tree_sitter_" + lang).language()))
            for lang in GRAMMARS}


def walk(node):
    stack = [node]
    while stack:
        current = stack.pop()
        yield current
        stack.extend(reversed(current.children))


def parse(path, source, parser):
    lang = LANG[Path(path).suffix[1:]]
    for node in walk(parser.parse(source).root_node):
        if not node.is_named or node.type not in PROCEDURES:
            continue
        if node.type == "function_body" and lang != "dart":
            continue
        block = node if lang == "dart" else node.child_by_field_name("body")
        if not block and lang == "swift":
            block = next((n for n in node.children if n.type == "function_body"), None)
        if not block:
            continue
        name = node.child_by_field_name("name")
        if not name and lang in ("c", "cpp", "objc"):
            decl = node.child_by_field_name("declarator")
            if decl:
                name = next((n for n in walk(decl) if n.type in ("identifier", "field_identifier")), None)
        if not name and lang == "dart":
            name = node.prev_named_sibling
        # The published history includes the full M03 identifier (phase-one correction).
        label = name.text.decode() if name and re.fullmatch(rb"[A-Za-z0-9_$]+", name.text) else "-"
        leaves = ((n.type, n.text) for n in walk(block) if not n.child_count)
        yield Body(path, node.start_point.row + 1, node.end_point.row + 1, label,
                   *fingerprint(leaves), node.has_error)


@dataclass
class Groups:
    all: dict
    active: dict
    suppressed: dict
    by_name: dict


def group(bodies):
    """Use the published prefix only after checking full contemporary signatures."""
    buckets = defaultdict(list)
    by_name = defaultdict(list)
    for row in bodies:
        by_name[row.name].append(row)
        if row.error or row.size < 45:
            continue
        for kind in ("T", "E"):
            digest = row.digest(kind)
            key = (LANG[Path(row.path).suffix[1:]], kind, digest[:24])
            bucket = buckets[key]
            if bucket and (bucket[0].digest(kind) != digest or bucket[0].size != row.size):
                raise ValueError(f"ambiguous signature {key}")
            bucket.append(row)
    active, suppressed = {}, {}
    for key, members in buckets.items():
        if len(members) < 2:
            continue
        if key[1] == "E" and len({m.text for m in members}) == 1:
            suppressed[key] = members
        else:
            active[key] = members
    return Groups(dict(buckets), active, suppressed, dict(by_name))


def link(table, index, original):
    members = original.active
    result = {}
    for code, lang, count, _, size, sites in table:
        try:
            rows = [index[site] for site in sites.split(",")]
        except KeyError as error:
            raise ValueError(f"missing member of {code}") from error
        key = lang, code[0], rows[0].digest(code[0])[:24]
        if (key in result or code in result.values() or len(rows) != int(count)
                or int(size) != rows[0].size or Counter(rows) != Counter(members.get(key, []))):
            raise ValueError(f"inconsistent group {code}")
        result[key] = code
    if result.keys() != members.keys():
        raise ValueError("unreported historical groups")
    return result


def calibrate(old, current, unchanged):
    def keys(rows):
        return Counter((r.site(), r.size, r.text[:24], r.shape[:24], r.error)
                       for r in rows if r.path in unchanged)
    expected, actual = keys(old), keys(current)
    if expected != actual:
        raise ValueError(f"calibration failed, missing {list((expected - actual).items())[:2]} "
                         f"extra {list((actual - expected).items())[:2]}")
    return actual.total()


def compare(key, members, groups):
    """Lineage is tentative. Never pick the nearest line or accept an overload."""
    hits = groups.all.get(key, [])
    state = ("group" if key in groups.active else "suppressed" if key in groups.suppressed
             else "single" if hits else "absent")
    matches = []
    for m in members:
        prefix = str(Path(m.path).with_suffix("")) + "/"
        found = [r for r in groups.by_name.get(m.name, ()) if m.name != "-" and
                 (r.path == m.path or r.path.startswith(prefix))
                 and LANG[Path(r.path).suffix[1:]] == key[0]]
        matches.append(found)
    selected = [rows[0] for rows in matches if len(rows) == 1 and not rows[0].error]
    if len(set(selected)) != len(members):
        lineage = "unresolved"
    elif all(row in hits for row in selected):
        lineage = "retained"
    elif all(row.size < 45 for row in selected):
        lineage = "below-threshold"
    elif len({r.digest(key[1]) for r in selected}) == 1:
        lineage = "possible-successor"
    else:
        lineage = "partial"
    return dict(signature=state, hits=[r.site() for r in hits], lineage=lineage,
                current_hash=hits[0].digest(key[1]) if hits else None,
                successors=[[dict(site=r.site(), leaves=r.size, hash=r.digest(key[1]), error=r.error)
                             for r in rows] for rows in matches])


def historical(files):
    def read(name):
        data = files["docs/research/reconstrucao/" + name + ".tsv"]
        if sha256(data).hexdigest() != PIN[name]:
            raise ValueError("historical drift in " + name)
        return [line.split("\t") for line in data.decode().splitlines()]

    base = read("base")
    index = {}
    for pos, start, stop, name, _, _, size, text, shape, error in read("indices/funcoes"):
        key = f"{pos}:{start}-{stop}:{name}"
        if key in index:
            raise ValueError("ambiguous historical site " + key)
        index[key] = Body(base[int(pos)][0], int(start), int(stop), name, int(size),
                          text, shape, bool(int(error)))
    original = group(index.values())
    ids = link(read("indices/grupos"), index, original)
    decisions = {code: dict(decision=decision, owner=owner, contract=contract, oracle=oracle)
                 for code, decision, owner, contract, oracle in read("indices/triagem")}
    if decisions.keys() != set(ids.values()):
        raise ValueError("incomplete triage")
    return index.values(), original, ids, decisions, {r[0]: r[4] for r in base[1:]}


def summary(rows, groups):
    return dict(bodies=len(rows), errors=sum(r.error for r in rows),
                counts=Counter(k[1] for k in groups.active),
                occurrences={kind: sum(len(v) for k, v in groups.active.items() if k[1] == kind)
                             for kind in ("T", "E")})


def snapshot(files, grammar, baseline):
    sample = sha256()
    bodies, unchanged = [], set()
    counts = Counter()
    for path in sorted(files):
        lang = LANG.get(Path(path).suffix[1:])
        if lang:
            sample.update(path.encode() + b"\0" + files.ids[path])
            data = files[path]
            counts[lang] += 1
            if sha256(data).hexdigest() == baseline.get(path):
                unchanged.add(path)
            bodies.extend(parse(path, data, grammar[lang]))
    return bodies, unchanged, counts, sample.hexdigest()


def report(files, grammar):
    old, original, ids, decisions, baseline = historical(files)
    records = {}
    for key, code in ids.items():
        members = original.active[key]
        records[code] = dict(**decisions[code], key=key, leaves=members[0].size,
                             sources=[r.site() for r in members])
    result = dict(historical=summary(old, original), pins=PIN, groups=records)
    if grammar is None:
        return result
    current, unchanged, counts, sample = snapshot(files, grammar, baseline)
    verified = calibrate(old, current, unchanged)
    if not verified:
        raise ValueError("no comparable sources")
    groups = group(current)
    for key, code in ids.items():
        records[code].update(compare(key, original.active[key], groups))

    def detail(values):
        return [dict(key=k, digest=v[0].digest(k[1]), leaves=v[0].size, sites=[r.site() for r in v])
                for k, v in sorted(values.items())]

    result.update(current=summary(current, groups), engine=ENGINE, grammars=GRAMMARS,
                  files=counts, sample=sample, calibrated=verified, unchanged_files=len(unchanged),
                  excluded=[r.site() for r in current if r.error],
                  new=detail({k: v for k, v in groups.active.items() if k not in ids}),
                  suppressed=detail(groups.suppressed))
    return result


def parser_check(grammar):
    def one(code):
        row, = parse("test.rs", code, grammar["rust"])
        return row

    left = one(b"fn f(){" + b"x();" * 9 + b"let a=5+2;}")
    right = one(b"\n// moved\nfn f(){" + b"y();" * 9 + b"let b=6+2;}")
    invalid = one(b"fn bad(){let = 2;}")
    if (left.size != 45 or left.text == right.text or left.shape != right.shape
            or right.first != 3 or not invalid.error or left.error or right.error):
        raise ValueError("Rust parser control failed")
    return dict(engine=ENGINE, grammars=GRAMMARS, rust_control="ok")


def main(args):
    if args not in (["--history"], ["--compare"], ["--parser-check"]):
        raise ValueError("use --history, --compare or --parser-check")
    grammar = None if args == ["--history"] else parsers()
    if args == ["--parser-check"]:
        return parser_check(grammar)
    with subprocess.Popen(["/usr/bin/git", "--no-replace-objects", "cat-file", "--batch"],
                          cwd=migration.ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as batch:
        result = report(Staged(batch), grammar)
        batch.stdin.close()
        if batch.wait():
            raise ValueError("Git object batch failed")
        return result


if __name__ == "__main__":
    try:
        print(json.dumps(main(sys.argv[1:]), sort_keys=True, ensure_ascii=False, indent=2))
    except (ValueError, ImportError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
