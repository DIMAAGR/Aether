"""Review actual Cargo compile inputs in the two distribution profiles."""
import argparse
import csv
import os
from pathlib import Path, PurePosixPath
import shlex
import sys

ROOT = Path(__file__).resolve().parents[2]
LOCK = Path(__file__).with_suffix(".tsv")
PROFILES = ("default", "keystore")


def normalized(path, root):
    return Path(os.path.abspath(root / path))


def inputs(depfile, root, profile):
    # Cargo's executable dep-info has a Make target and one logical list.
    # Later phony targets, if present, cannot supply missing inputs.
    text = depfile.read_text().replace("\\\n", " ")
    first = text.splitlines()[0] if text else ""
    fields = shlex.split(first, comments=False)
    target = root / "target/release/aether"
    if not fields or not fields[0].endswith(":") or normalized(fields[0][:-1], root) != target:
        raise ValueError("missing executable release dependency record")
    paths = {normalized(field, root) for field in fields[1:]}
    if not {root / "src/main.rs", root / "src/lib.rs"} <= paths:
        raise ValueError("incomplete executable dependency record")
    if (root / "src/hosted.rs" in paths) != (profile == "keystore"):
        raise ValueError("dependency record belongs to another profile")
    tests = root / "tests"
    return {str(candidate.relative_to(root)) for path in paths for candidate in (path, path.resolve())
            if candidate.is_relative_to(tests)}


def allowed(lock, profile):
    with lock.open(newline="") as stream:
        reader = csv.DictReader(stream, delimiter="\t")
        if reader.fieldnames != ["profile", "path", "owner", "reason"]:
            raise ValueError("invalid production input lock header")
        entries = {name: set() for name in PROFILES}
        for row in reader:
            if None in row or any(not row.get(key) for key in reader.fieldnames):
                raise ValueError("incomplete production input lock entry")
            name, path, owner, reason = (row[key] for key in reader.fieldnames)
            candidate = PurePosixPath(path)
            if (name not in entries or not path.startswith("tests/") or candidate.as_posix() != path
                    or ".." in candidate.parts or not owner or not reason or path in entries[name]):
                raise ValueError("invalid or duplicate production input lock entry")
            entries[name].add(path)
    return entries[profile]


def difference(actual, expected):
    return sorted(actual - expected), sorted(expected - actual)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", choices=PROFILES)
    parser.add_argument("--observe", action="store_true", help="list inputs before updating the reviewed lock")
    args = parser.parse_args()
    try:
        actual = inputs(ROOT / "target/release/aether.d", ROOT, args.profile)
        print(f"{args.profile}: {len(actual)} resolved inputs under tests/")
        for path in sorted(actual):
            print(path)
        if args.observe:
            return 0
        added, retired = difference(actual, allowed(LOCK, args.profile))
        for path in added:
            print(f"new dependency: {path}", file=sys.stderr)
        for path in retired:
            print(f"remove retired exception: {path}", file=sys.stderr)
        return int(bool(added or retired))
    except (OSError, ValueError) as error:
        print(error, file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
