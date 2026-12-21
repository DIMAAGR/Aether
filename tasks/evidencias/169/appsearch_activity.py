"""Isolated own ActivityProbe AppSearch consumer, reference or hosted LAB."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import secrets
import subprocess
import sys
import time

from probe_apk import ROOT, SDK, batch, suite_store

WORK = ROOT / "target/differential"
CLIENT = WORK / "aet169-appsearch-own-client"
PIN = "c681fb48531e711a8b281bf2c74c00f224b64b5c78d4c5ba5d52b013344aa14c"
PACKAGE = "dev.aether.activityprobe"
COMPONENT = PACKAGE + "/.ProbeActivity"
HERE = ROOT / "tests/differential"
sys.path.insert(0, str(HERE))
from m05_suite import BOUNDARY, CHECK, FLAGS, command, custody, prepare_args

EXPECTED = (ROOT / "tests/fixtures/activity-probe/events.expected").read_text().splitlines()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def report(text, pid, phase):
    for _, pattern in batch.FATAL:
        require(not pattern.search(text.encode()), "fatal app log")
    events = list(re.finditer(rf"^\S+ +\S+ +{pid} +\d+ I AetherActivityProbe *: (.*)$", text, re.M))
    result = list(re.finditer(rf"^\S+ +\S+ +{pid} +\d+ I AetherAppSearchProbe *: (.*)$", text, re.M))
    failures = re.findall(rf"^\S+ +\S+ +{pid} +\d+ E AetherAppSearchProbe *: (.*)$", text, re.M)
    expected = (f"phase={phase} schema=1 documents={int(phase < 2)} hits={int(phase < 2)}"
                f" usage={int(phase == 0)} removed={int(phase == 1)}")
    require(not failures and [m[1] for m in events] == EXPECTED and [m[1] for m in result] == [expected],
            f"phase {phase} lifecycle or AppSearch result differs (pid {pid})")
    require(events[3].start() < result[0].start() < events[4].start(), "AppSearch result outside resumed Activity")


def reference(path):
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
    require("Success" in run("install", *adb, "install", "--no-streaming", CLIENT / "activity-probe.apk").splitlines(),
            "fixture install failed")
    try:
        pids = set()
        for phase in range(3):
            run(f"stop-{phase}", *adb, "shell", "am", "force-stop", PACKAGE)
            start = run(f"start-{phase}", *adb, "shell", "am", "start", "-W", "-n", COMPONENT,
                        "-a", PACKAGE + ".RUN", "-d", "aether-probe://activity/open", "--es", "probe", "first")
            require("Status: ok" in start, "Activity start not accepted")
            pid = int(run(f"pid-{phase}", *adb, "shell", "pidof", PACKAGE).strip())
            require(pid not in pids and pid > 0, "Activity did not reopen in a new process")
            pids.add(pid)
            for attempt in range(20):
                text = run(f"log-{phase}-{attempt}", *adb, "logcat", "--pid=" + str(pid), "-d", "-v", "threadtime")
                if "destroy finishing=true" in text:
                    report(text, pid, phase)
                    break
                if any(pattern.search(text.encode()) for _, pattern in batch.FATAL):
                    raise ValueError("fatal reference app log")
                time.sleep(0.25)
            else:
                raise ValueError("missing Activity destruction")
    finally:
        require("Success" in run("uninstall", *adb, "uninstall", PACKAGE).splitlines(), "fixture removal failed")
    (path.parent / ".keep").write_text("AET-169 own ActivityProbe AppSearch reference\n")


def hosted(path, store):
    path.mkdir(mode=0o700)
    require(not store.exists(), "fresh variant volume expected")
    (path.parent / ".keep").write_text("AET-169 AppSearch hosted own fixture volume and phases\n")
    provision = [sys.executable, HERE / "binder-domain.py", *(ROOT / "src/core/app/activity.args").read_text().split(),
                 "--logs", path / "provision/logs", "--keystore", "create", "--user-store", store,
                 "--window-manager-boundary", BOUNDARY,
                 "--install-activity", CLIENT, PIN]
    command(path / "provision", provision, FLAGS)
    initial = custody(store)
    secure = store / "data/system/users/0/settings_secure.xml"
    for n in range(3):
        previous = secure.read_bytes()
        setup = path / f"prepare-{n}"
        command(setup, prepare_args(setup, store, CLIENT, PIN), FLAGS)
        require(custody(store) == initial and not (setup / "logs/activity-probe.stdout").exists(),
                "prepare identity or unexpected app launch")
        if previous == secure.read_bytes():
            break
    else:
        raise ValueError("unstable preparation")
    pids = set()
    for phase in range(3):
        case = path / f"phase-{phase}"
        args = ["env", "AETHER_TEST_BINDER_CAPTURE=android.ui.ISurfaceComposer:8",
                sys.executable, HERE / "binder-domain.py", *(ROOT / "src/core/app/activity.args").read_text().split(),
                "--logs", case / "logs", "--reopen-users", "--keystore", "reopen", "--user-store", store,
                "--window-manager-boundary", BOUNDARY, "--launch-mode", "direct", "--launch-activity", CLIENT, PIN]
        command(case, args, FLAGS)
        require(custody(store) == initial, "fixture volume owner changed")
        logs = case / "logs"
        CHECK(logs / "activation.jsonl", "normal", True, "direct")
        events = [json.loads(line) for line in (logs / "activation.jsonl").read_text().splitlines()]
        pids_here = [e["pid"] for e in events if e["event"] == "worker.activity-probe.started"]
        require(len(pids_here) == 1 and pids_here[0] not in pids, "app incarnation differs")
        pid = pids_here[0]
        pids.add(pid)
        report((logs / "activity-probe.stderr").read_text(), pid, phase)
        require(not batch.fatal(case), "fatal hosted case")
        print(f"phase {phase} pid={pid} verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("reference", "hosted"))
    args = parser.parse_args()
    require(hashlib.sha256((CLIENT / "activity-probe.apk").read_bytes()).hexdigest() == PIN, "signed fixture differs")
    directory = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    store = WORK / ("aet169-appsearch-volume-" + directory.name)
    action = reference if args.mode == "reference" else lambda path: hosted(path, store)
    case = batch.Case("appsearch-activity-" + args.mode, "AET-169", "Own ActivityProbe AppSearch reopen", action)
    sys.exit(batch.run([[case]], directory, workers=1))
