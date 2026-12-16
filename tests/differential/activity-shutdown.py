"""Check supervision evidence independently of the Android service verdict."""
import argparse
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
report = runpy.run_path(str(HERE / "activation-report.py"))["report"]


def check(trace, case, app_only=False, home="original"):
    lines = trace.read_text().splitlines()
    rows = list(report(lines))
    samples = [json.loads(line) for line in lines]
    names = [s["event"] for s in samples]

    def once(event):
        if names.count(event) != 1:
            raise ValueError(f"expected one {event}")
        return samples[names.index(event)]

    if home == "direct":
        if not app_only or any(n.startswith(("home.", "allocator.")) for n in names):
            raise ValueError("unexpected HOME or allocator in direct mode")
    elif "direct.request" in names:
        raise ValueError("direct request in HOME mode")
    if case != "restore" and "storage.reset.restored" in names:
        raise ValueError("unrequested storage replay")
    if case in ("reset", "restore"):
        if not app_only or home != "direct":
            raise ValueError("late reset outside protected launch")
        order = [once(event)["monotonic_ns"] for event in
                 ("zygote.boot_completed", "storage.admitted", "activity.authorized",
                  "activity.destroy.observed", "user.login.committed", "storage.reset.requested",
                  "storage.revoked", "storage.reset.reaped", "session.stop.requested")]
        if case == "restore":
            order.insert(-1, once("storage.reset.restored")["monotonic_ns"])
        retired = once("storage.reset.reaped")
        if (order != sorted(order) or retired.get("returncode") != -15
                or retired.get("pid") != once("activity.spawn")["pid"]):
            raise ValueError("missing storage reset revocation")
    elif "storage.reset.requested" in names or "storage.reset.reaped" in names:
        raise ValueError("late reset is not a valid application session")
    elif "storage.admitted" in names or "storage.revoked" in names:
        order = [once(event)["monotonic_ns"] for event in
                 ("zygote.boot_completed", "storage.admitted", "activity.authorized",
                  "session.stop.requested", "storage.revoked", "session.ui.released")]
        if order != sorted(order):
            raise ValueError("protected storage lifetime differs from session")
    if app_only != ("session.app_only" in names):
        raise ValueError("requested profile differs from recorded profile")
    if case == "transient":
        if not app_only or home != "transient" or any(n.startswith(
                ("activity.", "allocator.", "zygote.", "user.login.")) for n in names):
            raise ValueError("unexpected unlock or application during transient control")
        app_pid = None
        transitions = list(map(once, ("launch.prepare", "shell.spawn", "home.authorized",
                                      "home.spawn", "shell.wait.end", "control.transient.observed")))
    elif case == "locked":
        if home != "original" or not app_only or any(n.startswith(("activity.", "home.", "allocator.", "zygote.", "user.login."))
                               or (n.startswith("control.") and n != "control.locked.observed")
                               for n in names):
            raise ValueError("unexpected UI activation during locked control")
        app_pid = None
        transitions = list(map(once, ("launch.prepare", "shell.spawn", "shell.wait.end", "control.locked.observed")))
    else:
        spawned = once("activity.spawn")
        app_pid = spawned["pid"]
        transitions = [spawned]
        events = [s for s in samples if s["event"].startswith("activity.")
                  and s["event"].endswith(".observed")]
        controls = [name for name in names if name.startswith("control.")]
        if case in ("normal", "reset", "restore"):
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
        if app_only:
            transitions.append(once("user.login.committed"))
            sequence = ["launch.prepare", "shell.spawn"]
            if home == "direct":
                sequence.append("direct.request")
            else:
                sequence.append("home.authorized")
                if home != "transient":
                    sequence.extend(["worker.graphics-allocator.started", "allocator.ready"])
                sequence.append("home.spawn")
            transitions[:0] = map(once, sequence + ["zygote.boot_completed", "activity.authorized"])
    transitions.extend(map(once, ("session.stop.requested", "session.ui.released",
                                  "session.readiness.withdrawn")))
    if app_only:
        transitions.insert(-1, once("session.app_only"))
    if any(a["monotonic_ns"] > b["monotonic_ns"] for a, b in zip(transitions, transitions[1:])):
        raise ValueError("out of order session")
    if any(r["cleanup"] != "already_exited" or r["status"] in (None, -9) for r in rows):
        raise ValueError("forced cleanup or missing exit")
    by_role = {r["worker"]: r for r in rows}
    if len(by_role) != len(rows) or by_role.get("activity-probe", {}).get("pid") != app_pid:
        raise ValueError("duplicate role or unexpected application")
    stopped = {"activity-probe", "android-ui", "graphics-allocator", "managed", "provider",
               "manager", "keystore", "gatekeeper", "netd", "vold", "audio", "lmkd", "installd", "health"}
    if case == "restore":
        stopped.add("storaged")
    denied = {"installd-intruder", "vold-intruder", "netd-intruder", "health-intruder", "audio-intruder"}
    observers = {f"{name}-revoked" for name in ("installd", "vold", "netd", "health", "gatekeeper", "audio")}
    ui = {"activity-probe", "android-ui", "graphics-allocator"}
    if case == "locked":
        stopped -= ui
    if home == "direct":
        stopped -= {"android-ui", "graphics-allocator"}
    elif home != "original":
        stopped.remove("android-ui")
        stopped.add("home-probe")
    if home == "transient":
        stopped.remove("graphics-allocator")
    if case == "transient":
        stopped.remove("activity-probe")
    required = stopped | denied | observers | {
        "authority", "reader", "installer", "properties-observe", "properties-first",
        "properties-second", "installd-hidden", "installd-active", "vold-hidden", "vold-supports",
        "vold-monitor", "netd-hidden", "netd-active", "health-hidden", "health-active",
        "audio-active", "gatekeeper-shell", "gatekeeper-active"}
    if home in ("window", "transient"):
        required.add("home-angle")
    if case not in ("locked", "transient"):
        required.add("angle-display")
    if not app_only:
        required.update(("maintenance-0", "maintenance-1", "maintenance-restart", "artd-1", "artd-2"))
    if required != by_role.keys():
        raise ValueError(f"worker mismatch {required ^ by_role.keys()}")
    for name, row in by_role.items():
        if row["status"] != (-15 if name in stopped else int(name in denied)):
            raise ValueError(f"unexpected status for {name}")
    print(f"{case} pid={app_pid} reaped={len(rows)} sigterm={len(stopped)} sigkill=0 "
          f"denials={len(denied)} revocation_checks={len(observers)} readiness=false")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=["normal", "reset", "restore", "partial", "timeout", "locked", "transient"])
    parser.add_argument("trace", type=Path)
    parser.add_argument("--app-only", action="store_true")
    parser.add_argument("--home", choices=["original", "transient", "window", "direct"], default="original")
    args = parser.parse_args()
    check(args.trace, args.case, args.app_only, args.home)
