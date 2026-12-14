"""Compare the SystemServer path up to entry into phase 500 with API 35 logcat."""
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


def compare(label, lines, after_500):
    events = []
    thread = None
    for line in lines.splitlines():
        match = re.search(r"\s(\d+)\s+(\d+) ([DV]) SystemServerTiming: (\w+)(.*)$", line)
        if not match or match[4] not in phases:
            continue
        pid, tid, level, name, suffix = match.groups()
        if pid != tid or (thread and pid != thread):
            raise ValueError(f"{label}: mixed SystemServer threads")
        thread = pid
        if level == "D" and not suffix:
            events.append(name)
        elif level == "V" and re.fullmatch(r" took to complete: [0-9]+ms", suffix):
            events.append(name + " complete")
        if events and events[-1] == phases[-1] + (" complete" if after_500 else ""):
            break
    expected = [event for name in phases for event in (name, name + " complete")]
    if not after_500:
        expected.pop()
    if events != expected:
        raise ValueError(f"{label}: unexpected boot sequence: {events}")
    font = re.search(rf"\s{thread}\s+(\d+) D SystemServerInitThreadPool: Finished executing FontManagerService_create", lines)
    if not font or font.start() > lines.index("D SystemServerTiming: " + phases[-1]):
        raise ValueError(f"{label}: no completed font job before phase 500")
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
parser.add_argument("--after-500", action="store_true")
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
compare("reference", reference, args.after_500)
compare("hosted", (args.logs / "managed.stderr").read_text(), args.after_500)
