"""Measure only the property control's supervisor intervals in full hosted traces."""
import json
from pathlib import Path
import sys

from home_results import write


def analyze(directory):
    marks = {r["event"]: r["monotonic_ns"] for r in
             map(json.loads, (directory / "activation.jsonl").read_text().splitlines())}
    server = (directory / "managed.stderr").read_text(errors="replace")
    start = marks["session.prepare"]
    spawn = marks["managed.spawn"]
    sent = marks.get("property.incomplete.sent")
    checked = marks.get("property.incomplete.verified")
    if (sent is None) != (checked is None):
        raise ValueError("incomplete property trace")
    if sent is not None and not (start <= sent <= checked <= marks["shell.spawn"]
                                 and sent <= spawn <= marks["shell.spawn"]):
        raise ValueError("property validation did not overlap preparation")
    denied = 'Access denied finding property "init.svc.bootanim"' in server
    if sent is not None and denied:
        raise ValueError("animation service lookup denied")
    if "control.locked.observed" in marks or "control.transient.observed" in marks:
        if "activity.application.observed" in marks:
            raise ValueError("application in blocked control")
        application = "-"
    else:
        application = round((marks["activity.application.observed"]-start)/1e6, 3)
    return dict(run=directory.name[-8:], overlap=int(sent is not None),
                disabled=int("Wallpaper service disabled by config" in server),
                timeout=server.count("BOOT TIMEOUT"), denied=int(denied),
                prepare_to_managed_ms=round((spawn-start)/1e6, 3),
                verification_after_spawn_ms=round((checked-spawn)/1e6, 3) if checked else "-",
                send_to_verification_ms=round((checked-sent)/1e6, 3) if checked else "-",
                prepare_to_application_ms=application)


if __name__ == "__main__":
    write(Path(sys.argv[1]), [analyze(Path(d)) for d in sys.argv[2:]])
