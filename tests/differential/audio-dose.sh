#!/bin/sh
# Read both sides of the original control contract. Never change the reference policy.
set -eu
cd "$(dirname "$0")/../.."
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
device() { "${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb" -s "$serial" "$@"; }
path=/system/lib64/audioflinger-aidl-cpp.so
digest=$(awk -v path="$path" '$1=="file" && $2==path {print $3}' tests/differential/window-manager-files.lock)
test "$(device shell sha256sum "$path")" = "$digest  $path"
java=$(device shell 'dumpsys audio | grep -F mEnableCsd=')
native=$(device shell 'dumpsys media.audio_flinger | grep -A1 "^Sound Dose:"')
printf '%s\n' "$java" "$native"
screen=$(device shell service call media.audio_policy 85)
printf '%s\n' "$screen"
device shell 'logcat -b all -d -s AudioFlinger:D | grep -F mClientSharedHeapSize:' || echo "memory event not retained in the log"
python3 - "$1" "$java" "$native" "$screen" "$(sysctl -n hw.memsize)" <<'PY'
from pathlib import Path
import re
import sys

history = (Path(sys.argv[1]) / "audio.stderr").read_text()
if ("audio: dose enabled=false" not in history or "mEnableCsd=false" not in sys.argv[2]
        or "CSD is disabled" not in sys.argv[3]):
    raise ValueError("check sound dose state in both services")
if ("audio: call screening supported=false" not in history
        or "00000000 00000000" not in sys.argv[4]):
    raise ValueError("reference call screening capability differs")
match = re.search(r"audio: memory low_ram=(true|false) total=(\d+) heap_mib=(\d+)", history)
if not match:
    raise ValueError("no ActivityManager memory profile")
low, total, size = match.groups()
print("hosted", match.group())
if int(total) != int(sys.argv[5]):
    raise ValueError("ActivityManager did not return the host physical memory size")
expected = 1 if low == "true" else 4 << min(3, max(0, (int(total) >> 30) - 1))
if int(size) != expected:
    raise ValueError("heap policy differs from AudioFlinger")
PY
