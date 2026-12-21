"""Observe job declaration and scheduling on the dedicated Android reference."""
import re
import secrets
import subprocess
import sys

from probe_apk import ROOT, SDK, batch, suite_store
from donos_g11 import ABSENT_EXCEPTION, SERVER

CONTROL = "android/com.android.server.pm.BackgroundDexOptJobService"
MAINTENANCE = "android/com.android.server.appsearch.AppSearchMaintenanceService"


def validate(control, maintenance, job_code, job_state, logs):
    if control.strip() != CONTROL or maintenance.strip() != "No services found":
        raise ValueError("reference component declarations changed")
    if job_code != 23 or job_state.strip() != "unknown(1000/jid461234957)":
        raise ValueError("reference job state changed")
    lines = [SERVER.fullmatch(line) for line in logs.splitlines()]
    matching = [(marker, cause) for marker, cause in zip(lines, lines[1:])
                if marker and cause and (marker[3], marker[4]) == ("E", "AppSearchManagerService")
                and marker[5] == "Unable to schedule fully persist job for 0"
                and cause[5] == ABSENT_EXCEPTION and marker.groups()[:4] == cause.groups()[:4]]
    if not matching:
        raise ValueError("missing matching reference maintenance failure")
    return len(matching)


def collect(path):
    path.mkdir(mode=0o700)
    (path.parent / ".keep").write_text("AET-169 reference AppSearch maintenance declaration\n")

    def run(label, *argv):
        with (path / (label + ".stdout")).open("xb") as out, (path / (label + ".stderr")).open("xb") as err:
            result = subprocess.run(argv, cwd=ROOT, stdout=out, stderr=err, timeout=40)
        (path / (label + ".exit")).write_text(f"{result.returncode}\n")
        return result.returncode, (path / (label + ".stdout")).read_text()

    ref = ROOT / "tests/differential/reference.sh"
    code, _ = run("reference", ref, "check")
    if code != 0:
        raise batch.Blocked("reference check failed")
    code, serial = run("serial", ref, "serial")
    serial = serial.strip()
    if code or not re.fullmatch(r"emulator-\d+", serial):
        raise batch.Blocked("no dedicated Android reference")
    adb = SDK / "platform-tools/adb", "-s", serial
    def query(label, component):
        code, output = run(label, *adb, "shell", "cmd", "package", "query-services", "--components", "-n", component)
        if code or not output.strip():
            raise ValueError(f"no valid component query for {label}")
        return output

    positive = query("control", CONTROL)
    observed = query("maintenance", MAINTENANCE)
    code, state = run("job-state", *adb, "shell", "cmd", "jobscheduler", "get-job-state", "-u", "0", "android", "461234957")
    print(f"job state exit={code} {state.strip()}")
    log_code, logs = run("appsearch-log", *adb, "logcat", "-d", "-v", "threadtime", "-s", "AppSearchManagerService:E")
    if log_code:
        raise ValueError("reference log collection failed")
    print(f"maintenance absent, matching errors={validate(positive, observed, code, state, logs)}")


if __name__ == "__main__":
    lot = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    sys.exit(batch.run([[batch.Case("appsearch-maintenance", "AET-169", "Reference job declaration and state", collect)]], lot, workers=1))
