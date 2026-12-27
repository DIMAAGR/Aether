"""Storage for disposable test outputs only. Installations and caches live outside."""
from datetime import datetime, timezone
import atexit
import errno
import fcntl
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

LIMIT = 10
GROUPS = ("m00", "m05", "m06", "aet073", "aet074", "aet082", "aet050", "aet078", "aet062", "aet118", "aet142", "aet-169")
ENDED = ("session.readiness.withdrawn", "worker.authority.already_exited.reaped",
         "worker.authority.kill_requested.reaped", "session.core.collected")
LEGACY = re.compile(r"m05-suite-([0-9a-f]{10})")
# Batches made by hand carry a name in place of the run key. They rotate too.
DATED = re.compile(r"[0-9]{8}-[0-9]{6}-([0-9A-Za-z][0-9A-Za-z._-]*)")
ROOT = Path(__file__).resolve().parents[2] / "target/differential"


def folders(root):
    if root.resolve() != root.absolute():
        raise ValueError("unsafe suite root")
    for parent in (root / "suites", *(root / "suites" / g for g in GROUPS)):
        parent.mkdir(mode=0o700, exist_ok=True)
        if parent.is_symlink():
            raise ValueError("unsafe suite directory")
    return [root / "suites" / g for g in GROUPS]


def destination(root, group, key, timestamp=None):
    if group not in GROUPS or not re.fullmatch("[a-f0-9]{10}", key):
        raise ValueError("unknown group or run")
    folders(root)
    date = datetime.fromtimestamp(timestamp, timezone.utc) if timestamp else datetime.now(timezone.utc)
    return root / "suites" / group / (date.strftime("%Y%m%d-%H%M%S-") + key)


def runs(root):
    entries = []
    suites = root / "suites"
    groups = sorted(suites.iterdir()) if suites.is_dir() and not suites.is_symlink() else []
    for parent in [root, *(g for g in groups if g.name != ".expired")]:
        if parent.is_symlink() or not parent.is_dir() or parent.resolve() != parent.absolute():
            continue
        pattern = LEGACY if parent == root else DATED
        for path in parent.iterdir():
            if pattern.fullmatch(path.name) and not path.is_symlink() and path.is_dir():
                stat = path.stat()
                entries.append((getattr(stat, "st_birthtime", stat.st_ctime), path))
    return [p for _, p in sorted(entries, reverse=True)]


def last(path):
    if path.is_symlink() or not path.is_file():
        return {}
    try:
        with path.open("rb") as stream:
            stream.seek(max(0, path.stat().st_size - 4096))
            row = json.loads(stream.readlines()[-1])
            return row if isinstance(row, dict) else {}
    except (IndexError, ValueError):
        return {}


def finished(path):
    return last(path / "events.jsonl").get("done") is True and (path / "results.jsonl").is_file()


def abandoned(path):
    """A batch without an end that nothing has written to for a day, or for an hour when a script made it by hand."""
    events = path / "events.jsonl"
    if events.is_file():
        return not finished(path) and time.time() - events.stat().st_mtime > 86400
    stamp = max(p.lstat().st_mtime for p in (path, *path.iterdir()))
    return time.time() - stamp > 3600


def failures(root):
    for folder in runs(root):
        if not finished(folder):
            continue
        rows = [json.loads(line) for line in (folder / "results.jsonl").read_text().splitlines()]
        if any(row["name"].startswith("v6-") for row in rows):
            return [row["name"] for row in rows if row["status"] in ("FAILED", "BLOCKED")]
    return []


def discard(old):
    """Dispose a completed sandbox clone. Never touch shared file modes or follow links."""
    try:
        shutil.rmtree(old)
    except PermissionError:
        # Cloned APEX directories are deliberately read-only. Only the
        # disposable directory inode, never its hard-linked payload, may
        # need owner write to unlink children during teardown.
        fd = os.open(old, os.O_DIRECTORY | os.O_NOFOLLOW)
        try:
            for _, _, _, sub in os.fwalk(".", dir_fd=fd, follow_symlinks=False):
                info = os.fstat(sub)
                if info.st_uid == os.getuid() and not info.st_mode & 0o200:
                    os.fchmod(sub, (info.st_mode & 0o777) | 0o200)
        finally:
            os.close(fd)
        shutil.rmtree(old)


def prune(root, completed=None):
    if root.resolve() != root.absolute() or (root / "suites").is_symlink():
        raise ValueError("unsafe group")
    if not shutil.rmtree.avoids_symlink_attacks:
        raise OSError("safe recursive removal unavailable")
    with open(root / "suites/.retention", "a", opener=lambda path, flags:
              os.open(path, flags | os.O_NOFOLLOW, 0o600)) as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if completed is not None:
            collect(root, completed)
        # Every batch counts. One still in use is the only one that stays past the limit.
        old_runs = [p for p in runs(root) if p.parent != root][LIMIT:]
        # Interrupted deletes stay outside discovery and are retried under the same lock.
        trash = root / "suites/.expired"
        trash.mkdir(mode=0o700, exist_ok=True)
        if trash.is_symlink():
            raise ValueError("unsafe trash")
        for old in (p for p in old_runs if finished(p) or abandoned(p)):
            old.rename(trash / old.name)
        for old in trash.iterdir():
            if DATED.fullmatch(old.name) and old.is_dir() and not old.is_symlink():
                discard(old)


def close(directory):
    """Mark the end of a batch made by a script, passed or not, and apply the limits."""
    if not directory.is_dir():
        return
    (directory / "results.jsonl").touch()
    (directory / "events.jsonl").write_text('{"done": true}\n')
    root = directory.parents[2]
    try:
        prune(root)
        prune_sessions(root)
    except (OSError, ValueError) as exc:
        print("Retenção pendente", exc, file=sys.stderr)


def rotate(directory):
    """Close this batch when the script that makes it exits."""
    atexit.register(close, directory)


def complete(directory):
    if directory.parent.parent != ROOT / "suites" or directory.parent.name not in GROUPS:
        return
    try:
        prune(ROOT, directory)
        prune_sessions(ROOT)
    except (OSError, ValueError) as exc:
        print("Retenção pendente", exc, file=sys.stderr)


def collect(root, folder):
    """Move only supervised outputs referenced by this batch after all consumers exit."""
    prefix = ("evidência " + str(root) + "/activity-").encode()
    for pattern in ("*/stdout.log", "*/*/stdout.log"):
        for file in folder.glob(pattern):
            if file.resolve() != file.absolute() or not file.is_file():
                continue
            with file.open("rb") as stream:
                for line in stream:
                    if not line.startswith((b"target/differential/", prefix)):
                        continue
                    match = re.fullmatch(rb"target/differential/(aet-030-window-manager-verified-[a-f0-9]{8})", line.strip())
                    if match:
                        name = match[1].decode()
                    elif line.startswith(prefix):
                        name = line.strip().split(b"/")[-1].decode()
                        if not re.fullmatch("activity-[a-f0-9]{32}", name):
                            continue
                    else:
                        continue
                    src = root / name
                    dest = file.parent / name
                    if src.is_symlink() or not src.is_dir() or os.path.lexists(dest):
                        continue
                    if last(src / "activation.jsonl").get("event") in ENDED:
                        src.rename(dest)


def old_sessions(root):
    """Loose sessions past the newest ones, finished or not. Only use holds one back."""
    entries = []
    for path in root.iterdir():
        if re.fullmatch("activity-[0-9a-f]{32}", path.name) and path.is_dir() and not path.is_symlink():
            stat = path.stat()
            # The journal is written until the end, and nobody else touches it.
            # By its start, a long session would be gone as soon as it ends.
            journal = path / "activation.jsonl"
            when = (journal.stat().st_mtime if journal.is_file() and not journal.is_symlink()
                    else getattr(stat, "st_birthtime", stat.st_ctime))
            entries.append((when, path))
    return [path for _, path in sorted(entries, reverse=True)][LIMIT:]


def in_use(path):
    """Whether a process still has the session or one of its logs open."""
    if last(path / "activation.jsonl").get("event") in ENDED:
        return False
    try:
        found = subprocess.run(["/usr/sbin/lsof", "-t", "+d", str(path)], stdin=subprocess.DEVNULL,
                               capture_output=True, timeout=10)
    except (OSError, subprocess.TimeoutExpired):
        return True
    return bool(found.stdout.strip()) or found.returncode not in (0, 1)


def prune_sessions(root):
    if root.resolve() != root.absolute() or not shutil.rmtree.avoids_symlink_attacks:
        raise ValueError("unsafe root")
    (root / "suites").mkdir(mode=0o700, exist_ok=True)
    with open(root / "suites/.retention", "a", opener=lambda path, flags:
              os.open(path, flags | os.O_NOFOLLOW, 0o600)) as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        # A batch takes its own sessions when it ends, and applies the limit then.
        if any(not finished(p) and not abandoned(p) for p in runs(root) if p.parent != root):
            return 0
        old = [path for path in old_sessions(root) if not in_use(path)]
        for path in old:
            try:
                discard(path)
            except OSError as error:
                if error.errno != errno.ENOTEMPTY:
                    raise
                discard(path)  # An open Finder window writes .DS_Store meanwhile.
        return len(old)


def migrate(root):
    for path in runs(root):
        if path.parent != root or not finished(path):
            continue
        with (path / "results.jsonl").open() as f:
            rows = list(map(json.loads, f))
        names = {r["name"] for r in rows}
        group = "m05"
        if names == {"M00"}:
            group = "m00"
        elif any("M06" in r["component"] or r["name"].startswith(("m06-", "v6-")) for r in rows):
            group = "m06"
        elif any(r["component"] in ("F-Droid", "AOSP") for r in rows):
            group = "aet118"
        elif any("AET-073" in r["component"] for r in rows):
            group = "aet073"
        stat = path.stat()
        dest = destination(root, group, LEGACY.fullmatch(path.name)[1], getattr(stat, "st_birthtime", stat.st_ctime))
        if not os.path.lexists(dest):
            path.rename(dest)
            collect(root, dest)
    folders(root)
    prune(root)


if __name__ == "__main__":
    if sys.argv[1:] == ["--migrate"]:
        migrate(ROOT)
    elif sys.argv[1:] == ["--sessions"]:
        print(prune_sessions(ROOT), "sessions removed")
    elif sys.argv[1:] == ["--sessions", "--preview"]:
        print(*(p.name for p in old_sessions(ROOT)), sep="\n")
    else:
        sys.exit("suite_store.py --migrate | --sessions [--preview]")
