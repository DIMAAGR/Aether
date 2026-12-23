"""Offline, single-installed-Counter audit. No dispatch, IPC or scheduling policy."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re

from service_inventory import inventory

APP = "dev.aether.probes.counter"
COMPONENT = APP + "/dev.aether.visualprobes.CounterActivity"
ROLES = {APP: "activity-probe", "surfaceflinger": "authority",
         "system_server": "managed", "shell": "installer"}
# INTERFACE_TRANSACTION, reserved stable-AIDL hash/version probes.
META = {1598968902, 16777214, 16777215}
FLOW = ("session.prepare", "managed.spawn", "shell.spawn", "package.binder.acquired",
        "direct.request", "user.unlock.observed", "core.visual.dispatch",
        "environment.admitted", "storage.admitted", "activity.authorized",
        "activity.spawn", "core.visual.attached", "core.visual.finish",
        "core.visual.destroyed", "package.drained", "user.login.committed",
        "session.stop.requested", "storage.revoked", "session.readiness.withdrawn")


def activation(events):
    workers, times = {}, {}
    for event in events:
        name = event["event"]
        if m := re.fullmatch(r"worker\.([^.]+)\.started", name):
            pid = event["pid"]
            if pid <= 0 or pid in workers.values() or m[1] in workers:
                raise ValueError("ambiguous worker generation")
            workers[m[1]] = pid
        if name in FLOW or name in {"audio.prepare", "audio.registered", "allocator.ready"}:
            if name in times:
                raise ValueError("duplicate checkpoint")
            times[name] = event["monotonic_ns"]
    if not set(FLOW) <= times.keys() or [times[k] for k in FLOW] != sorted(times[k] for k in FLOW):
        raise ValueError("incomplete or inverted Counter launch")
    return workers, {k: round((v - times[FLOW[0]]) / 1e6, 3) for k, v in times.items()}


def classify(name, target, roles=()):
    # Review hypotheses only. No mapping from a Java name to an exported endpoint.
    simple = name.split("$")[0].split(".")[-1]
    if simple in {"package", "activity", "vold", "installd", "StorageManagerService",
                  "PackageManagerService", "UserManagerService", "ActivityManagerService",
                  "LockSettingsService", "ActivityTaskManagerService", "Installer",
                  "AccessCheckingService", "PermissionPolicyService", "lock_settings",
                  "permissionmgr", "permission_checker", "appops", "user", "mount"}:
        return "pre-launch"
    if target == "removal-review" or simple in {
            "recovery", "testharness", "adb", "dreams", "reboot_readiness"}:
        return "removal-candidate"
    if target == "host" or name in {"media.audio_flinger", "media.audio_policy",
                                    "android.hardware.health.IHealth/default", "power", "battery", "powerstats",
                                    "lights", "sensorservice", "thermalservice", "vibrator_manager",
                                    "PowerStatsService", "CpuMonitorService", "LocationManagerService",
                                    "location", "clipboard", "ClipboardService", "time_detector",
                                    "time_zone_detector", "color_display"}:
        return "host-candidate"
    if simple in {"CameraManagerGlobal", "MidiService", "PrintManagerService",
                  "ConsumerIrService", "TvInputManagerService", "media_projection",
                  "MediaProjectionManagerService", "TextToSpeechManagerService", "texttospeech",
                  "WearableSensingManagerService", "wearable_sensing", "speech_recognition",
                  "SpeechRecognitionManagerService", "media_session", "MediaSessionService",
                  "GameManagerService", "game", "BiometricService", "biometric", "ipsec",
                  "vpn_management", "serial", "SerialService", "soundtrigger", "SoundTriggerService",
                  "HealthConnectManagerService", "healthconnect", "virtualdevice",
                  "VirtualDeviceManagerService", "CrossProfileAppsService", "crossprofileapps",
                  "people", "PeopleService", "account", "AccountManagerService"}:
        return "feature-specific"
    if simple in {"JobSchedulerService", "BackupManagerService", "jobscheduler",
                  "bugreport", "BugreportManagerService", "ProfilingService", "profiling_service",
                  "search", "LauncherAppsService", "launcherapps", "ShortcutService", "shortcut",
                  "app_search", "AppSearchModule", "TextClassificationManagerService", "textclassification",
                  "BinderCallsStatsService", "binder_calls_stats", "LooperStatsService", "looper_stats",
                  "meminfo", "gfxinfo", "dbinfo", "cpuinfo", "diskstats", "cacheinfo",
                  "WallpaperManagerService", "BluetoothService", "SearchManagerService"}:
        return "lazy-candidate"
    if roles == {"system_server"}:
        return "framework-observed"
    if roles or target in {"rust", "qgk"}:
        return "operation"
    return "unknown"


def offer(row, workers):
    if row["owner_pid"] not in workers.values():
        raise ValueError("foreign offer")
    roles, keys, first = set(), set(), []
    for c in row["first"]:
        role = c["role"]
        key = (c["sender_pid"], c["code"])
        if (role not in ROLES or workers.get(ROLES[role]) != c["sender_pid"]
                or c["app"] != (role == APP) or key in keys
                or c["us"] - row["offered_us"] != c["delay_us"] or c["delay_us"] < 0):
            raise ValueError("invalid dispatch provenance")
        keys.add(key)
        metadata = c["code"] in META
        if not metadata:
            roles.add(role)
        first.append(dict(c, metadata=metadata))
    return dict(row, classification=classify(row["name"], row["target"], roles),
                consumers=sorted(roles), first=first)


def service(name, row):
    calls = [entry for entries in row["callbacks"].values() for entry in entries]
    return dict(row, name=name, first_line=min(x[0] for x in row["starts"] + calls),
                classification=classify(name, row["target"]),
                callback_inclusive_ms=sum(x[2] for x in calls))


def observations(workers):
    pid, managed = workers["activity-probe"], workers["managed"]
    return {
        "installer.stdout": [
            "direct: acquired package and activity", "direct: signed component waiting for user",
            r"user 0 unlocked=true queries=(\d+) waitNs=(\d+)",
            re.escape(f"PackageManager resolved {COMPONENT} uid=10009"),
            re.escape(f"ActivityManager accepted {COMPONENT}")],
        "managed.stdout": [
            "framework: entering upstream SystemServer.main", "headless: storage handler ready with vold",
            "headless: firewall RUN allowed DENIED blocked uid=10009",
            "headless: main idle, phase 600, no resumed activity",
            "headless: observed USER_UNLOCKED for user 0", f"visual: finish accepted pid={pid}",
            "headless: package queue drained"],
        "activity-probe.stdout": ["framework: entering ActivityThread with the original renderer",
                                  *(re.escape(f"visual: {verb} {APP}") for verb in
                                    ("observing", "paused", "stopped", "destroyed finishing"))],
        "vold.stderr": ["vold: prepareUserStorage internal CE user 0, layout verified"],
        "audio.stderr": [f"audio: client uid=1000 pid={managed} handle=1 node=1",
                         f"audio: client uid=1000 pid={managed} handle=2 node=2",
                         "audio: topology code=44 generation=1 count=0",
                         "audio: topology code=49 generation=1 count=0",
                         "audio: released handle=2 remaining=0"],
        "netd.stderr": ["netd: initial denylist unchanged, no IP grants",
                        "netd: listener 3 died, remaining 0"],
        "health.stderr": ["health: callback 1 registered", "health: callback 1 died"],
    }


def witness(lines, patterns):
    rows = []
    for pattern in patterns:
        hits = [i for i, line in enumerate(lines, 1) if re.fullmatch(pattern, line)]
        if len(hits) != 1 or (rows and hits[0] <= rows[-1]["line"]):
            raise ValueError(f"missing, duplicate or inverted observation: {pattern}")
        rows.append(dict(line=hits[0], fact=lines[hits[0] - 1]))
    return rows


def report(session):
    data = inventory(session)
    workers, host = activation(map(json.loads, (session / "activation.jsonl").read_text().splitlines()))
    if workers["managed"] != data["managed_pid"] or workers["activity-probe"] != data["app_pid"]:
        raise ValueError("cross-session identity")
    effects = {name: witness((session / name).read_text().splitlines(), patterns)
               for name, patterns in observations(workers).items()}
    services = sorted((service(k, v) for k, v in data["services"].items()), key=lambda r: r["first_line"])
    offers = [offer(row, workers) for row in data["offers"]]
    summary = dict(services=len(services), with_start=sum(bool(s["starts"]) for s in services),
                   starts=sum(len(s["starts"]) for s in services),
                   callbacks=sum(len(v) for s in services for v in s["callbacks"].values()),
                   offers=len(offers), without_dispatch=sum(not o["first"] for o in offers),
                   first=Counter(c["role"] for o in offers for c in o["first"]),
                   metadata=Counter(c["role"] for o in offers for c in o["first"] if c["metadata"]),
                   operational_offers=Counter(r for o in offers for r in o["consumers"]))
    return dict(session=data["generation"], summary=summary, workers=workers,
                services=services, offers=offers, effects=effects, host_ms=host)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("session", type=Path)
    print(json.dumps(report(parser.parse_args().session), separators=(",", ":")))
