"""Order the methods of one Core opening report, or compare two of them.

    aether run PACKAGE --profile --profile-source core > after.json
    python3 -I tools/profile/openings.py after.json --sort exclusive
    python3 -I tools/profile/openings.py before.json after.json --sort total

Reads the JSON format 2 of the Core, aggregate, detailed or trace. Lab bundles
and `stages.jsonl` have their own readers. A value that a report does not state is
`?` in the table and null in `--json`, never zero. A report with loss proves no
regression. Neither does a list of events cut by --profile-min-duration, because
its sums leave the short calls out. One pair of openings is not a benchmark.
"""

import argparse
import json
import os
import re
import sys

VERSION = 2
SCHEMA = "aether-openings/1"
MAX_BYTES = 64 * 1024 * 1024
SORTS = {"total": "total_ns", "exclusive": "exclusive_ns", "critical": "critical_ns", "max": "max_ns", "calls": "calls"}
VALUES = ("calls", "errors", "total_ns", "exclusive_ns", "critical_ns", "max_ns")
MODES = ("Aggregate", "Detailed", "Trace")
LIMITS = {"queue", "events", "bytes", "duration_ns"}
LOSSES = {"full", "disconnected", "invalid", "depth"}
NAME = re.compile(r"(?!/)(?!.*\.\.)[A-Za-z0-9_./:-]{1,256}")


def require(value):
    if not value:
        raise ValueError


def number(value):
    """The format keeps 64-bit integers as decimal text."""
    require(isinstance(value, str) and re.fullmatch(r"[0-9]{1,39}", value))
    return int(value)


def optional(row, key):
    value = row.get(key)
    return None if value is None else number(value)


def label(row, key):
    require(isinstance(row[key], str) and NAME.fullmatch(row[key]))
    return row[key]


def add(a, b):
    return None if a is None or b is None else a + b


def of_method(row):
    unclassified = optional(row, "unclassified")
    return {
        "calls": number(row["calls"]),
        # Older reports did not count the results they could not classify.
        "errors": number(row["errors"]) if unclassified == 0 else None,
        "total_ns": number(row["total_ns"]),
        "exclusive_ns": optional(row, "exclusive_ns"),
        "critical_ns": None,
        "max_ns": number(row["max_ns"]),
    }


def of_event(row):
    elapsed = number(row["end_ns"]) - number(row["start_ns"])
    require(elapsed >= 0)
    return {
        "calls": 1,
        "errors": None if row["outcome"] == "Returned" else int(row["outcome"] in ("Error", "Panicked")),
        "total_ns": elapsed,
        "exclusive_ns": optional(row, "exclusive_ns"),
        "critical_ns": optional(row, "critical_ns"),
        "max_ns": elapsed,
    }


def of_selection(value, unit):
    """What a minimum duration left in the list. Absent when none was asked."""
    if value is None:
        return None
    require(set(value) == {"min_ns", "unit", "total", "selected"} and value["unit"] == unit)
    result = {k: v if k == "unit" else number(v) for k, v in value.items()}
    require(result["selected"] <= result["total"])
    return result


def of_limits(value):
    require(value is None or set(value) == LIMITS)
    return value and {k: number(v) for k, v in value.items()}


def load(path):
    """Methods by name and file. A line moves between builds, so it is no key."""
    require(os.path.getsize(path) <= MAX_BYTES)
    with open(path, "rb") as source:
        report = json.loads(source.read(MAX_BYTES + 1))
    require(isinstance(report, dict) and report["v"] == VERSION)
    loss = report["loss"]
    require(set(loss) == LOSSES)
    flags = [report[k] for k in ("closed", "fragmented", "expired")]
    require(all(isinstance(flag, bool) for flag in flags))
    lost = sum(map(number, loss.values())) + number(report["discarded"])
    grouped = "methods" in report
    require(grouped != ("events" in report))
    mode = report.get("mode")
    require(mode is None or mode in MODES and grouped == (mode == "Aggregate"))
    selection = of_selection(report.get("selection"), "methods" if grouped else "events")
    cut = selection is not None and selection["selected"] < selection["total"]
    methods = {}
    for row in report["methods" if grouped else "events"]:
        values = of_method(row) if grouped else of_event(row)
        key = label(row, "name"), label(row, "file")
        known = methods.get(key)
        if known:
            longest = max(known["max_ns"], values["max_ns"])
            values = {k: add(known[k], values[k]) for k in VALUES} | {"max_ns": longest}
        methods[key] = values
    return {
        "complete": flags == [True, False, False] and lost == 0,
        # Totals of a listed method include its short calls. Sums of listed
        # events do not, so they cannot stand for the method.
        "whole": grouped or not cut,
        "cut": cut,
        "mode": mode,
        "limits": of_limits(report.get("limits")),
        "selection": selection,
        "methods": methods,
    }


def ordered(methods, field):
    """Largest first, unknown last, equal values by name."""
    def rank(item):
        value = item[1][field]
        return value is None, -(value or 0), item[0]
    return [{"name": k[0], "file": k[1]} | row for k, row in sorted(methods.items(), key=rank)]


def compare(before, after, field):
    comparable = all(side["complete"] and side["whole"] for side in (before, after))
    # A method missing from a cut list may only have been short.
    absence = comparable and not before["cut"] and not after["cut"]
    old, new = before["methods"], after["methods"]
    changes, unknown = {}, []
    for key in sorted(old.keys() & new.keys()):
        a, b = old[key][field], new[key][field]
        if not comparable or a is None or b is None:
            unknown.append(key[0])
        else:
            changes[key] = {"before": a, "after": b, "change": b - a}
    rows = ordered(changes, "change")
    return {
        "comparable": comparable,
        "regressions": [row for row in rows if row["change"] > 0],
        "improvements": [row for row in reversed(rows) if row["change"] < 0],
        # With loss, absence may only mean that the record was dropped.
        "appeared": sorted(k[0] for k in new.keys() - old.keys()) if absence else None,
        "gone": sorted(k[0] for k in old.keys() - new.keys()) if absence else None,
        "unknown": unknown,
    }


def cell(field, value):
    """The clock of the capture does not justify more than microseconds."""
    if value is None:
        return "?"
    return str(round(value / 1000)) if field.endswith("_ns") else str(value)


def show(side, rows):
    if not side["complete"]:
        print("incomplete capture: values are lower bounds")
    if side["cut"]:
        chosen = side["selection"]
        print(f"{chosen['selected']} of {chosen['total']} {chosen['unit']} listed, minimum {chosen['min_ns']} ns")
    if not side["whole"]:
        print("sums cover the listed events only")
    print("  ".join([f"{'method':32}", *(f"{f.replace('_ns', '_us'):>12}" for f in VALUES), "file"]))
    for row in rows:
        print("  ".join([f"{row['name']:32}", *(f"{cell(f, row[f]):>12}" for f in VALUES), row["file"]]))


def show_changes(result, field):
    if not result["comparable"]:
        print("incomplete or cut capture: no method can be called a regression")
    for title in ("regressions", "improvements"):
        print(f"{title} ({field.replace('_ns', '_us')}): {len(result[title])}")
        for row in result[title]:
            values = " -> ".join(cell(field, row[k]) for k in ("before", "after"))
            sign = "+" if row["change"] > 0 else ""
            print(f"  {row['name']:32} {values}  {sign}{cell(field, row['change'])}  {row['file']}")
    for title in ("appeared", "gone", "unknown"):
        names = result[title]
        print(f"{title}: {'?' if names is None else ', '.join(names) or '-'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("reports", nargs="+", metavar="REPORT", help="one to order, or before and after")
    parser.add_argument("--sort", choices=SORTS, default="total")
    parser.add_argument("--json", action="store_true")
    options = parser.parse_args()
    if len(options.reports) > 2:
        parser.error("give one report, or the one before and the one after")
    field = SORTS[options.sort]
    try:
        sides = [load(path) for path in options.reports]
    except (OSError, ValueError, KeyError, TypeError, AttributeError, RecursionError):
        # Neither a path nor the content of a refused file goes to the output.
        raise SystemExit("openings: not a readable Core opening report of format 2") from None
    if len(sides) == 2:
        result = {"schema": SCHEMA, "sort": options.sort} | compare(*sides, field)
        display = lambda: show_changes(result, field)
    else:
        rows = ordered(sides[0]["methods"], field)
        facts = {k: sides[0][k] for k in ("complete", "mode", "limits", "selection")}
        result = {"schema": SCHEMA, "sort": options.sort} | facts | {"methods": rows}
        display = lambda: show(sides[0], rows)
    if options.json:
        json.dump(result, sys.stdout, indent=1)
    else:
        display()


if __name__ == "__main__":
    main()
