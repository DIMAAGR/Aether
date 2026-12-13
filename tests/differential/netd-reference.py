"""Compare shell visibility with an enforcing AVD and check private listener lifetime."""
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys

HERE = Path(__file__).resolve().parent
if len(sys.argv) < 2 or sys.argv[2:] not in ([], ["--dnsresolver"]):
    raise SystemExit("usage: netd-reference.py LOGS [--dnsresolver]")
LOGS = Path(sys.argv[1])
dns = len(sys.argv) == 3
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
if dns:
    if shell("service", "check", "dnsresolver") != "Service dnsresolver: not found":
        raise RuntimeError("unexpected IDnsResolver visibility to shell")
    for name in ("netstats", "netpolicy", "connectivity"):
        if shell("service", "check", name) != f"Service {name}: found":
            raise RuntimeError(f"missing reference {name}")
for phase, expected in (("hidden", "false"), ("active", "true"), ("revoked", "false")):
    if (LOGS / f"netd-{phase}.stdout").read_text().strip() != f"netd: visible={expected}":
        raise RuntimeError(phase)
    if dns:
        state = "alive" if phase == "active" else "absent"
        if f"dnsresolver: {state}" not in (LOGS / f"netd-{phase}.stderr").read_text().splitlines():
            raise RuntimeError(f"IDnsResolver {phase}")
print("AVD and Aether: running netd hidden from shell")
policy = runpy.run_path(str(HERE / "binder-policy.py"))
with policy["authority"]() as (channel, worker):
    for role in ("shell", "system_server", "vold", "installd", "netd"):
        for action, allowed in (("add", role == "netd"), ("find", role in ("system_server", "netd"))):
            policy["expect"](channel, f"u:r:{role}:s0 u:object_r:netd_service:s0 service_manager {action}",
                             int(allowed))
            if dns:
                policy["expect"](channel, f"u:r:{role}:s0 u:object_r:dnsresolver_service:s0 service_manager {action}",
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

if dns:
    if ("No service published for: dnsresolver" in system
            or "D SystemServerTiming: StartConnectivityService" not in system):
        raise RuntimeError("hosted ConnectivityService did not reach resolver lookup")
    print("AVD and Aether: dnsresolver hidden from shell. Pinned policy permits netd add and system_server find.")
    print("Aether only: descriptor and isAlive checked, both services withdrawn after netd death")
