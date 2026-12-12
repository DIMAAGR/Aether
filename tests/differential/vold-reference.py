"""Compare directory IVold visibility and checkpoint support with the pinned AVD.

The shell cannot call IVold directly. sm uses the framework's StorageManager
service. Neither this check nor the directory boot requests trim on the AVD.
"""
import ast
import os
from pathlib import Path
import runpy
import struct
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


def observed(name):
    result = (LOGS / f"vold-{name}.stdout").read_text().strip()
    if result == "None":
        return None
    if not result.startswith("Some(") or not result.endswith(")"):
        raise ValueError(result)
    return bytes(ast.literal_eval(result[5:-1]))


if shell("getenforce") != "Enforcing" or shell("getprop", "init.svc.vold") != "running":
    raise RuntimeError("expected enforcing reference running vold")
if shell("service", "check", "vold") != "Service vold: not found" or observed("hidden") is not None:
    raise RuntimeError("shell visibility differs")
support = shell("sm", "supports-checkpoint")
status, enabled = struct.unpack("<ii", observed("supports"))
if status or enabled not in (0, 1) or str(bool(enabled)).lower() != support:
    raise RuntimeError(f"supportsCheckpoint differs: {support}, {status}, {enabled}")
print(f"AVD and Aether: hidden from shell, supportsCheckpoint={support}")
if observed("revoked") is not None or observed("monitor") != bytes(4):
    raise RuntimeError("unexpected monitor or revocation result")
history = (LOGS / "vold.stderr").read_text().splitlines()
system = (LOGS / "managed.stderr").read_text()
if 'Exception in thread "StorageManagerService"' in system or "vold not found" in system:
    raise RuntimeError("storage thread or service lookup failed")
for event in ("binder: TF_CLEAR_BUF method 1", "binder: TF_CLEAR_BUF method 45",
              "vold: unlocked CE policies 0", "vold: listener died"):
    if history.count(event) != 1:
        raise RuntimeError(event)
attempt = "Running fstrim idle maintenance" in system
for event in ("binder: TF_CLEAR_BUF method 53", "vold: needsCheckpoint false",
              "binder: TF_CLEAR_BUF method 28", "vold: fstrim finished without block targets"):
    if history.count(event) != int(attempt):
        raise RuntimeError(event)
print(f"Aether: listener lifecycle verified, maintenance attempted={attempt}")

policy = runpy.run_path(str(HERE / "binder-policy.py"))
with policy["authority"]() as (channel, worker):
    for role in ("shell", "system_server", "vold", "installd", "hal_health_default"):
        policy["expect"](channel, f"u:r:{role}:s0 u:object_r:vold_service:s0 service_manager add",
                         int(role == "vold"))
    for role, allowed in (("system_server", 1), ("shell", 0)):
        policy["expect"](channel, f"u:r:{role}:s0 u:object_r:vold_service:s0 service_manager find",
                         allowed)
    policy["expect"](channel, "u:r:system_server:s0 u:r:vold:s0 binder call", 1)
if worker.returncode != 0:
    raise RuntimeError("policy evaluator failed")
print("AVD policy: only vold registered among the five tested roles")
