"""Compare PIF5 offline after both disposable sessions have closed."""
import argparse
import os
from pathlib import Path
import re
import sys
from uuid import UUID

TESTS = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(TESTS / "support"))
sys.path.insert(0, str(TESTS.parent / "tools/architecture"))
from batch import FATAL as BATCH_FATAL
from focused import FATAL as CAMPAIGN_FATAL

# Retain all historical categories and also reject campaign-specific
# failures such as a lost capability after the successful probe marker.
FATAL = (*BATCH_FATAL, ("reconstruction", CAMPAIGN_FATAL))


def read(folder):
    if folder.is_symlink() or not folder.is_dir():
        raise ValueError("invalid capture directory")
    for name in ("status", "instance.id", "apk.sha256", "probe.log", "stderr.log"):
        entry = folder / name
        if entry.is_symlink() or not entry.is_file():
            raise ValueError(f"invalid capture file {name}")
    if (folder / "status").read_text().strip() != "0":
        raise ValueError("capture unsuccessful")
    instance = (folder / "instance.id").read_text().strip()
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,128}", instance):
        raise ValueError("invalid instance id")
    if folder.name == "android":
        UUID(instance)
    digest = (folder / "apk.sha256").read_text().strip()
    if not re.fullmatch(r"[a-f0-9]{64}", digest):
        raise ValueError("invalid digest")
    markers = []
    sources = set()
    for name in ("probe.log", "stderr.log"):
        with (folder / name).open("rb") as stream:
            # Inspect the stream actually scanned. Equal content is expected,
            # but two directory entries for one capture are not two runs.
            info = os.fstat(stream.fileno())
            sources.add((info.st_dev, info.st_ino))
            for index, line in enumerate(stream, 1):
                for label, pattern in FATAL:
                    if pattern.search(line):
                        raise ValueError(f"{name} line {index} fatal category {label}")
                if name == "probe.log" and b"AETHER_PIF5=" in line:
                    markers.append(line.split(b"AETHER_PIF5=", 1)[1].strip())
    return instance, sources, result(digest, markers)


def result(digest, markers):
    if len(markers) != 1 or not re.fullmatch(rb"ok(?: [0-9]{1,10}){7}", markers[0]):
        raise ValueError("expected one complete success marker")
    a, b, direct_a, direct_b, package_a, package_b, request = map(int, markers[0].split()[1:])
    if a == b or a >> 24 != 127 or b >> 24 != 127:
        raise ValueError("expected distinct application resources")
    if any(flags not in (0, 1 << 30) for flags in (direct_a, direct_b)):
        raise ValueError("unexpected direct flags")
    if (package_a, package_b, request) != (1 << 30, 1 << 30, 3):
        raise ValueError("unexpected package or request flags")
    return digest, markers[0]


def compare(root):
    try:
        if root.is_symlink() or not root.is_dir():
            raise ValueError("invalid capture root")
        android, reference_logs, reference = read(root / "android")
        aether, candidate_logs, candidate = read(root / "aether")
        if android == aether or reference_logs & candidate_logs:
            raise ValueError("capture reused across instances")
        if reference != candidate:
            raise ValueError("different APK or public query observations")
    except (OSError, ValueError) as error:
        reason = type(error).__name__ if isinstance(error, (UnicodeError, OSError)) else str(error)
        print(f"PIF5 FAILED {reason}", file=sys.stderr)
        return 1
    print("PIF5 matching observations")
    return 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("captures", type=Path)
    raise SystemExit(compare(parser.parse_args().captures))
