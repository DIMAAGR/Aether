"""Compare DGR3 captures from disposable installations. Never controls a device."""
import argparse
from pathlib import Path
import re
import sys
from uuid import UUID

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "support"))
from batch import FATAL


def read_phase(path, reference):
    for name in ("status", "instance.id", "apk.sha256", "probe.log", "stderr.log"):
        source = path / name
        if source.is_symlink() or not source.is_file():
            raise ValueError(f"missing regular file {name}")
    if (path / "status").read_text().strip() != "0":
        raise ValueError("unsuccessful capture")
    instance = (path / "instance.id").read_text().strip()
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,128}", instance):
        raise ValueError("invalid session id")
    if reference:
        instance = str(UUID(instance))
    digest = (path / "apk.sha256").read_text().strip()
    if not re.fullmatch(r"[a-f0-9]{64}", digest):
        raise ValueError("invalid APK digest")
    found = []
    marker = b"AETHER_DGR3="
    for name in ("probe.log", "stderr.log"):
        with (path / name).open("rb") as stream:
            for number, line in enumerate(stream, 1):
                for label, pattern in FATAL:
                    if pattern.search(line):
                        raise ValueError(f"{name} line {number} fatal category {label}")
                if name == "probe.log" and marker in line:
                    found.append(line.split(marker, 1)[1].strip())
    if len(found) != 1:
        raise ValueError("expected exactly one probe marker")
    return instance, digest, found[0]


def compare(root):
    digests = set()
    failures = 0
    for mask in (1, 2, 3):
        expected = (f"seed {mask}".encode(),
                    f"verify {mask} {'allowed' if mask == 3 else 'denied'}".encode())
        observations = []
        for side in ("android", "aether"):
            try:
                folder = root / side / str(mask)
                # A regular leaf under a substituted phase can belong to a
                # different run. This offline check assumes quiescent captures.
                for entry in (root, root / side, folder, folder / "seed", folder / "verify"):
                    if entry.is_symlink() or not entry.is_dir():
                        raise ValueError("invalid capture directory")
                first, apk, seed = read_phase(folder / "seed", side == "android")
                second, other, answer = read_phase(folder / "verify", side == "android")
                digests.update((apk, other))
                if first == second:
                    raise ValueError("boot or application session unchanged")
                if apk != other or (seed, answer) != expected:
                    raise ValueError("APK changed or grant contract diverged")
                observations.append((seed, answer))
            except (ValueError, OSError) as error:
                failures += 1
                reason = type(error).__name__ if isinstance(error, (OSError, UnicodeError)) else str(error)
                print(f"{side} mask={mask} FAILED {reason}", file=sys.stderr)
        if len(observations) == 2 and observations[0] == observations[1]:
            print(f"mask={mask} matching observations")
    if len(digests) != 1:
        print("expected one signed APK across all captures", file=sys.stderr)
        failures += 1
    return int(failures != 0)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("captures", type=Path)
    raise SystemExit(compare(parser.parse_args().captures))
