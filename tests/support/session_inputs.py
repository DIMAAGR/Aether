"""Observe checkout test inputs opened during Android adapter module initialization."""
import argparse
from collections import Counter
import os
from pathlib import Path
import runpy
import sys

ROOT = Path(__file__).resolve().parents[2]
HOSTED = frozenset({
    "tests/fixtures/visual-probes/signed.lock",
    "tests/fixtures/visual-probes/verified.lock",
})


def input_path(path, flags, root):
    if not isinstance(path, (str, bytes)):
        return None
    candidate = Path(os.path.abspath(os.fsdecode(path)))
    if not candidate.is_relative_to(root / "tests"):
        return None
    relative = candidate.relative_to(root).as_posix()
    if flags & (os.O_ACCMODE | os.O_CREAT | os.O_TRUNC | os.O_APPEND):
        raise ValueError(f"module initialization attempted to write {relative}")
    return relative


def observe(profile):
    opened = Counter()

    def audit(event, args):
        if event == "open":
            path = input_path(args[0], args[2], ROOT)
            if path is not None:
                opened[path] += 1

    sys.addaudithook(audit)
    globals_ = {"HOSTED": ("worker", "window")} if profile == "hosted" else {}
    session = runpy.run_path(str(ROOT / "tools/android_session/session.py"), init_globals=globals_)
    if session["LAB"] != (profile == "lab"):
        raise ValueError("adapter mode differs")
    return opened


def compare(actual, expected):
    added, retired = actual - expected, expected - actual
    for path in sorted(added):
        print(f"new module input: {path}", file=sys.stderr)
    for path in sorted(retired):
        print(f"remove retired module exception: {path}", file=sys.stderr)
    return int(bool(added or retired))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", choices=("hosted", "lab"))
    parser.add_argument("--observe", action="store_true", help="list inputs before reviewing exceptions")
    args = parser.parse_args()
    try:
        opened = observe(args.profile)
        print(f"{args.profile}: {len(opened)} module initialization inputs under tests/")
        for path, count in sorted(opened.items()):
            print(f"{path}\t{count}")
        if args.profile == "hosted" and not args.observe:
            return compare(set(opened), HOSTED)
        return 0
    except (OSError, ValueError) as error:
        print(error, file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
