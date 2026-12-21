"""Own historical ActivityProbe service queries, on the dedicated reference or LAB."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import secrets
import struct
import subprocess
import sys
import time

from probe_apk import ROOT, SDK, batch, suite_store
from parcel_read_reference import string16
from uimode_reference import parcel_tail
from appsearch_activity import PACKAGE, COMPONENT, EXPECTED, require

WORK = ROOT / "target/differential"
CLIENT = WORK / "aet169-services-own-client"
PINS = {name: digest for digest, name in map(str.split,
        (ROOT / "tests/fixtures/activity-probe-services/sha256.lock").read_text().splitlines())}
PIN = PINS["signed"]
INSTALLER_PIN = "9c0cfcf6ac736a097e678008a931e1162f04f2bb25dbc68c4e007a7b948d7ec9"
HERE = ROOT / "tests/differential"
sys.path.insert(0, str(HERE))
from m05_suite import BOUNDARY, CHECK, FLAGS, command, custody, prepare_args
from worker_inventory import group

QUERIES = (
    "notification|permission=-1|enabled=false|importance=0|absent=true|channels=0",
    "uimode|type=1|night=1|contrast=0.0|configuration=17",
    "search|absent=true",
    "power|save=false|locationMode=0",
    "text|defaultNoOp=false|selection=true|restored=true",
)


DENIAL_QUERIES = (
    "permissions|denied=true|appOp=3",
    "location|result=denied", "dropbox|result=denied", "usage|empty=true",
    "location|result=denied", "dropbox|result=denied", "usage|empty=true",
    "permissions-after|denied=true|appOp=3",
)


def report(text, pid, queries=QUERIES):
    require(not any(pattern.search(line.encode()) for line in text.splitlines() for _, pattern in batch.FATAL), "fatal app log")
    events = list(re.finditer(rf"^\S+ +\S+ +{pid} +\d+ I AetherActivityProbe *: (.*)$", text, re.M))
    rows = list(re.finditer(rf"^\S+ +\S+ +{pid} +\d+ I AetherServicesProbe *: (.*)$", text, re.M))
    errors = re.findall(rf"^\S+ +\S+ +{pid} +\d+ E AetherServicesProbe *: (.*)$", text, re.M)
    observations = tuple(row[1] for row in rows)
    require([row[1] for row in events] == EXPECTED, "own lifecycle differs")
    require(all(events[3].start() < row.start() < events[4].start() for row in rows), "query outside resumed Activity")
    if errors or observations != queries:
        print(f"PID {pid} observed {observations}, errors {errors}", flush=True)
        raise ValueError("SDK query contract differs from reference")
    print(f"PID {pid} · {len(queries)} SDK query observations verified", flush=True)
    return observations



def query_wire_contract():
    notification = "android.app.INotificationManager"
    ui = "android.app.IUiModeManager"
    search = "android.app.ISearchManager"
    power = "android.os.IPowerManager"
    pkg = string16(PACKAGE)
    zero = bytes(4)
    one = struct.pack("<i", 1)
    return {
        (notification, "20"): (pkg, zero * 2),
        (notification, "21"): (pkg, zero * 2),
        (notification, "43"): (pkg + zero + pkg + string16("aether.own.missing"), zero * 2),
        (notification, "48"): (pkg + pkg + zero, zero + one + zero),
        (ui, "27"): (b"", zero * 2),
        (ui, "5"): (b"", zero + one),
        (ui, "7"): (b"", zero + one),
        (search, "1"): (one + pkg + string16(PACKAGE + ".ProbeActivity"), zero * 2),
        (power, "20"): (b"", zero * 2),
        (power, "21"): (one, zero + one + zero * 4 + struct.pack("<f", 0.5)),
    }


def verify_query_wire(text):
    contract = query_wire_contract()
    requests, replies, seen, all_requests = {}, set(), [], set()
    for line in text.splitlines():
        if not line.startswith("binder-capture "):
            continue
        items = [part.split("=", 1) for part in line.split()[1:]]
        fields = dict(items)
        require(len(fields) == len(items), "duplicate capture field")
        key = fields["id"]
        if fields["dir"] == "request":
            require(key not in all_requests, "replayed capture request")
            all_requests.add(key)
            operation = fields["interface"], fields["code"]
            if operation not in contract:
                continue
            require(fields["sender"] == PACKAGE and fields["target"] == "system_server", "wrong query identity")
            require(key not in requests and fields["objects"] == "-", "ambiguous query request")
            tail, reply = contract[operation]
            require(parcel_tail(fields["hex"], operation[0]) == tail, "query arguments differ")
            requests[key] = reply
            seen.append(operation)
        elif key in requests:
            require(fields["dir"] == "reply" and key not in replies and fields["status"] == "0"
                    and fields["objects"] == "-" and bytes.fromhex(fields["hex"]) == requests[key],
                    "query reply differs")
            replies.add(key)
    require(seen == list(contract) and replies == requests.keys(), "incomplete or reordered query capture")
    return len(replies)

def reference(path, client=CLIENT, queries=QUERIES):
    path.mkdir(mode=0o700)

    def run(label, *argv):
        with (path / (label + ".stdout")).open("xb") as out, (path / (label + ".stderr")).open("xb") as err:
            result = subprocess.run(argv, cwd=ROOT, stdout=out, stderr=err, timeout=45)
        (path / (label + ".exit")).write_text(str(result.returncode) + "\n")
        result.check_returncode()
        return (path / (label + ".stdout")).read_text()

    ref = HERE / "reference.sh"
    run("reference", ref, "check")
    serial = run("serial", ref, "serial").strip()
    require(re.fullmatch(r"emulator-\d+", serial), "no dedicated reference")
    adb = (SDK / "platform-tools/adb", "-s", serial)
    if run("absent", *adb, "shell", "pm", "list", "packages", "-u", PACKAGE).strip():
        raise batch.Blocked("Activity Probe preexists on reference")
    require("Success" in run("install", *adb, "install", "--no-streaming", client / "activity-probe.apk").splitlines(), "fixture install failed")
    try:
        start = run("start", *adb, "shell", "am", "start", "-W", "-n", COMPONENT,
                    "-a", PACKAGE + ".RUN", "-d", "aether-probe://activity/open", "--es", "probe", "first")
        require("Status: ok" in start, "Activity start not accepted")
        pid = int(run("pid", *adb, "shell", "pidof", PACKAGE).strip())
        require(pid > 0, "invalid own process")
        for attempt in range(40):
            text = run(f"log-{attempt}", *adb, "logcat", "--pid=" + str(pid), "-d", "-v", "threadtime")
            if "destroy finishing=true" in text:
                report(text, pid, queries)
                break
            require(not any(pattern.search(line.encode()) for line in text.splitlines() for _, pattern in batch.FATAL), "fatal reference log")
            time.sleep(0.25)
        else:
            raise ValueError("missing Activity destruction")
    finally:
        require("Success" in run("uninstall", *adb, "uninstall", PACKAGE).splitlines(), "fixture removal failed")



def verify_interruption(case, queries):
    logs = case / "logs"
    events = [json.loads(line) for line in (logs / "activation.jsonl").read_text().splitlines()]
    names = [row["event"] for row in events]
    ordered = ("activity.destroy.observed", "user.login.committed", "session.shutdown.requested",
               "control.shutdown.interrupt.requested", "control.shutdown.interrupted", "session.stop.requested")
    require(all(names.count(name) == 1 for name in ordered) and "session.drain.completed" not in names,
            "interruption order or false drain completion")
    positions = [names.index(name) for name in ordered]
    require(positions == sorted(positions), "reordered interruption records")
    rows = [events[i] for i in positions]
    require([row["monotonic_ns"] for row in rows] == sorted(row["monotonic_ns"] for row in rows),
            "unordered interruption")
    workers = group(events)
    managed, = [worker for worker in workers.values() if worker["name"] == "managed"]
    require(all(row.get("pid") == managed["pid"] for row in rows[2:]) and rows[4].get("returncode") == -9,
            "wrong interrupted process")
    require(len(workers) == 42 and all(worker["samples"][-1]["event"].endswith(".already_exited.reaped")
                and (worker["samples"][-1].get("returncode") == -9) == (worker["name"] == "managed")
                for worker in workers.values()), "unexpected forced cleanup or process loss")
    require(Counter(worker["samples"][-1].get("returncode") for worker in workers.values())
            == {0: 25, 1: 5, -15: 11, -9: 1}, "unexpected shutdown control status counts")
    pid, = [worker["pid"] for worker in workers.values() if worker["name"] == "activity-probe"]
    report((logs / "activity-probe.stderr").read_text(), pid, queries)
    require("Writing app ops before shutdown..." in (logs / "managed.stderr").read_text()
            and (case / "stderr.log").read_text().splitlines()[-1]
            == "RuntimeError: shutdown interruption control is never a valid session",
            "missing own interruption witness or unexpected error")
    require(b"sys.powerctl\x00" not in (logs / "session/dev/__properties__/u:object_r:powerctl_prop:s0").read_bytes(),
            "power command published before interruption")
    require(not batch.fatal(case), "unexpected fatal interruption log")
    print(f"interrupted own SystemServer PID {managed['pid']}; no power command or drain success; 42 reaped", flush=True)


def verify_clean_shutdown(logs, events):
    ordered = ("user.login.committed", "session.shutdown.requested", "session.drain.completed", "session.stop.requested")
    names = [event["event"] for event in events]
    require(all(names.count(name) == 1 for name in ordered)
            and not any(name.startswith("control.shutdown.") for name in names), "missing clean shutdown")
    positions = [names.index(name) for name in ordered]
    require(positions == sorted(positions), "reordered clean shutdown records")
    samples = [events[i] for i in positions]
    require([sample["monotonic_ns"] for sample in samples] == sorted(sample["monotonic_ns"] for sample in samples),
            "clean shutdown order differs")
    require(len({sample["pid"] for sample in samples[1:]}) == 1, "shutdown process changed")
    area = (logs / "session/dev/__properties__/u:object_r:powerctl_prop:s0").read_bytes()
    property_name = b"sys.powerctl\x00"
    require(area.count(property_name) == 1, "missing unique power notice")
    offset = area.index(property_name) - 96
    require(offset >= 0, "invalid power property record")
    serial, = struct.unpack_from("<I", area, offset)
    length = serial >> 24
    require(serial & 1 == 0 and area[offset+4:offset+4+length] == b"shutdown,aether-session",
            "unexpected final power notice")
    print("original shutdown notice and verified drain completed", flush=True)

def hosted(path, store, query_capture=False, client=CLIENT, pin=PIN, queries=QUERIES, recovery=False, interrupt=False):
    path.mkdir(mode=0o700)
    require(not store.exists(), "fresh own fixture volume expected")
    provision = [sys.executable, HERE / "binder-domain.py", *(ROOT / "src/core/app/activity.args").read_text().split(),
                 "--logs", path / "provision/logs", "--keystore", "create", "--user-store", store,
                 "--window-manager-boundary", BOUNDARY, "--install-activity", client, pin]
    command(path / "provision", provision, FLAGS)
    initial = custody(store)
    secure = store / "data/system/users/0/settings_secure.xml"
    for n in range(3):
        previous = secure.read_bytes()
        case = path / f"prepare-{n}"
        command(case, prepare_args(case, store, client, pin), FLAGS)
        require(custody(store) == initial and not (case / "logs/activity-probe.stdout").exists(), "prepare identity or unexpected app launch")
        if previous == secure.read_bytes():
            break
    else:
        raise ValueError("unstable preparation")
    if recovery:
        require(custody(store) == initial, "own volume changed before recovery control")
        command(path / "recovery-stage", ["env", "AETHER_TEST_OWN_RECOVERY_LOT=" + path.parent.name,
                "cargo", "test", "--features", "counter-audit", "--lib", "stage_owned_restrictions_recovery",
                "--", "--ignored", "--nocapture"])
        require("own restrictions interrupted: backup only" in (path / "recovery-stage/stdout.log").read_text(),
                "missing interruption proof")
    case = path / "direct"
    capture = ["AETHER_TEST_BINDER_CAPTURE=android.ui.ISurfaceComposer:8"]
    if query_capture:
        capture = ["AETHER_TEST_BINDER_CAPTURE_ACTIVITY_ONLY=1",
                   "AETHER_TEST_BINDER_CAPTURE=android.app.INotificationManager:20,21,43,48;"
                   "android.app.IUiModeManager:1,5,7,27;android.app.ISearchManager:1;"
                   "android.os.IPowerManager:20,21;android.content.IContentProvider:21"]
    args = ["env", *capture,
            sys.executable, HERE / "binder-domain.py", *(ROOT / "src/core/app/activity.args").read_text().split(),
            "--logs", case / "logs", "--reopen-users", "--keystore", "reopen", "--user-store", store,
            "--window-manager-boundary", BOUNDARY, "--launch-mode", "direct", "--launch-activity", client, pin]
    if interrupt:
        interrupted = path / "interrupted"
        interrupted_args = ["env", "AETHER_TEST_OWN_SHUTDOWN_INTERRUPT=1", *args[1:]]
        interrupted_args[interrupted_args.index(case / "logs")] = interrupted / "logs"
        command(interrupted, interrupted_args, FLAGS + ("FIRST_USE",), expected=1)
        verify_interruption(interrupted, queries)
        require(custody(store) == initial, "interrupted fixture volume owner changed")
    command(case, args, FLAGS + ("FIRST_USE",))
    require(custody(store) == initial, "fixture volume owner changed")
    logs = case / "logs"
    CHECK(logs / "activation.jsonl", "normal", True, "direct")
    events = [json.loads(line) for line in (logs / "activation.jsonl").read_text().splitlines()]
    pid, = [e["pid"] for e in events if e["event"] == "worker.activity-probe.started"]
    report((logs / "activity-probe.stderr").read_text(), pid, queries)
    require(not batch.fatal(case), "fatal hosted case")
    if interrupt:
        verify_clean_shutdown(logs, events)
    if recovery:
        require("Need to read from backup package restrictions file" in (logs / "managed.stderr").read_text(),
                "original PackageManager did not report backup recovery")
        require(any(e["event"] == "user.login.committed" for e in events), "protected records not committed")
    if query_capture:
        print(f"{verify_query_wire((logs / 'authority.stderr').read_text())} own read-only wire pairs verified", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("reference", "hosted"))
    parser.add_argument("--shutdown-interrupt-control", action="store_true", help="interrupt a new own denials process and reopen its volume")
    parser.add_argument("--recovery-control", action="store_true", help="stage an interrupted write on a new own denials volume")
    parser.add_argument("--variant", choices=("services", "denials"), default="services")
    parser.add_argument("--query-capture", action="store_true", help="capture only the own historical Activity SDK queries")
    args = parser.parse_args()
    if args.query_capture and (args.mode != "hosted" or args.variant != "services"):
        parser.error("query capture requires the own hosted services variant")
    if (args.recovery_control or args.shutdown_interrupt_control) and (args.mode != "hosted" or args.variant != "denials"):
        parser.error("control requires a new own hosted denials volume")
    if args.recovery_control and args.shutdown_interrupt_control:
        parser.error("select one own control per volume")
    client = WORK / f"aet169-{args.variant}-own-client"
    pins = dict((name, digest) for digest, name in map(str.split,
                (ROOT / f"tests/fixtures/activity-probe-{args.variant}/sha256.lock").read_text().splitlines()))
    pin, queries = pins["signed"], QUERIES if args.variant == "services" else DENIAL_QUERIES
    require(hashlib.sha256((client / "activity-probe.apk").read_bytes()).hexdigest() == pin, "signed fixture differs")
    if args.mode == "hosted":
        require(hashlib.sha256((client / "classes.dex").read_bytes()).hexdigest() == INSTALLER_PIN, "installer client differs")
    directory = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    kind = "denials-recovery" if args.recovery_control else ("denials-interrupt" if args.shutdown_interrupt_control else args.variant)
    store = WORK / (f"aet169-{kind}-volume-" + directory.name)
    def collect(path):
        label = "denials recovery control" if args.recovery_control else ("denials shutdown interruption control" if args.shutdown_interrupt_control else f"{args.variant} queries")
        (path.parent / ".keep").write_text(f"AET-169 own ActivityProbe SDK {label}\n")
        if args.mode == "reference":
            reference(path, client, queries)
        else:
            hosted(path, store, args.query_capture, client, pin, queries, args.recovery_control, args.shutdown_interrupt_control)
    case = batch.Case("denials-recovery-hosted" if args.recovery_control else ("denials-interrupt-hosted" if args.shutdown_interrupt_control else f"{args.variant}-activity-{args.mode}"), "AET-157" if args.shutdown_interrupt_control else "AET-169", "Own historical ActivityProbe SDK queries", collect)
    sys.exit(batch.run([[case]], directory, workers=1))
