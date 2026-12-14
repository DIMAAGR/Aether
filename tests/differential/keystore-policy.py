"""Check the reference policy and the actual Keystore2 service names. No key bytes."""
from pathlib import Path
import runpy

policy = runpy.run_path(str(Path(__file__).with_name("binder-policy.py")))
labels = {}
for row in (policy["WORK"] / "policy/plat_service_contexts").read_text().splitlines():
    fields = row.split()
    if len(fields) >= 2:
        labels[fields[0]] = fields[1]
with policy["authority"]() as (channel, worker):
    for name, service in (("android.system.keystore2.IKeystoreService/default", "keystore_service"),
                          ("android.security.maintenance", "keystore_maintenance_service")):
        target = f"u:object_r:{service}:s0"
        if labels.get(name) != target:
            raise RuntimeError(f"unexpected service label for {name}")
        for role in ("shell", "system_server", "keystore", "gatekeeperd", "vold"):
            policy["expect"](channel, f"u:r:{role}:s0 {target} service_manager add",
                             int(role == "keystore"))
        policy["expect"](channel, f"u:r:system_server:s0 {target} service_manager find", 1)
    for role in ("system_server", "shell", "gatekeeperd"):
        caller = f"u:r:{role}:s0"
        authorized = int(role == "system_server")
        policy["expect"](channel, f"{caller} u:r:keystore:s0 keystore2 change_user", authorized)
        for operation in ("rebind", "get_info", "use", "delete"):
            policy["expect"](channel,
                             f"{caller} u:object_r:locksettings_key:s0 keystore2_key {operation}",
                             authorized)
if worker.returncode:
    raise RuntimeError("policy evaluator failed")
print("verified registration, lookup, change_user and locksettings_key policy")
