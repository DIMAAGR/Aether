"""Check supervision evidence independently of the Android service verdict."""
import argparse
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
report = runpy.run_path(str(HERE / "activation-report.py"))["report"]


def check(trace, case):
    lines = trace.read_text().splitlines()
    rows = list(report(lines))
    samples = [json.loads(line) for line in lines]
    names = [s["event"] for s in samples]

    def once(event):
        if names.count(event) != 1:
            raise ValueError(f"expected one {event}")
        return samples[names.index(event)]

    spawned = once("activity.spawn")
    app_pid = spawned["pid"]
    transitions = [spawned]
    events = [s for s in samples if s["event"].startswith("activity.")
              and s["event"].endswith(".observed")]
    controls = [name for name in names if name.startswith("control.")]
    if case == "normal":
        expected = (HERE.parent / "fixtures/activity-probe/events.expected").read_text().splitlines()
        if controls or [s["event"] for s in events] != [
                f"activity.{line.split()[0]}.observed" for line in expected]:
            raise ValueError("missing, reordered or mixed lifecycle")
        transitions.extend(events)
    else:
        if events or controls != [f"control.{case}.started", f"control.{case}.observed"]:
            raise ValueError("missing or mixed negative control")
        start, end = map(once, controls)
        if case == "partial" and end.get("returncode") != -15:
            raise ValueError("missing application termination")
        if case == "timeout" and (end["monotonic_ns"] - start["monotonic_ns"] < 1_000_000
                                  or "returncode" in end):
            raise ValueError("premature deadline or early exit")
        transitions.extend([start, end])
    if any(s["pid"] != app_pid for s in transitions):
        raise ValueError("application PID changed")
    transitions.extend(map(once, ("session.stop.requested", "session.ui.released",
                                  "session.readiness.withdrawn")))
    if any(a["monotonic_ns"] > b["monotonic_ns"] for a, b in zip(transitions, transitions[1:])):
        raise ValueError("out of order session")
    if any(r["cleanup"] != "already_exited" or r["status"] in (None, -9) for r in rows):
        raise ValueError("forced cleanup or missing exit")
    by_role = {r["worker"]: r for r in rows}
    if len(by_role) != len(rows) or by_role["activity-probe"]["pid"] != app_pid:
        raise ValueError("duplicate role or unexpected application")
    stopped = {"activity-probe", "android-ui", "graphics-allocator", "managed", "provider",
               "manager", "keystore", "gatekeeper", "netd", "vold", "audio", "lmkd", "installd", "health"}
    denied = {"installd-intruder", "vold-intruder", "netd-intruder", "health-intruder", "audio-intruder"}
    observers = {f"{name}-revoked" for name in ("installd", "vold", "netd", "health", "gatekeeper", "audio")}
    required = stopped | denied | observers | {"authority", "reader", "artd-1", "artd-2", "angle-display"}
    if not required <= by_role.keys():
        raise ValueError(f"missing workers {required - by_role.keys()}")
    for name, row in by_role.items():
        if row["status"] != (-15 if name in stopped else int(name in denied)):
            raise ValueError(f"unexpected status for {name}")
    print(f"{case} pid={app_pid} reaped={len(rows)} sigterm={len(stopped)} sigkill=0 "
          f"denials={len(denied)} revocation_checks={len(observers)} readiness=false")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=["normal", "partial", "timeout"])
    parser.add_argument("trace", type=Path)
    args = parser.parse_args()
    check(args.trace, args.case)
