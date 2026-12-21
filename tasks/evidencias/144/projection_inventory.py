"""Compare public manifest file identities in one archived own Counter Q case."""
import argparse
from collections import Counter
import json
from pathlib import Path, PurePosixPath
import re
import stat

ROOTS = frozenset(("apex", "system", "system_ext", "vendor"))


def inventory(root):
    entries = {}
    total = 0
    for line in (root / "manifest.txt").read_text().splitlines():
        fields = line.split()
        if len(fields) < 3 or fields[0] != "file":
            continue
        path = PurePosixPath(fields[1])
        if len(path.parts) < 3 or path.parts[1] not in ROOTS:
            continue
        if (not path.is_absolute() or ".." in path.parts or str(path) != fields[1]
                or not re.fullmatch(r"[a-f0-9]{64}", fields[2]) or path in entries):
            raise ValueError("invalid public manifest entry")
        file = root.joinpath(*path.parts[1:])
        metadata = file.lstat()
        if not stat.S_ISREG(metadata.st_mode) or file.resolve() != file:
            raise ValueError("public projection is not a regular file")
        entries[path] = fields[2], metadata
        total += metadata.st_size
    if not entries:
        raise ValueError("missing public manifest entries")
    return entries, total


def compare(session):
    system, system_bytes = inventory(session / "session")
    app, app_bytes = inventory(session / "app-session")
    common = system.keys() & app.keys()
    observed = Counter(same_declared_digest=0, common_bytes=0, same_inode=0, distinct_inode=0)
    changed = []
    for name in sorted(common):
        digest_a, a = system[name]
        digest_b, b = app[name]
        if digest_a != digest_b:
            changed.append(str(name))
            continue
        if a.st_size != b.st_size:
            raise ValueError("equal declared digest with different file length")
        observed["same_declared_digest"] += 1
        observed["common_bytes"] += a.st_size
        observed["same_inode" if (a.st_dev, a.st_ino) == (b.st_dev, b.st_ino)
                 else "distinct_inode"] += 1
    return dict(system_files=len(system), system_bytes=system_bytes, app_files=len(app),
                app_bytes=app_bytes, common_paths=len(common), changed=changed, **observed)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("session", type=Path, help="archived own Counter Q generation")
    args = parser.parse_args()
    print(json.dumps(compare(args.session.resolve(strict=True)), sort_keys=True))
