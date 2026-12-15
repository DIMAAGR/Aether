"""Reconcile the storage handler and the user transition on one Android log clock."""
import json
from pathlib import Path
import re
import sys

from environment_identity import timeline
from home_results import write


def overlap(server, vold, *, local=False):
    times = timeline(server)
    markers = {
        "wait": "Waiting for service 'media.player'",
        "fallback": "Service media.player didn't start. Returning NULL",
        "reset": "StorageManagerService: Resetting vold...",
    }
    if local:
        if any(markers[key] in server for key in ("wait", "fallback")):
            raise ValueError("remote player lookup in local profile")
        markers = {"local": "MediaCodecList: Allowing only non-surface-encoder OMX codecs",
                   "reset": markers["reset"]}
    tids = set()
    for key, marker in markers.items():
        matches = re.findall(r"^\S+ (\d+):(\d+):(\d+)\.(\d+) +(\d+) +(\d+) .*?" + re.escape(marker),
                             server, re.M)
        if len(matches) != 1:
            raise ValueError(f"missing or ambiguous {key}")
        h, m, s, ms, pid, tid = map(int, matches[0])
        times[key] = ((h * 60 + m) * 60 + s) * 1000 + ms
        tids.add((pid, tid))
    points = [times[key] for key in markers]
    if len(tids) != 1 or points != sorted(points):
        raise ValueError("cannot relate the storage handler intervals")
    pid, tid = tids.pop()
    error = re.findall(r"^vold: rejected code=8 exception=(-?\d+)$", vold, re.M)
    return dict(pid=pid, tid=tid, media_wait_ms=0 if local else times["fallback"]-times["wait"],
                fallback_to_reset_ms=None if local else times["reset"]-times["fallback"],
                reset_minus_unlocking_ms=times["reset"]-times["unlocking"],
                retry=int("UNLOCK_USER lost from vold reset" in server),
                user_started_requests=vold.splitlines().count("binder: TF_CLEAR_BUF method 8"),
                user_started_errors=",".join(error) or "-",
                storaged_retries=server.count("storaged not found; trying again"))


if __name__ == "__main__":
    rows = []
    for ledger in sys.argv[2:]:
        for entry in map(json.loads, Path(ledger).read_text().splitlines()):
            directory = Path(entry["directory"])
            row = dict(run=directory.name[-8:], evidence=entry["evidence"], exit=entry["exit"])
            try:
                row.update(overlap((directory / "managed.stderr").read_text(errors="replace"),
                                   (directory / "vold.stderr").read_text()))
            except (OSError, ValueError, KeyError) as error:
                print(row["run"], error)
                row["incomplete"] = 1
            rows.append(row)
    write(Path(sys.argv[1]), rows)
    if not rows or any(row.get("incomplete") for row in rows):
        raise SystemExit("incomplete storage observation")
