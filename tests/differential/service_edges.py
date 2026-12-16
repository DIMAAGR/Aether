"""Static direct references from the pinned services.jar. No inference of execution."""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import subprocess

from service_inventory import route

SERVICES = "3ba7e6040ba7db37e4c2be01c398326b053ce7dd3e99eca6ed535e422c611eda"
HEADER = re.compile(rb"^\s*Class descriptor\s*: 'L([^;]+);'")
METHOD = re.compile(rb"^\w+: +\|\[\w+\] [^:]+\.([^.:]+):")
CALL = re.compile(rb"^\w+: [^|]+\|\w+: invoke-[\w/-]+ \{[^}]*\}, L([^;]+);\.([^:]+):")
ROOTS = {"com.android.server." + name for name in (
    "SystemServer", "SystemServiceManager", "SystemServerInitThreadPool", "SystemService",
    "wm.WindowManagerService", "wm.ActivityTaskManagerService", "wm.RootWindowContainer",
    "wm.ActivityTaskSupervisor", "wm.DisplayContent", "input.InputManagerService",
    "display.DisplayManagerService", "am.ActivityManagerService", "am.UserController",
    "pm.PackageManagerService", "pm.InitAppsHelper", "pm.UserManagerService",
    "StorageManagerService", "locksettings.LockSettingsService", "camera.CameraServiceProxy")}


def outer(name):
    return name.partition("$")[0]


def scan(lines, roots):
    result = {key: dict(defined=False, dependencies=Counter(), sites=defaultdict(set)) for key in roots}
    source = method = None
    for line in lines:
        if line.startswith(b"  Class descriptor") and (m := HEADER.match(line)):
            name = m[1].decode().replace("/", ".")
            source = result.get(outer(name))
            if source is not None:
                source["defined"] = True
            method = None
        elif source is not None:
            if b"|[" in line and (m := METHOD.match(line)):
                method = name.partition("$")[2] + "." + m[1].decode()
            elif b": invoke-" in line and (m := CALL.match(line)):
                if not method:
                    raise ValueError("call without containing method")
                cls, op = m[1].decode().replace("/", "."), m[2].decode()
                if outer(cls) in roots and outer(cls) != outer(name):
                    source["dependencies"][outer(cls)] += 1
                if (op in {"publishBinderService", "publishLocalService", "addService", "getService",
                           "getLocalService", "waitForService", "waitForDeclaredService", "startService",
                           "startServiceFromJar", "startBootPhase", "onBootPhase", "systemReady",
                           "systemRunning", "post", "postDelayed", "sendMessage", "execute", "submit",
                           "await", "join", "sleep", "wait", "waitForFutureNoInterrupt", "linkToDeath"}
                        or op.startswith(("register", "onUser", "addListener"))
                        or cls.endswith(("Thread", "Executor", "Handler")) and op in {"<init>", "start"}):
                    source["sites"][method].add(cls+"."+op)
    for row in result.values():
        row["sites"] = {k: sorted(v) for k,v in sorted(row["sites"].items())}
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dexdump")
    parser.add_argument("jar", type=Path)
    parser.add_argument("inventory", type=Path)
    parser.add_argument("session", type=Path)
    args = parser.parse_args()
    if hashlib.sha256(args.jar.read_bytes()).hexdigest() != SERVICES:
        parser.error("services.jar differs from framework-probe")
    roots = ROOTS | {outer(row["name"]) for row in map(json.loads, args.inventory.read_text().splitlines())
                     if row["kind"] == "services"}
    # Match m03 projected_role_path precedence. In particular the permission
    # jar in the active APEX differs from the standalone image fallback.
    pins = Path(__file__).with_name("activity-runtime-assets.sh").read_text()
    modules = {Path(path).name: (args.jar.parent / Path(path).name, sha)
               for path, sha in re.findall(r"^fetch (/apex/\S+/javalib/service-\S+.jar) ([a-f0-9]{64})$", pins, re.M)}
    modules["services.jar"] = (args.jar, SERVICES)
    for path, sha in {
        "com.android.permission/javalib/service-permission.jar": "a05eec450531748c98e730f79b7e79bc27fcad05b9490ac886889ddf7ba132d7",
        "com.android.adservices/javalib/service-adservices.jar": "cb877e3a8b9edcaeeb6825d6238118b1ed7ca7ab63a87c039465462e881c1dc5",
        "com.android.adservices/javalib/service-sdksandbox.jar": "dba8ab8417dbdaeb3a38ffeca5c92a9d4834bc7872337e3a35e4a96a5bf335b7",
        "com.android.tethering/javalib/service-connectivity.jar": modules["service-connectivity.jar"][1],
    }.items():
        modules[Path(path).name] = (args.session / "session/apex" / path, sha)
    rows = {}
    for jar, sha in modules.values():
        if hashlib.sha256(jar.read_bytes()).hexdigest() != sha:
            parser.error("unverified module " + jar.name)
        with subprocess.Popen([args.dexdump, "-d", str(jar)], stdout=subprocess.PIPE) as proc:
            records = scan(proc.stdout, roots)
            if proc.wait():
                parser.error("incomplete disassembly")
        for name, record in records.items():
            if record["defined"]:
                if name in rows:
                    parser.error("duplicate root " + name)
                rows[name] = dict(jar=jar.name, sha256=sha, **record)
    if roots != rows.keys() or not rows["com.android.server.SystemServer"]["dependencies"]:
        parser.error("missing definitions " + str(sorted(roots - rows.keys())))
    for name, row in sorted(rows.items()):
        print(json.dumps(dict(name=name, target=route(name), **row), sort_keys=True, separators=(",", ":")))
