"""Compare signed products without pooling reboot controls or failed sessions."""
import json
from pathlib import Path
import argparse

from environment_identity import observe
from home_campaign import EVIDENCE
from home_profile import spans
from home_results import results, summary, write
from wallpaper_campaign import plan


def report(ledger, prefix, repeat=None):
    workers, rows, costs = [], [], []
    entries = [json.loads(line) for line in ledger.read_text().splitlines()]
    expected = list(plan())
    if repeat is not None:
        if not 1 <= repeat <= len(expected):
            raise ValueError("unknown attempt")
        expected = [expected[repeat - 1]]
    for run in entries:
        result = results(run, workers)
        # Monotonic time on Darwin can omit host sleep before shell.spawn.
        # Use local evidence timestamps as a separate exclusion check only.
        evidence = EVIDENCE.parents[1] / "logs" / run["evidence"]
        elapsed = (evidence / "exit.txt").stat().st_mtime - evidence.stat().st_birthtime
        result["wall_check_ms"] = round(elapsed * 1000, 2)
        if abs(result["wall_check_ms"] - result["command_ms"]) > 1000:
            result["clock_gap"] = 1
        server = (Path(run["directory"]) / "managed.stderr").read_text(errors="replace")
        disabled = "Wallpaper service disabled by config" in server
        started = "StartWallpaperManagerService took to complete:" in server
        result.update(disabled=run["disabled"], wallpaper_started=int(started),
                      product_verified=int(disabled == bool(run["disabled"]) and disabled != started),
                      phase1000=int("Starting phase 1000" in server))
        try:
            proof = observe({k: str(v) for k, v in result.items()}, Path(run["directory"]))
            for key in ("vold_prepared", "shell_unlocked", "locked_denial", "authorization_warning",
                        "phase600_to_phase1000_ms", "phase1000_to_unlocked_ms"):
                result[key] = proof[key]
        except ValueError as error:
            print(error)
            result["gate"] = "failed"
        rows.append(result)
        for pid, tid, start, end, name, depth, own in spans(server):
            if end - start >= 50:
                costs.append(dict(run=result["run"], pid=pid, tid=tid, depth=depth, name=name,
                                  inclusive_ms=end-start, exclusive_ms=own))
    for suffix, records in [("", rows), ("-workers", workers), ("-spans", costs)]:
        if records:
            write(Path(f"{prefix}{suffix}.tsv"), records)
    stats = []
    for flag in (0, 1):
        valid = [r for r in rows if r["disabled"] == flag and r["product_verified"]
                 and r["secure"] and not r["exit"]]
        stats.extend(dict(disabled=flag, **r) for r in summary(valid))
    if stats:
        write(Path(f"{prefix}-stats.tsv"), stats)
    for r in rows:
        print(r["run"], r["mode"], r["disabled"], r["exit"], r["gate"],
              r["timeout30"], r.get("first_ms"), r.get("session_ms"))
    if [(r["mode"], r["disabled"]) for r in entries] != expected:
        raise SystemExit("incomplete or reordered campaign")
    if any(r["exit"] or r["gate"] == "failed" or not r["secure"] or not r["product_verified"]
           or r["clock_gap"] or (r["disabled"] and r["timeout30"]) for r in rows):
        raise SystemExit("campaign has failures, see individual rows")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path)
    parser.add_argument("prefix")
    parser.add_argument("--repeat", type=int)
    args = parser.parse_args()
    report(args.ledger, args.prefix, args.repeat)
