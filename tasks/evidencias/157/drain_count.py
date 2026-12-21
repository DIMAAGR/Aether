"""AET-157 E4, directed warm reopen of an explicitly owned R6b volume."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import secrets
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tasks/evidencias/169"))
from services_activity import (BOUNDARY, CHECK, DENIAL_QUERIES, FLAGS, HERE, INSTALLER_PIN, WORK,
                               batch, command, custody, group, report, require,
                               suite_store, verify_clean_shutdown)
from binder_count import read
import denials_wire
from retry_audit import entropy_mixer
sys.path.insert(0, str(ROOT / "tasks/evidencias/156"))
import jni_inventory

sys.path.insert(0, str(ROOT / "tools"))
from android_session.session import verify_drained

SOURCE = WORK / "suites/aet-169/20261221-090948-abc82c2103"
STORE = WORK / "aet169-denials-interrupt-volume-20261221-090615-e8cb76405d"
CLIENT = WORK / "aet169-denials-own-client"
PIN = "0c4a65d140cf2585a36caca3b09bae9f7140320bf35dec71a66a4814cbb0c9a0"
APP = "dev.aether.activityprobe"
SYSTEM = "system_server"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify(path):
    logs = path / "logs"
    CHECK(logs / "activation.jsonl", "normal", True, "direct")
    events = [json.loads(line) for line in (logs / "activation.jsonl").read_text().splitlines()]
    pid, = [e["pid"] for e in events if e["event"] == "worker.activity-probe.started"]
    report((logs / "activity-probe.stderr").read_text(), pid, DENIAL_QUERIES)
    verify_clean_shutdown(logs, events)
    require(not batch.fatal(path), "fatal log during positive drain")
    workers = group(events)
    require(len(workers) == 42 and all(w["samples"][-1]["event"].endswith(".already_exited.reaped")
                                    for w in workers.values()), "incomplete worker inventory")
    statuses = Counter(w["samples"][-1].get("returncode") for w in workers.values())
    require(statuses == {0: 25, 1: 5, -15: 12}, "unexpected cleanup status")
    authority, = [w for w in workers.values() if w["name"] == "authority"]
    require(authority["samples"][-1]["returncode"] == 0, "authority failed")
    system = logs / "session/data/system"
    require(system.is_dir() and not system.is_symlink(), "missing collected system state")
    verify_drained(system)
    calls, absent = read(logs)
    pairs = Counter()
    for (sender, target, interface, _code, _oneway), n in calls.items():
        pairs[sender, target] += n
    callbacks = sum(n for (sender, target, interface, _code, _oneway), n in calls.items()
                    if (sender, target, interface) == (SYSTEM, APP, "android.app.IApplicationThread"))
    require(pairs[APP, SYSTEM] > 0 and pairs[SYSTEM, APP] > 0 and callbacks > 0, "missing app Binder activity")
    summary = dict(pid=pid, workers=len(workers), statuses=statuses, keys=len(calls),
                   calls=sum(calls.values()), absent_keys=len(absent), absent=sum(absent.values()),
                   app_to_system=pairs[APP, SYSTEM], system_to_app=pairs[SYSTEM, APP],
                   application_thread_callbacks=callbacks)
    print(json.dumps(summary, sort_keys=True), flush=True)
    return summary


CASES = {
    "drain-count": ("AET-157", "Own warm SDK state and complete Binder count"),
    "denials-wire": ("AET-169", "Own R6b denied read-only Parcel pairs"),
    "appops-wire": ("AET-169", "Own R6b default AppOps and denial Parcel pairs"),
    "jni-inventory": ("AET-156", "Own historical ART JNI registration attempts"),
    "jni-startreg": ("AET-156", "Own canonical JNI registration reduction"),
}


def collect(path, mode="drain-count"):
    component, contract = CASES[mode]
    (path.parent / ".keep").write_text(f"{component} {contract}\n")
    capture = mode in ("denials-wire", "appops-wire")
    appops = mode == "appops-wire"
    jni = mode in ("jni-inventory", "jni-startreg")

    source = json.loads((SOURCE / "results.jsonl").read_text())
    require(source["status"] == "APPROVED" and source["name"] == "interrupt-reopen", "missing own positive source")
    require((SOURCE / ".keep").is_file() and STORE.is_dir() and not STORE.is_symlink(), "missing owned warm fixture")
    require(digest(CLIENT / "activity-probe.apk") == PIN
            and digest(CLIENT / "classes.dex") == INSTALLER_PIN, "owned fixture pin mismatch")
    initial = custody(STORE)
    head = digest(STORE / "anchor/head")
    args = [sys.executable, HERE / "binder-domain.py", *(ROOT / "src/core/app/activity.args").read_text().split(),
            "--logs", path / "logs", "--reopen-users", "--keystore", "reopen", "--user-store", STORE,
            "--window-manager-boundary", BOUNDARY,
            "--launch-mode", "direct", "--launch-activity", CLIENT, PIN]
    if capture:
        spec = denials_wire.CAPTURE_APPOPS if appops else denials_wire.CAPTURE
        args = ["env", "AETHER_TEST_BINDER_CAPTURE_ACTIVITY_ONLY=1",
                "AETHER_TEST_BINDER_CAPTURE=" + spec, *args]
    if jni:
        args = ["env", "AETHER_TEST_OWN_JNI_INVENTORY=1", *args]
    command(path, args, FLAGS + ("FIRST_USE", "BINDER_COUNT"))
    require(custody(STORE) == initial, "volume custody changed")
    (path / "recovery-input.json").write_text(json.dumps(dict(source=SOURCE.name, custody_equal=True,
          input_head_sha256=head, output_head_sha256=digest(STORE / "anchor/head")), indent=2) + "\n")
    summary = verify(path)
    if appops:
        own_rows = [row.split() for row in (path / "logs/session/data/system/packages.list").read_text().splitlines()
                    if row.startswith(APP + " ")]
        require(len(own_rows) == 1 and own_rows[0][1] == str(denials_wire.OWN_UID),
                "own package UID differs from captured contract")
    if capture:
        summary["denial_wire_pairs"] = denials_wire.verify((path / "logs/authority.stderr").read_text(), appops)
    if jni:
        summary["jni_inventory"] = jni_inventory.collect(path / "logs", path / "jni-inventory.json")
        print(json.dumps(summary["jni_inventory"], sort_keys=True), flush=True)
        if mode == "jni-startreg":
            previous = WORK / "suites/aet-169/20261221-094927-8e4e2faa11/jni-inventory"
            approval = json.loads((previous.parent / "results.jsonl").read_text())
            require(approval["name"] == "jni-inventory" and approval["status"] == "APPROVED"
                    and (previous.parent / ".keep").is_file(), "missing approved JNI baseline")
            baseline = json.loads((previous / "jni-inventory.json").read_text())
            candidate = json.loads((path / "jni-inventory.json").read_text())
            summary["jni_startreg_comparison"] = jni_inventory.compare(baseline, candidate)
            print(json.dumps(summary["jni_startreg_comparison"], sort_keys=True), flush=True)
            logs = path / "logs"
            events = [json.loads(line) for line in (logs / "activation.jsonl").read_text().splitlines()]
            managed, = [row["pid"] for row in events if row["event"] == "worker.managed.started"]
            summary["jni_launcher_order"] = jni_inventory.verify_launcher_order(
                (logs / "managed.stderr").read_text(), managed, candidate["managed"])
            print(json.dumps(summary["jni_launcher_order"], sort_keys=True), flush=True)
            summary["jni_debug_memory"] = jni_inventory.verify_debug_memory(
                (logs / "managed.stdout").read_text(), managed)
            print(json.dumps(summary["jni_debug_memory"], sort_keys=True), flush=True)
            debug_previous = WORK / "suites/aet-169/20261221-103901-20057fefd4/jni-startreg"
            debug_approval = json.loads((debug_previous.parent / "results.jsonl").read_text())
            require(debug_approval["name"] == "jni-startreg" and debug_approval["status"] == "APPROVED"
                    and (debug_previous.parent / ".keep").is_file(), "missing own approved Debug baseline")
            debug_before = json.loads((debug_previous / "summary.json").read_text())["jni_debug_memory"]
            summary["jni_debug_comparison"] = jni_inventory.compare_debug_memory(debug_before, summary["jni_debug_memory"])
            print(json.dumps(summary["jni_debug_comparison"], sort_keys=True), flush=True)
            summary["entropy_device"] = entropy_mixer((logs / "managed.stderr").read_text(), managed)
            print(json.dumps(summary["entropy_device"], sort_keys=True), flush=True)
    (path / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    capture_options = parser.add_mutually_exclusive_group()
    capture_options.add_argument("--denial-wire", dest="mode", action="store_const", const="denials-wire",
                                 help="capture only the three own R6b queries")
    capture_options.add_argument("--appops-wire", dest="mode", action="store_const", const="appops-wire",
                                 help="include both own AppOps checks")
    capture_options.add_argument("--jni-inventory", dest="mode", action="store_const", const="jni-inventory",
                                 help="observe own historical ART JNI registration attempts")
    capture_options.add_argument("--jni-startreg-control", dest="mode", action="store_const", const="jni-startreg",
                                 help="compare canonical registration reduction with the owned pre-change lot")
    parser.set_defaults(mode="drain-count")
    mode = parser.parse_args().mode
    directory = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    component, contract = CASES[mode]
    case = batch.Case(mode, component, contract, lambda path: collect(path, mode))
    sys.exit(batch.run([[case]], directory, workers=1))
