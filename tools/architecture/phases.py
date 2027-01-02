"""Reconcile the original method ledger with per-owner architectural decisions."""
from collections import Counter, defaultdict
import csv
import hashlib
from pathlib import PurePosixPath
import re


FIELDS = ("id current decision owner rationale consumers pending_consumers duplicates "
          "dependencies peers tests evidence commit opportunity optimized pending").split()
OWNERS = {"core", "shared", "subsystems", "platforms", "interfaces"}
DECISIONS = {"keep", "move", "merge", "rewrite", "remove", "create", "pending"}
# Freeze identities only. Evidence and current locations can continue to evolve.
ORIGINAL_IDS = "b12368b167e6430b7f677506feb5ac9b0573adfdf499380279c1e49d31bb83eb"


def identity_digest(originals):
    return hashlib.sha256("\n".join(sorted(originals)).encode()).hexdigest()


def require_questions(checks):
    missing = {f"G{i:02}" for i in range(2, 7)} - {
        key for key, item in checks.items()
        if item.get("scope") == "campaign" and item.get("check") == "phases"}
    if missing:
        raise ValueError(f"missing phase requirements: {sorted(missing)}")


def owner(key):
    path = key.split("#")[0]
    return path.split("/")[0] if "/" in path else "core"


def audit(originals, rows, aliases=None):
    """Report structural readiness only. Independent review remains mandatory."""
    aliases = aliases or {}
    issues = defaultdict(list)
    baseline = Counter(originals)
    groups = defaultdict(Counter)
    folders = defaultdict(Counter)
    targets = defaultdict(list)
    transfers = defaultdict(list)
    pending_rows = {"originals": 0, "created": 0}
    seen = set()
    classified = set()
    totals = Counter()
    for key, count in baseline.items():
        if count != 1:
            issues["duplicate_origin"].append(key)
        groups[owner(key)]["originals"] += 1
        folders[str(PurePosixPath(key.split("#")[0]).parent)]["originals"] += 1
    for row in rows:
        key = aliases.get(row["id"], row["id"])
        if key in seen:
            issues["duplicate_id"].append(key)
            continue
        seen.add(key)
        decision, target = row["decision"], row["current"]
        if decision not in DECISIONS or (decision == "create") != (key not in baseline):
            issues["unknown"].append(key)
            continue
        classified.add(key)
        if decision == "create" and (target != key or key in aliases):
            issues["created_identity"].append(key)
        group = groups[owner(key)]
        group[decision] += 1
        folder = folders[str(PurePosixPath(key.split("#")[0]).parent)]
        folder[decision] += 1
        totals[decision] += 1
        if decision == "pending" or row["pending"] not in ("", "-"):
            issues["pending"].append(key)
            kind = "created" if decision == "create" else "originals"
            pending_rows[kind] += 1
            group["pending_" + kind] += 1
            folder["pending_" + kind] += 1
        if row["optimized"] != "0":
            issues["premature"].append(key)
        for field in ("dependencies", "duplicates", "pending_consumers"):
            if row[field] != "0":
                issues[field].append(key)
        required = ["rationale", "consumers", "evidence"]
        if decision not in ("keep", "pending"):
            required.extend(["tests", "commit"])
            if not re.fullmatch("[0-9a-f]{7,40}", row["commit"]):
                issues["revision"].append(key)
        for field in required:
            if row[field].strip() in ("", "-", "?"):
                issues[field].append(key)
        if row["owner"] not in OWNERS:
            issues["owner"].append(key)
        if decision == "remove":
            if target != "-":
                issues["removed_target"].append(key)
        elif decision != "pending":
            if owner(target) != row["owner"] or not re.fullmatch(r"[^#]+#\d+:\d+#[^#]+", target):
                issues["target"].append(key)
            targets[target].append(decision)
        if decision in ("move", "merge") or owner(key) != row["owner"]:
            if target == key:
                issues["unchanged_move"].append(key)
            if not {owner(key), row["owner"], "core"} <= set(row["peers"].split(",")):
                issues["peers"].append(key)
        if decision in ("move", "merge"):
            # Preserve every origin of a shared destination, even before approval.
            transfers[target].append({**row, "id": key})
        if decision == "keep" and (owner(key) != row["owner"] or
                                   key.split("#")[::2] != target.split("#")[::2]):
            issues["unreported_move"].append(key)
    for target, kinds in targets.items():
        if len(kinds) - kinds.count("merge") > 1:
            issues["collision"].append(target)
    missing = sorted(baseline.keys() - classified)
    if missing:
        issues["missing"] = missing
    for key in missing:
        groups[owner(key)]["missing"] += 1
        folders[str(PurePosixPath(key.split("#")[0]).parent)]["missing"] += 1
    return dict(originals=len(baseline), decisions=sum(totals.values())-totals["pending"]-totals["create"],
                pending_rows=pending_rows, declared_transfers=dict(transfers),
                created=totals["create"], groups=dict(groups), folders=dict(folders), issues=dict(issues),
                ready=bool(baseline) and not issues)


def read(path, fields=None):
    with path.open(encoding="utf-8", newline="") as stream:
        data = csv.DictReader(stream, delimiter="\t")
        if fields and data.fieldnames != fields:
            raise ValueError(f"invalid phase header: {path.name}")
        for row in data:
            if None in row or None in row.values():
                raise ValueError(f"invalid phase row: {path.name}:{data.line_num}")
            yield row


def report(root, current=None, *, expected_ids=ORIGINAL_IDS):
    folder = root / "docs/research/reconstrucao/indices"
    originals = [f"{r['file']}#{r['origin']}#{r['method']}" for r in read(folder / "revisoes.tsv")]
    aliases = {}
    for row in read(folder / "posicoes_onda2.tsv"):
        old, new = (f"{row['file']}#{row[k]}#{row['method']}" for k in ("wave2", "original"))
        if old in aliases or old in originals or new not in originals or new in aliases.values():
            raise ValueError(f"ambiguous wave identity: {old}")
        aliases[old] = new
    rows = []
    for path in sorted(folder.glob("fase_*.tsv")):
        for row in read(path, FIELDS):
            if path.stem != "fase_" + owner(row["id"]):
                raise ValueError(f"wrong source ledger: {row['id']}")
            rows.append(row)
    data = audit(originals, rows, aliases)
    if identity_digest(originals) != expected_ids:
        data["issues"]["baseline_changed"] = ["revisoes.tsv"]
    data["aliases"] = len(aliases)
    data["structural_checks_only"] = True
    if current is None:
        data["issues"]["no_receipt"] = ["src"]
        data["ready"] = False
        return data
    data["current_methods"] = len(current)
    reconcile(rows, current, data["issues"])
    data["ready"] &= not data["issues"]
    return data


def reconcile(rows, current, issues):
    """An outstanding decision can still have an exact observed location."""
    mapped = set()
    removed = []
    for row in rows:
        if row["decision"] == "remove":
            removed.append(row["id"])
            continue
        if row["decision"] == "pending" and row["current"] == "-":
            continue
        if row["current"] not in current:
            issues.setdefault("recheck_location", []).append(row["id"])
        else:
            mapped.add(row["current"])
    remaining = current - mapped
    names = {tuple(key.split("#")[::2]) for key in remaining}
    for key in removed:
        if key in current or tuple(key.split("#")[::2]) in names:
            issues.setdefault("still_present", []).append(key)
    if remaining:
        issues["unmapped_current"] = sorted(remaining)
