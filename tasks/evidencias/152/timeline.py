"""AET-152 click timeline: one clock, exclusive stages, median/p95/p99.

Every session must pass tests/differential/counter_clicks.py first. Mach
uptime stamps (presenter, Python relay) move to the guest CLOCK_MONOTONIC
with the presenter's calibration pair. Guest stamps come from System.nanoTime
(HeadlessServer, FrameworkProbe) and from the Rust SurfaceFlinger timing
lines of the counter-audit build.

Usage: timeline.py SESSION_DIR:RELAY_STDOUT [...] [--json OUT]
"""
import argparse
import json
from pathlib import Path
import re
import statistics
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tests" / "differential"))
from counter_clicks import audit, guest_clock, require  # noqa: E402

# (name, start point, end point). The points form the critical path of
# one click. Points are named after the component that stamps them.
STAGES = [
    ("presenter.map", "up.received", "up.sent"),
    ("presenter_to_sf", "up.sent", "sf.gesture"),
    ("sf_to_relay", "sf.gesture", "relay.begin"),
    ("relay", "relay.begin", "relay.forwarded"),
    ("relay_to_system_server", "relay.forwarded", "dispatch.received"),
    ("system_server.authorize", "dispatch.received", "dispatch.authorized"),
    ("system_server.event", "dispatch.authorized", "dispatch.created"),
    ("system_server.lookup", "dispatch.created", "dispatch.injecting"),
    ("input_to_set_text", "dispatch.injecting", "app.before"),
    ("app.set_text", "app.before", "app.after"),
    ("app.until_draw", "app.after", "app.draw"),
    ("app.draw_to_sf", "app.draw", "sf.queued"),
    ("sf.until_latch", "sf.queued", "sf.sent"),
    ("sf_to_presenter", "sf.sent", "presenter.received"),
    ("presenter.encode", "presenter.received", "presenter.submit"),
    ("macos.display", "presenter.submit", "presenter.presented"),
]
SUMMARIES = [
    ("total", "up.received", "presenter.presented"),
    ("aether", "up.received", "presenter.submit"),
    ("input", "up.received", "dispatch.injecting"),
    ("inject_sync", "dispatch.injecting", "dispatch.finished"),
    ("app", "dispatch.injecting", "sf.queued"),
    ("display", "sf.queued", "presenter.presented"),
    # DOWN edge: the bare socket hop, and how long UP waits behind DOWN.
    ("down.relay_to_system_server", "down.relay.forwarded", "down.dispatch.received"),
    ("down.system_server", "down.dispatch.received", "down.dispatch.finished"),
    ("up.waits_down", "down.dispatch.finished", "dispatch.received"),
]
TIMING = re.compile(r"^surfaceflinger: timing (\w+) layer=(\d+) (action|frame)=(\d+) ns=(\d+)$", re.M)


def timings(authority, layer):
    rows = {"gesture": [], "queued": {}, "sent": {}, "receipt": {}}
    for stage, owner, key, value, ns in TIMING.findall(authority):
        if int(owner) != layer:
            continue
        if stage == "gesture":
            rows[stage].append((int(value), int(ns)))
        else:
            require(int(value) not in rows[stage], f"repeated {stage} frame {value}")
            rows[stage][int(value)] = int(ns)
    return rows


def session(directory, relay):
    result = audit(directory, relay, require_dispatch=True, require_text=True)
    require("offset_ns" in result["clock"], "session without clock calibration")
    guest = guest_clock(result["clock"])
    variant = re.findall(r"^layer display_sync=(\d) drawables=(\d)$",
                         (directory / "preview.stdout").read_text(), re.M)
    sf = timings((directory / "authority.stderr").read_text(), result["layer"])
    ups = [ns for action, ns in sf["gesture"] if action == 1]
    require([a for a, _ in sf["gesture"]] == [0, 1] * len(result["clicks"]), "unpaired SF gestures")
    clicks = []
    for i, click in enumerate(result["clicks"]):
        up, frame = click["up"], click["frame"]
        dispatch, down = result["dispatch"][2*i + 1], result["dispatch"][2*i]
        mutation = result["mutations"][i]
        number = frame["id"]
        points = {
            "up.received": guest(up["received_ns"]), "up.sent": guest(up["sent_ns"]),
            "sf.gesture": ups[i],
            "relay.begin": guest(up["relay"]["begin_ns"]),
            "relay.forwarded": guest(up["relay"]["forwarded_ns"]),
            **{f"dispatch.{k[:-3]}": dispatch[k] for k in
               ("received_ns", "authorized_ns", "created_ns", "injecting_ns", "finished_ns")},
            "app.before": mutation["before_ns"], "app.after": mutation["after_ns"],
            "app.draw": mutation["draw_ns"],
            "sf.queued": sf["queued"][number], "sf.sent": sf["sent"][number],
            "presenter.received": guest(frame["received_ns"]),
            "presenter.submit": guest(frame["submit_ns"]),
            "presenter.presented": guest(frame["presented_ns"]),
            "presenter.receipt": guest(frame["receipt_ns"]),
            "sf.receipt": sf["receipt"][number],
            "down.relay.forwarded": guest(click["down"]["relay"]["forwarded_ns"]),
            "down.dispatch.received": down["received_ns"], "down.dispatch.finished": down["finished_ns"],
        }
        path = [p for _, p, _ in STAGES] + [STAGES[-1][2]]
        # Microsecond guest clocks: tolerate 2 us of calibration rounding.
        disorder = [(a, b) for a, b in zip(path, path[1:]) if points[b] + 2000 < points[a]]
        clicks.append(dict(id=click["id"], frame=number, points=points, disorder=disorder))
    return dict(session=directory.name, clock=result["clock"], clicks=clicks,
                variant=dict(zip(("display_sync", "drawables"), map(int, variant[0]))) if variant else None)


def describe(values):
    ordered = sorted(values)
    q = statistics.quantiles(ordered, n=100, method="inclusive") if len(ordered) > 1 else ordered * 99
    quartiles = statistics.quantiles(ordered, n=4, method="inclusive") if len(ordered) > 1 else ordered * 3
    ms = lambda ns: round(ns / 1e6, 3)  # noqa: E731
    return dict(n=len(ordered), min=ms(ordered[0]), median=ms(statistics.median(ordered)),
                p95=ms(q[94]), p99=ms(q[98]), max=ms(ordered[-1]),
                iqr=ms(quartiles[2] - quartiles[0]), stdev=ms(statistics.pstdev(ordered)))


def table(sessions):
    clicks = [c for s in sessions for c in s["clicks"]]
    rows = {}
    for name, a, b in STAGES + SUMMARIES:
        # Older JSON evidence lacks the DOWN edge.
        if all(a in c["points"] and b in c["points"] for c in clicks):
            rows[name] = describe([c["points"][b] - c["points"][a] for c in clicks])
    return rows


def markdown(rows):
    lines = ["| Etapa | n | mín | mediana | p95 | p99 | máx | IQR |", "|---|---:|---:|---:|---:|---:|---:|---:|"]
    for name, r in rows.items():
        lines.append(f"| {name} | {r['n']} | {r['min']} | {r['median']} | {r['p95']} | {r['p99']} "
                     f"| {r['max']} | {r['iqr']} |")
    return "\n".join(lines)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="+", help="SESSION_DIR:RELAY_STDOUT")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    sessions = []
    for run in args.runs:
        directory, _, relay = run.partition(":")
        sessions.append(session(Path(directory), Path(relay)))
    rows = table(sessions)
    disorder = [(s["session"], c["id"], c["disorder"]) for s in sessions for c in s["clicks"] if c["disorder"]]
    print(markdown(rows))
    print(f"\nsessões={len(sessions)} cliques={rows['total']['n']} fora_de_ordem={len(disorder)}")
    for item in disorder:
        print("ordem", *item)
    if args.json:
        args.json.write_text(json.dumps(dict(sessions=sessions, stages=rows), indent=1) + "\n")
