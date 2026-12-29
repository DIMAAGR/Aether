"""Compare the approved migration with paths actually staged in Git.

A present file is not evidence of a migrated consumer. Report shape separately
so that a partial split cannot disappear behind a successful build or a file
left at the old path. No path from a proposal is opened.
"""
import csv
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path, PurePosixPath


ROOT = Path(__file__).resolve().parents[2]


@dataclass(frozen=True)
class Item:
    origin: str | None
    targets: tuple[str, ...]
    owner: str
    action: str


def tracked(data):
    if not data or not data.endswith(b"\0"):
        raise ValueError("incomplete index")
    result = set()
    for record in data[:-1].split(b"\0"):
        info, name = record.split(b"\t", 1)
        mode, _, stage = info.split()
        if mode not in (b"100644", b"100755") or stage != b"0":
            raise ValueError("expected a regular staged file")
        result.add(path(name.decode("utf-8")))
    return result


def path(name):
    candidate = PurePosixPath(name)
    if (not candidate.parts or candidate.is_absolute() or ".." in candidate.parts
            or any(c in name for c in "\t\n\r\0")
            or str(candidate) != name or "\\" in name or name != name.strip()):
        raise ValueError(f"invalid path {name!r}")
    return name


def require(row, fields):
    if (not re.fullmatch(r"AET-[1-9][0-9]*", row["tarefa"])
            or not all(row[k].strip() for k in fields)):
        raise ValueError("missing owner or migration notes")


def plan(base, moves, additions, supplement=()):
    originals = {path(row["caminho"]) for row in base}
    if not originals or len(originals) != len(base):
        raise ValueError("invalid baseline")
    items = []
    used = set()
    seen = set()
    for row in moves:
        origin = path(row["origem"])
        targets = tuple(path(name) for name in row["destinos"].split(","))
        require(row, ("responsabilidade", "controle", "decisão"))
        if origin in seen or len(targets) != len(set(targets)):
            raise ValueError(f"invalid migration for {origin}")
        seen.add(origin)
        used.update(targets)
        items.append(Item(origin, targets, row["tarefa"], row["decisão"]))
    if seen != originals:
        raise ValueError(f"unmatched origins {sorted(seen ^ originals)}")
    for action, batch in (("novo", additions), ("suplemento", supplement)):
        for row in batch:
            target = path(row["destino"])
            require(row, ("responsabilidade",))
            if target in used or target in originals:
                raise ValueError(f"ambiguous addition {target}")
            used.add(target)
            items.append(Item(None, (target,), row["tarefa"], action))
    return items


def exclusion(name):
    # Apply the plan's exclusions only after matching all declared targets.
    # This cannot hide an original file, even an original test or document.
    suffix = PurePosixPath(name).suffix
    if name.startswith("docs/research/reconstrucao/") and suffix in {".md", ".tsv", ".txt"}:
        return "docs"
    if name.startswith("tests/reconstrucao/") and suffix in {
        ".py", ".rs", ".java", ".xml", ".md", ".jsonl", ".txt", ".sh"
    }:
        return "tests"
    if re.fullmatch(r"tasks/2(?:4[1-9]|5[0-6])-[a-z0-9-]+\.md", name):
        return "tasks"
    return None


def compare(items, files):
    accounted = set()
    rows = []
    for item in items:
        missing = tuple(p for p in item.targets if p not in files)
        accounted.update(item.targets)
        if item.origin:
            accounted.add(item.origin)
        if missing:
            status = "missing" if len(missing) == len(item.targets) else "partial"
        elif item.origin in files and item.origin not in item.targets:
            status = "coexists"
        else:
            status = "present"
        rows.append((item, status, missing))
    extra = set()
    for name in sorted(files - accounted):
        group = exclusion(name)
        if group is None:
            extra.add(name)
        else:
            rows.append((Item(None, (name,), "AET-241", group), "excluded", ()))
    return rows, extra


def report(planned, files, out):
    rows, extra = compare(planned, files)
    print("task\taction\torigin\ttargets\tstatus\tmissing", file=out)
    for item, status, missing in rows:
        print(item.owner, item.action, item.origin or "-", ",".join(item.targets),
              status, ",".join(missing) or "-", sep="\t", file=out)
    for name in sorted(extra):
        print("-", "-", "-", name, "unmapped", "-", sep="\t", file=out)
    return int(bool(extra) or any(status not in {"present", "excluded"} for _, status, _ in rows))


def main():
    # Read the proposal and index in the same repository. A developer's
    # untracked module must not make a missing release artifact look present.
    docs = ROOT / "docs/research/reconstrucao"

    def table(name):
        with (docs / name).open(encoding="utf-8", newline="") as stream:
            reader = csv.DictReader(stream, delimiter="\t")
            fields = reader.fieldnames
            if not fields or len(set(fields)) != len(fields):
                raise ValueError(f"invalid header in {name}")
            rows = list(reader)
            if any(None in row or None in row.values() for row in rows):
                raise ValueError(f"incomplete row in {name}")
            return rows

    try:
        items = plan(table("base.tsv"), table("indices/migracao.tsv"),
                     table("indices/novos.tsv"), table("indices/suplemento.tsv"))
        data = subprocess.check_output(["git", "ls-files", "--stage", "-z"], cwd=ROOT)
        return report(items, tracked(data), sys.stdout)
    except (OSError, subprocess.CalledProcessError, KeyError, ValueError, csv.Error) as exc:
        print(f"migration: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
