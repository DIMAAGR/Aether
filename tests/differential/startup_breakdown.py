"""Join hosted observations by run, without counting nested intervals as savings."""
import json
from pathlib import Path
import sys

from home_results import write
from home_profile import spans
from storage_overlap import overlap
from application_profile import sample


def timeline(row, marks):
    # Reconstruct the prefix from the recorded interval (microsecond resolution).
    request = ("direct.request",) if row["mode"] in ("aether-reopen-direct", "aether-reopen-direct-local") else ("home.authorized", "home.spawn")
    events = ("session.prepare", "managed.spawn", "launch.prepare", "shell.spawn",
              *request, "zygote.boot_completed",
              "activity.authorized", "activity.spawn", "activity.application.observed",
              "activity.create.observed", "activity.resume.observed",
              "activity.destroy.observed", "session.stop.requested", "session.readiness.withdrawn")
    origin = marks["activity.spawn"] - round(row["request_spawn_ms"] * 1e6)
    last, previous = "command", origin
    for event in events:
        now = marks[event]
        if now < previous:
            raise ValueError(f"reversed interval {last} to {event}")
        if event == "activity.application.observed" and abs((now-origin)/1e6-row["request_application_ms"]) > .0011:
            raise ValueError("inconsistent application observation")
        yield dict(run=row["run"], mode=row["mode"], ok=row["ok"], start=last, end=event,
                   elapsed_ms=round((now-origin)/1e6, 3), interval_ms=round((now-previous)/1e6, 3))
        last, previous = event, now


def analyze(row):
    directory = Path("target/differential/aet-030-window-manager-verified-" + row["run"])
    server = (directory / "managed.stderr").read_text(errors="replace")
    graphics = (directory / "authority.stderr").read_text()
    result = dict(run=row["run"], mode=row["mode"], ok=row["ok"], rebuilt=row["rebuilt"])
    result.update(overlap(server, (directory/"vold.stderr").read_text(),
                          local=row["mode"] == "aether-reopen-direct-local"))
    app = sample(dict(directory=str(directory), exit=int(not row["ok"]), early=1))
    result.update({"app_"+k: v for k,v in app.items() if k not in ("run","exit","early")})
    for stage in ("caller","owner","interface","decode"):
        result[stage] = graphics.count("transaction denial stage="+stage)
    result["unsupported_sink"] = graphics.count("unsupported sink type=")
    result["permission"] = graphics.count("layer transaction rejected with status -1\n")
    result["unsupported"] = graphics.count("layer transaction rejected with status -38\n")
    result["keystore_warning"] = server.count("KeyStoreAuthorization: Can not connect to keystore")
    result["display_ack"] = graphics.count("surfaceflinger: acknowledged update=")
    result["ui"] = int((directory/"android-ui.stderr").exists())
    result["allocator"] = int((directory/"graphics-allocator.stderr").exists())
    if result["permission"]+result["unsupported"] != row["sf_reject"]:
        raise ValueError(f'unclassified rejection in {row["run"]}')
    phases = [dict(run=row["run"], pid=p, tid=t, depth=depth, stage=name,
                   inclusive_ms=end-start, exclusive_ms=own)
              for p,t,start,end,name,depth,own in spans(server)
              if end-start >= 100]
    marks = {m["event"]: m["monotonic_ns"] for m in
             map(json.loads, (directory/"activation.jsonl").read_text().splitlines())}
    return result, phases, list(timeline(row, marks))


if __name__ == "__main__":
    results, spans_by_run, intervals = [], [], []
    for path in sys.argv[2:]:
        for line in Path(path).read_text().splitlines():
            row, phases, timeline_rows = analyze(json.loads(line))
            intervals.extend(timeline_rows)
            results.append(row)
            spans_by_run.extend(phases)
    write(Path(sys.argv[1]+".tsv"), results)
    write(Path(sys.argv[1]+"-spans.tsv"), spans_by_run)
    write(Path(sys.argv[1]+"-timeline.tsv"), intervals)
