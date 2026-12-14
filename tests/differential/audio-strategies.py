"""Compare the original r1 shell transaction with the scoped Rust Binder service."""
import argparse
import hashlib
from pathlib import Path
import re
import struct
import subprocess
import os

here = Path(__file__).resolve().parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("logs", type=Path)
parser.add_argument("--recording", type=Path, help="replay a captured reference service call")
args = parser.parse_args()
if args.recording:
    transcript = args.recording.read_text()
else:
    subprocess.run([here / "reference.sh", "check"], check=True)
    serial = subprocess.check_output([here / "reference.sh", "serial"], text=True).strip()
    adb = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk")) / "platform-tools/adb"
    transcript = subprocess.check_output(
        [adb, "-s", serial, "shell", "service", "call", "media.audio_policy", "80"], text=True)
    print(transcript)
expected = bytearray()
for offset, words in re.findall(r"^0x([0-9a-f]+): ([0-9a-f ]+)'", transcript, re.M):
    if int(offset, 16) != len(expected):
        raise ValueError("non-contiguous parcel")
    for word in words.split():
        expected.extend(struct.pack("<I", int(word, 16)))
if struct.unpack_from("<ii", expected) != (0, 11):
    raise ValueError("expected successful reference list with eleven strategies")
digest = hashlib.sha256(expected).hexdigest()
print(f"reference: {len(expected)} bytes sha256={digest}")
if digest != "bfbac9742dee4340de808c95a4b38e0f15c4609ae3776a2387416a394c198131":
    raise ValueError("parcel differs from the pinned Android reference")
observed = (args.logs / "audio-active.stdout").read_bytes()
if observed != expected:
    first = next((i for i, (x, y) in enumerate(zip(expected, observed)) if x != y),
                 min(len(expected), len(observed)))
    raise ValueError(f"{len(observed)} hosted bytes, first difference at {first:#x}")
print("identical IAudioPolicyService.listAudioProductStrategies parcel")
