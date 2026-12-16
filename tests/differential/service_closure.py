"""Offline class-level reachability, independent from permission to remove a service."""
import json
from pathlib import Path
import sys

# Entry points of the five operations. Only direct invokes in the fixed APK
# cohort's framework inventory. Binder lookups, host services and JNI are separate.
ROOTS = {
    "install": "PackageInstallerService Installer StorageManagerService PermissionPolicyService",
    "resolve": "PackageManagerService UserManagerService",
    "execute": "ActivityManagerService ActivityTaskManagerService UserController LockSettingsService",
    "present": "WindowManagerService DisplayManagerService InputManagerService InputMethodManagerService",
    "close": "ActivityTaskSupervisor ActivityManagerService WindowManagerService",
}
TARGETS = {
    "eliminavel": """CameraServiceProxy DockObserver DreamManagerService GestureLauncherService
        AdbService TestHarnessModeService RebootReadinessManagerService RecoverySystemService
        SystemServer SystemServerInitThreadPool PinnerService LauncherAppsService
        ProfilingService AppHibernationService WearableSensingManagerService""",
    "host": """AudioService BatteryService PowerManagerService ThermalManagerService LightsService
        ClipboardService ColorDisplayService FontManagerService SensorService TimeDetectorService
        TimeZoneDetectorService VibratorManagerService NotificationManagerService LocaleManagerService
        DeviceStorageMonitorService PowerStatsService CpuMonitorService LocationManagerService""",
    "rust": """WindowManagerService ActivityTaskManagerService ActivityTaskSupervisor
        RootWindowContainer DisplayContent InputManagerService DisplayManagerService
        PackageManagerService InitAppsHelper ActivityManagerService UserController UserManagerService
        StorageManagerService SystemServiceManager""",
    "processo": "Installer LockSettingsService",
}


def classify(rows):
    names = {row["name"].rsplit(".", 1)[-1]: row["name"] for row in rows}
    if len(names) != len(rows):
        raise ValueError("ambiguous component")
    edges = {row["name"]: set(row["dependencies"]) for row in rows}
    targets = {}
    for key, group in TARGETS.items():
        for name in group.split():
            if name in targets or name not in names:
                raise ValueError(name)
            targets[name] = key
    groups = {}
    for operation, roots in ROOTS.items():
        seen = set()
        pending = [names[root] for root in roots.split()]
        while pending:
            node = pending.pop()
            if node not in seen:
                seen.add(node)
                pending.extend(edges[node] - seen)
        groups[operation] = seen
    for name, full in sorted(names.items()):
        yield full, targets.get(name, "upstream"), *(int(full in group) for group in groups.values())


if __name__ == "__main__":
    data = list(map(json.loads, Path(sys.argv[1]).read_text().splitlines()))
    print("component", "candidate", *ROOTS, sep="\t")
    for row in classify(data):
        print(*row, sep="\t")
