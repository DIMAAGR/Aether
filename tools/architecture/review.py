"""Turn a complete --calls receipt into a queue. No inference of runtime cost."""
import argparse
from dataclasses import dataclass
import hashlib
import re
from pathlib import Path
import sys


@dataclass
class Body:
    name: str = ""
    sites: int = 0
    groups: int = 0
    occurrences: int = 0
    opaque: int = 0
    loops: int = 0
    waits: int = 0
    span: tuple[tuple[int, int], tuple[int, int]] | None = None

    def counts(self):
        return self.sites, self.groups, self.occurrences, self.opaque


WIDTH = {"call-file": 3, "call-function": 8, "call-edge": 7, "call-opaque": 5,
         "call-repeat": 7, "call-span": 5}


def inventory(lines, sources=None, *, require_spans=False):
    """Repeated groups precede the body row. Keep counters, never expressions."""
    bodies, expected, files = {}, {}, set()
    current = None
    for number, raw in enumerate(lines, 1):
        row = raw.rstrip("\n").split("\t")
        kind = row[0]
        if WIDTH.get(kind) != len(row):
            raise ValueError(f"bad inventory record at line {number}")
        path, origin = row[1:3]
        if kind == "call-file":
            if path in files or (sources is not None and sources.get(path) != int(origin)):
                raise ValueError(f"stale or duplicate file {path}")
            files.add(path)
            current = path
            continue
        if current != path:
            raise ValueError(f"missing file record at line {number}")
        if kind == "call-opaque" and origin == "-":
            continue
        key = path, origin
        if key not in bodies:
            bodies[key] = Body()
        body = bodies[key]
        if kind == "call-function":
            if key in expected:
                raise ValueError(f"duplicate body {key}")
            body.name = row[3]
            expected[key] = tuple(map(int, row[4:]))
        elif kind == "call-span":
            if body.span or not all(re.fullmatch(r"[1-9]\d*:[1-9]\d*", p) for p in (origin, *row[3:])):
                raise ValueError(f"invalid span {key}")
            point, start, close = (tuple(map(int, p.split(":"))) for p in (origin, *row[3:]))
            if not start <= point < close:
                raise ValueError(f"invalid bounds {key}")
            body.span = start, close
        elif kind == "call-edge":
            body.sites += 1
            markers = row[-1].split(",")
            body.loops += "loop" in markers
            body.waits += "wait" in markers
        elif kind == "call-repeat":
            count = int(row[3])
            if count < 2 or count != len(row[4].split(",")):
                raise ValueError(f"invalid group {key}")
            body.groups += 1
            body.occurrences += count
        else:
            body.opaque += 1
    if not files or (sources is not None and files != sources.keys()):
        raise ValueError("incomplete source inventory")
    for key, body in bodies.items():
        if require_spans and body.span is None:
            raise ValueError(f"missing span {key}")
        if expected.get(key) != body.counts() or body.occurrences > body.sites:
            raise ValueError(f"incomplete body {key}")
    return bodies


def queue(bodies, ledger, digests):
    rows = []
    for key, body in bodies.items():
        path, origin = key
        status, proof = "pending", "-"
        if key in ledger:
            name, digest, decision, proof = ledger[key]
            # Two explicitly inspected snapshots may differ outside this
            # method. No wildcard or hash prefix may validate a newer file.
            matches = body.name == name and digests[path] in digest.split(",")
            status = decision if matches else "recheck"
        rows.append((path, origin, body.name, *body.counts(), body.loops, body.waits, status, proof))
    return rows


ROOT = Path(__file__).resolve().parents[2]
NOTES = ROOT / "docs/research/reconstrucao"
QUEUE_HEADER = "file\torigin\tmethod\tsites\tgroups\toccurrences\tmacros\tloop_sites\twait_sites\tstatus\tevidence"
HEADER = "file\torigin\tmethod\tsha256\tdecision\tevidence"
# --calls records paths relative to src. Never select the source tree
# independently from its ledger, even if two crates share identical files.
DEFAULT_SCOPE = ("src", "revisoes.tsv")
SCOPES = {
    "admin": ("interfaces/admin/src", "revisoes_admin.tsv"),
    "settings": ("interfaces/settings/src", "settings.tsv"),
    "studio": ("interfaces/studio/src", "revisoes_studio.tsv"),
}


def read_ledger(path):
    ledger = {}
    claimed = set()
    with path.open(encoding="utf-8") as stream:
        if next(stream, "").rstrip("\n") != HEADER:
            raise ValueError("invalid ledger header")
        for number, line in enumerate(stream, 2):
            source, point, name, digest, decision, proof = line.rstrip("\n").split("\t")
            key = source, point
            hashes = digest.split(",")
            positions = point.split(",")
            if len(positions) == 1:
                positions *= len(hashes)
            if (not re.fullmatch(r"[0-9a-f]{64}(?:,[0-9a-f]{64})*", digest) or
                    len(set(hashes)) != len(hashes) or len(positions) != len(hashes) or
                    any(not re.fullmatch(r"[1-9][0-9]*:[1-9][0-9]*", pos) for pos in positions) or
                    decision not in {"kept", "changed"} or key in ledger or
                    Path(proof).name != proof or not (NOTES / proof).is_file()):
                raise ValueError(f"invalid review at line {number}")
            # Reject ambiguous claims even in the snapshot we aren't using.
            for version, pos in zip(hashes, positions, strict=True):
                if (source, version, pos) in claimed:
                    raise ValueError(f"invalid review at line {number}")
                claimed.add((source, version, pos))
            ledger[key] = name, digest, decision, proof
    return ledger


def locate(ledger, digests):
    """Bind positions to exact file bytes before matching any method name.

    A single position is common to every listed revision. Unknown content
    stays at the first position for queue's recheck or relocation error.
    """
    selected = {}
    for (source, point), item in ledger.items():
        if "," in point:
            positions = point.split(",")
            origins = dict(zip(item[1].split(","), positions, strict=True))
            point = origins.get(digests.get(source), positions[0])
        key = source, point
        if key in selected:
            raise ValueError(f"invalid review collision at {source}:{point}")
        selected[key] = item
    return selected


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("receipt", type=Path, help="stdout.log of a successful --calls run")
    parser.add_argument("--scope", choices=SCOPES, action="append", default=[],
                        help="select one interface and its review ledger (default: repository src)")
    args = parser.parse_args()
    if len(args.scope) > 1:
        parser.error("choose only one scope")
    source, filename = SCOPES[args.scope[0]] if args.scope else DEFAULT_SCOPE
    ledger = read_ledger(NOTES / "indices" / filename)
    # A receipt is local to a snapshot. Never match an old scan against
    # sources subsequently edited, even if they have the same byte length.
    root = ROOT / source
    sizes, digests = {}, {}
    reviewed = {path for path, _ in ledger}
    with args.receipt.open(encoding="utf-8") as stream:
        cutoff = args.receipt.stat().st_mtime_ns
        for file in root.rglob("*.rs"):
            if file.is_symlink() or not file.is_file():
                continue
            path = file.relative_to(root).as_posix()
            info = file.stat()
            if info.st_mtime_ns > cutoff:
                raise ValueError(f"source changed after scan: {path}")
            sizes[path] = info.st_size
            if path in reviewed:
                digests[path] = hashlib.sha256(file.read_bytes()).hexdigest()
        bodies = inventory(stream, sizes)
    ledger = locate(ledger, digests)
    rows = queue(bodies, ledger, digests)
    print(QUEUE_HEADER)
    for row in rows:
        print(*row, sep="\t")
    for path, origin in sorted(ledger.keys() - bodies.keys()):
        print(f"review needs relocation: {path}:{origin}", file=sys.stderr)
    return int(bool(ledger.keys() - bodies.keys()) or any(r[-2] == "recheck" for r in rows))


if __name__ == "__main__":
    sys.exit(main())
