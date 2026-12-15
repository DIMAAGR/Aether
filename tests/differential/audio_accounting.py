"""Keep service exceptions separate from JNI status reports of the same calls."""
from collections import Counter
from pathlib import Path
import re
import sys

from home_results import write


def counts(directory):
    history = (directory / "audio.stderr").read_text()
    server = (directory / "managed.stderr").read_text(errors="replace")
    service = Counter(re.findall(r"^audio: rejected node=(\d+) code=(\d+) exception=(-?\d+)$",
                                 history, re.M))
    jni = Counter(re.findall(r"AudioSystem-JNI: Command failed for android_media_AudioSystem_(\w+): (-?\d+)",
                             server))
    if sum(service.values()) != history.count("audio: rejected"):
        raise ValueError(f"unclassified service refusal in {directory}")
    if sum(jni.values()) != server.count("AudioSystem-JNI: Command failed"):
        raise ValueError(f"unclassified JNI failure in {directory}")
    return dict(run=directory.name[-8:], service_total=sum(service.values()), jni_total=sum(jni.values()),
                **{f"node{node}_code{code}_ex{ex}": n for (node, code, ex), n in sorted(service.items())},
                **{f"{method}_{status}": n for (method, status), n in sorted(jni.items())})


if __name__ == "__main__":
    if len(sys.argv) < 3:
        raise SystemExit("usage: audio_accounting.py OUTPUT.tsv SESSION_DIR...")
    write(Path(sys.argv[1]), [counts(Path(d)) for d in sys.argv[2:]])
