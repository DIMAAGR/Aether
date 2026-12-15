"""Compare signed products without pooling reboot controls or failed sessions."""
import json
from pathlib import Path
import argparse

from environment_identity import observe
from home_campaign import EVIDENCE
from home_profile import spans
from home_results import results, summary, write
from wallpaper_campaign import plan


def report(ledger, prefix, repeat=None, *, audio=False):
    workers, rows, costs = [], [], []
    entries = [json.loads(line) for line in ledger.read_text().splitlines()]
    variant = "early" if audio else "disabled"
    if audio:
        from audio_campaign import ORDER
        expected = [("window", flag) for flag in ORDER]
    else:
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
        if audio:
            with (evidence / "stderr.log").open(errors="replace") as log:
                result["rebuilt"] = int(any("Compiling aether v" in line for line in log))
            early = run["early"]
            marks = [json.loads(line) for line in
                     (Path(run["directory"]) / "activation.jsonl").read_text().splitlines()]
            events = [m for m in marks if m["event"] in ("audio.prepare", "audio.delayed", "audio.registered")]
            waits = server.count("AudioSystem: getService: waiting for media.audio_policy")
            result.update(early=early, policy_waits=waits)
            if ([m["event"] for m in events] != ["audio.prepare" if early else "audio.delayed", "audio.registered"]
                    or bool(waits) == bool(early) or not disabled or not run["optimized"]
                    or not run["counters"] or result["gate"] != "normal"
                    or result["events"] != 7 or result.get("shell_unlocked") != 1):
                result["gate"] = "failed"
            else:
                result["registration_ms"] = round((events[1]["monotonic_ns"] - events[0]["monotonic_ns"]) / 1e6, 2)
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
        valid = [r for r in rows if r[variant] == flag and r["product_verified"]
                 and r["secure"] and not r["exit"] and not r.get("rebuilt")]
        stats.extend({variant: flag, **r} for r in summary(valid))
    if stats:
        write(Path(f"{prefix}-stats.tsv"), stats)
    for r in rows:
        print(r["run"], r["mode"], r[variant], r["exit"], r["gate"],
              r["timeout30"], r.get("first_ms"), r.get("session_ms"))
    if [(r["mode"], r[variant]) for r in entries] != expected:
        raise SystemExit("incomplete or reordered campaign")
    if any(r["exit"] or r["gate"] == "failed" or not r["secure"] or not r["product_verified"]
           or r["clock_gap"] or (r["disabled"] and r["timeout30"]) for r in rows):
        raise SystemExit("campaign has failures, see individual rows")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path)
    parser.add_argument("prefix")
    parser.add_argument("--repeat", type=int)
    parser.add_argument("--audio", action="store_true")
    args = parser.parse_args()
    report(args.ledger, args.prefix, args.repeat, audio=args.audio)
