"""Compare the original SystemServer sequence through phase 500 or 550 against API 35."""
from pathlib import Path
import argparse
import re
import subprocess
import os

phases = (
    "AddGraphicsStatsService", "StartBiometricService", "StartStatsCompanion",
    "StartRebootReadinessManagerService", "StartOnDevicePersonalizationSystemService",
    "StartProfilingCompanion", "StartClipboardService", "StartBootPhaseLockSettingsReady",
    "StartBootPhaseSystemServicesReady",
)


def compare(label, lines, after_500, phase_550, complete_550):
    phase_550 = phase_550 or complete_550
    complete = after_500 or complete_550
    checked = phases + (("StartActivityManagerReadyPhase",) if phase_550 else ())
    events = []
    thread = None
    timing = r"[ \t](\d+)[ \t]+(\d+) ([DV]) SystemServerTiming: (\w+)(.*)$"
    for match in re.finditer(timing, lines, re.M):
        if match[4] not in checked:
            continue
        pid, tid, level, name, suffix = match.groups()
        if pid != tid or (thread and pid != thread):
            raise ValueError(f"{label}: mixed SystemServer threads")
        thread = pid
        if level == "D" and not suffix:
            events.append(name)
        elif level == "V" and re.fullmatch(r" took to complete: [0-9]+ms", suffix):
            events.append(name + " complete")
        if events and events[-1] == checked[-1] + (" complete" if complete else ""):
            break
    expected = [event for name in checked for event in (name, name + " complete")]
    if not complete:
        expected.pop()
    if events != expected:
        raise ValueError(f"{label}: unexpected boot sequence: {events}")
    font = re.search(rf"\s{thread}\s+(\d+) D SystemServerInitThreadPool: Finished executing FontManagerService_create", lines)
    if not font or font.start() > lines.index("D SystemServerTiming: " + phases[-1]):
        raise ValueError(f"{label}: no completed font job before phase 500")
    if phase_550:
        if label == "hosted":
            if "PackageManager.ModuleInfoProvider:" in lines:
                raise ValueError("module catalog discovery or parsing error")
            before = lines[:match.start()]
            if not re.search(rf"\s{thread}\s+{thread} I ActivityManager: System now ready$", before, re.M):
                raise ValueError("missing ActivityManager readiness")
            if complete_550:
                if not re.search(rf"\s{thread}\s+{thread} D SystemServerTiming: StartObservingNativeCrashes$",
                                 lines[match.end():], re.M):
                    raise ValueError("missing continuation after phase 550")
                netd = (args.logs / "netd.stderr").read_text()
                if "netd: global alert unavailable errno=95" not in netd or "netd: rejected" in netd:
                    raise ValueError("unexpected global alert contract")
        print(f"{label}: {len(events)} events, phase 550 " + ("returned" if complete_550 else "entered"))
        return
    if after_500:
        # Android recording filters MakeWindowManagerServiceReady. Require a
        # subsequent main-thread event on each side, not just a finally trace.
        next_event = "StartActivityManagerReadyPhase" if label == "reference" else "MakeWindowManagerServiceReady"
        if not re.search(rf"\s{thread}\s+{thread} D SystemServerTiming: {next_event}$",
                         lines[match.end():], re.MULTILINE):
            raise ValueError(f"{label}: missing continuation after phase 500")
    print(f"{label}: {len(events)} events, fonts completed, phase 500 " +
          ("followed by " + next_event if after_500 else "entered"))


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("logs", type=Path)
parser.add_argument("--recording", type=Path)
stage = parser.add_mutually_exclusive_group()
stage.add_argument("--after-500", action="store_true")
stage.add_argument("--phase-550", action="store_true")
stage.add_argument("--complete-550", action="store_true")
args = parser.parse_args()
if args.recording:
    reference = args.recording.read_text()
else:
    here = Path(__file__).resolve().parent
    subprocess.run([here / "reference.sh", "check"], check=True)
    serial = subprocess.check_output([here / "reference.sh", "serial"], text=True).strip()
    adb = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk")) / "platform-tools/adb"
    reference = subprocess.check_output([adb, "-s", serial, "shell", "logcat", "-b", "system",
                                         "-b", "main", "-d", "-s", "SystemServerTiming:V",
                                         "SystemServerInitThreadPool:V"], text=True)
compare("reference", reference, args.after_500, args.phase_550, args.complete_550)
compare("hosted", (args.logs / "managed.stderr").read_text(), args.after_500, args.phase_550, args.complete_550)
