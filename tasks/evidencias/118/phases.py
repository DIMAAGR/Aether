"""Opening phases of hosted visual sessions, from activation.jsonl and the
presenter's first_frame_ms (AET-118/043, Pós-M06). Measured facts only.
usage: python3 -I phases.py <label>=<session dir> ..."""
import json
import re
import sys
from pathlib import Path

# (name, start event, end event): first occurrence of each, in ms.
PHASES = [
    ("core_to_managed", "session.prepare", "managed.spawn"),
    ("system_server_to_offers", "managed.spawn", "package.offers.observed"),
    ("package_binder", "package.offers.observed", "package.binder.acquired"),
    ("audio_start", "audio.start.wait", "audio.start.observed"),
    ("storage_dispatch", "storage.dispatch.wait", "storage.dispatch.observed"),
    ("direct_to_idle", "direct.request", "activity.idle.confirmed"),
    ("idle_to_unlock", "activity.idle.confirmed", "user.unlock.observed"),
    ("unlock_to_dispatch", "user.unlock.observed", "core.visual.dispatch"),
    ("dispatch_to_spawn", "core.visual.dispatch", "activity.spawn"),
    ("prepare_to_spawn", "session.prepare", "activity.spawn"),
    ("preview_open", "worker.preview.started", "worker.preview.before_close"),
    ("teardown", "session.stop.requested", "session.readiness.withdrawn"),
]

for argument in sys.argv[1:]:
    label, _, path = argument.partition("=")
    folder = Path(path)
    first = {}
    for line in (folder / "activation.jsonl").read_text().splitlines():
        if line.startswith("{"):
            event = json.loads(line)
            first.setdefault(event.get("event"), event["monotonic_ns"])
    row = {"label": label, "session": folder.name}
    for name, start, end in PHASES:
        if start in first and end in first:
            row[name] = round((first[end] - first[start]) / 1e6, 1)
    frame = re.search(r"^first_frame_ms=([0-9.]+)$", (folder / "preview.stdout").read_text(), re.M)
    row["first_frame_ms"] = round(float(frame[1]), 1) if frame else None
    if frame and "prepare_to_spawn" in row:
        row["prepare_to_first_frame"] = round(row["prepare_to_spawn"] + row["first_frame_ms"], 1)
    print(json.dumps(row), flush=True)
