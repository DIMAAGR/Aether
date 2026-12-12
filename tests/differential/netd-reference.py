"""Compare shell visibility with an enforcing AVD and check private listener lifetime."""
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys

HERE = Path(__file__).resolve().parent
LOGS = Path(sys.argv[1])
SDK = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
subprocess.run([HERE / "reference.sh", "check"], check=True)
serial = subprocess.check_output([HERE / "reference.sh", "serial"], text=True).strip()


def shell(*args):
    return subprocess.check_output([SDK / "platform-tools/adb", "-s", serial, "shell", *args],
                                   text=True).strip()


if shell("getenforce") != "Enforcing" or shell("getprop", "init.svc.netd") != "running":
    raise RuntimeError("expected enforcing reference running netd")
if shell("service", "check", "netd") != "Service netd: not found":
    raise RuntimeError("unexpected shell visibility")
if shell("service", "check", "network_management") != "Service network_management: found":
    raise RuntimeError("missing reference network_management")
for phase, expected in (("hidden", "false"), ("active", "true"), ("revoked", "false")):
    if (LOGS / f"netd-{phase}.stdout").read_text().strip() != f"netd: visible={expected}":
        raise RuntimeError(phase)
print("AVD and Aether: running netd hidden from shell")
policy = runpy.run_path(str(HERE / "binder-policy.py"))
with policy["authority"]() as (channel, worker):
    for role in ("shell", "system_server", "vold", "installd", "netd"):
        for action, allowed in (("add", role == "netd"), ("find", role in ("system_server", "netd"))):
            policy["expect"](channel, f"u:r:{role}:s0 u:object_r:netd_service:s0 service_manager {action}",
                             int(allowed))
    policy["expect"](channel, "u:r:system_server:s0 u:r:netd:s0 binder call", 1)
if worker.returncode:
    raise RuntimeError("policy evaluator failed")
history = (LOGS / "netd.stderr").read_text()
system = (LOGS / "managed.stderr").read_text()
if not re.fullmatch(r"netd: watching listener ([1-9]\d*)\nnetd: listener \1 died, remaining 0\n", history):
    raise RuntimeError(history)
if ("StartNetworkManagementService took to complete" not in system
        or "Failure starting NetworkManagement Service" in system
        or "StartNetworkStatsService" not in system):
    raise RuntimeError("SystemServer did not reach network stats cleanly")
print("Aether: original listener registered and released, service revoked")
