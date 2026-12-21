"""Read-only identity and service resolution of the reference connectivity modules."""
import re
import secrets
import subprocess
import sys

from probe_apk import ROOT, SDK, batch, suite_store

PACKAGES = {"com.google.android.networkstack", "com.google.android.networkstack.tethering"}
PROCESS = "com.android.networkstack.process"
SERVICES = {
    "android.net.INetworkStackConnector": "com.google.android.networkstack/com.android.server.NetworkStackService",
    "android.net.ITetheringConnector": "com.google.android.networkstack.tethering/com.android.networkstack.tethering.TetheringService",
}


def collect(path):
    path.mkdir(mode=0o700)
    (path.parent / ".keep").write_text("AET-169 reference connectivity module identity\n")

    def run(label, *argv):
        with (path / (label + ".stdout")).open("xb") as out, (path / (label + ".stderr")).open("xb") as err:
            result = subprocess.run(argv, cwd=ROOT, stdout=out, stderr=err, timeout=40)
        (path / (label + ".exit")).write_text(f"{result.returncode}\n")
        if result.returncode:
            raise ValueError(f"reference query failed: {label}")
        return (path / (label + ".stdout")).read_text().strip()

    ref = ROOT / "tests/differential/reference.sh"
    run("reference", ref, "check")
    serial = run("serial", ref, "serial")
    if not re.fullmatch(r"emulator-\d+", serial):
        raise batch.Blocked("no dedicated Android reference")
    adb = SDK / "platform-tools/adb", "-s", serial
    output = run("uid-group", *adb, "shell", "cmd", "package", "list", "packages", "-U", "--uid", "1073")
    packages = set()
    for line in output.splitlines():
        match = re.fullmatch(r"package:([\w.]+) uid:1073", line)
        if not match or match[1] in packages:
            raise ValueError("unknown or duplicate network stack UID member")
        packages.add(match[1])
    if not PACKAGES <= packages:
        raise ValueError("reference network stack group changed")
    print("UID 1073 members", sorted(packages))
    for index, (action, component) in enumerate(SERVICES.items()):
        result = run(f"resolve-{index}", *adb, "shell", "cmd", "package", "query-services", "--components", "-a", action)
        if result != component:
            raise ValueError(f"reference service differs: {action}")
        print(action, component)
    pid = run("pid", *adb, "shell", "pidof", PROCESS)
    if not re.fullmatch(r"[1-9][0-9]*", pid):
        raise ValueError("reference network stack process not unique")
    process = run("process", *adb, "shell", "ps", "-p", pid, "-o", "PID,UID,NAME,LABEL")
    rows = process.splitlines()
    if len(rows) != 2:
        raise ValueError("unexpected process observation")
    fields = rows[1].split()
    if len(fields) != 4 or fields[0] != pid or fields[1] not in ("1073", "network_stack") or fields[2:] != [PROCESS, "u:r:network_stack:s0"]:
        raise ValueError("reference process identity differs")
    if run("same-pid", *adb, "shell", "pidof", PROCESS) != pid:
        raise ValueError("reference process changed during observation")
    print("reference process", pid, fields[1], fields[3])


if __name__ == "__main__":
    lot = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    sys.exit(batch.run([[batch.Case("network-identity", "AET-169", "Reference connectivity module identity", collect)]], lot, workers=1))
