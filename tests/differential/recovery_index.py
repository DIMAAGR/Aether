"""AET-138. Only a fresh signed Counter fixture, with no APK process or real keys."""
import fcntl
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import uuid
from contextlib import closing, contextmanager

from m05_suite import FLAGS, ROOT, WORK, custody, install_visual, prepare, require

PROFILE = (*FLAGS, "RECOVERY_INDEX")
# SQLite v7 UserMetadataEntry column order from RecoverableKeyStoreDbHelper.
# Terminate without SQLite cleanup, leaving both a commit and an unfinished edit.
CRASH = """
import os, sqlite3, sys
os.umask(0o077)
db = sqlite3.connect(sys.argv[1])
db.execute('PRAGMA wal_autocheckpoint=0')
db.execute('DELETE FROM user_metadata')
db.execute('INSERT INTO user_metadata VALUES(NULL, 0, 41, ?, 0)', (int(sys.argv[2]),))
db.execute('INSERT INTO user_metadata VALUES(NULL, 10, 71, 943, 0)')
db.commit()
db.execute('DELETE FROM user_metadata')
os._exit(42)
"""


@contextmanager
def offline(store, owner):
    root = store / "data"
    db = root / "system/recoverablekeystore.db"
    require(db.resolve() == db and custody(store) == owner, "foreign fixture")
    fd = os.open(root, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        for suffix in ("", "-wal", "-shm"):
            file = Path(str(db) + suffix)
            if suffix and not os.path.lexists(file):
                continue  # SQLite can discard both files on clean shutdown.
            require(file.resolve() == file and file.is_file() and file.stat().st_nlink == 1
                    and file.stat().st_size < 8 << 20, "unsafe or missing sidecar")
        yield db
    finally:
        os.close(fd)


def rows(db, *, base_only=False):
    with tempfile.TemporaryDirectory() as directory:
        clone = Path(directory) / db.name
        shutil.copyfile(db, clone)
        if not base_only and Path(str(db) + "-wal").is_file():
            shutil.copyfile(str(db) + "-wal", str(clone) + "-wal")
        with closing(sqlite3.connect(clone)) as conn:
            for query, expected in (("integrity_check", "ok"), ("user_version", 7), ("journal_mode", "wal")):
                require(conn.execute("PRAGMA " + query).fetchall() == [(expected,)], query)
            require(conn.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone() == (0, 0, 0),
                    "checkpoint failed")
        with closing(sqlite3.connect(clone)) as conn:
            return [r[1:] for r in conn.execute("SELECT * FROM user_metadata ORDER BY 2")]


def check_logs(logs):
    text = (logs / "managed.stderr").read_text(errors="replace")
    require("recovery-index: mapped shared bytes=32768" in text and "recovery-index: rejected" not in text
            and "CleanupManager.verifyKnownUsers(" not in text and "SQLiteLog: (5386)" not in text,
            f"recovery index unavailable in {logs}")


def main():
    digest, = [line.split()[0] for line in (ROOT / "tests/fixtures/visual-probes/signed.lock")
               .read_text().splitlines() if line.split()[1] == "counter.apk"]
    key = uuid.uuid4().hex[:10]
    store = WORK / f"m06-counter-{key}"
    batch = WORK / f"recovery-{key}"
    batch.mkdir(mode=0o700)
    print(batch, flush=True)
    check_logs(install_visual(batch / "install", "counter", digest, key, flags=PROFILE))
    exercise(batch, store, digest)


def exercise(batch, store, digest):
    owner = custody(store)
    serial = -1
    for stage in ("discover", "retain", "replace"):
        if stage == "replace":
            serial += 1
        with offline(store, owner) as db:
            if stage == "discover":
                require(not rows(db), "unexpected existing users")
            # SQLite on Darwin has no guest metadata. For newly created fixture
            # files only, use the same identity as the Android-created database.
            label = "aether.android.inode"
            identity = subprocess.check_output(["/usr/bin/xattr", "-ps", label, db]).strip()
            require(identity == b"1000 1000 660 u:object_r:system_data_file:s0", "unexpected owner")
            missing = [p for p in (Path(str(db) + "-wal"), Path(str(db) + "-shm")) if not p.exists()]
            result = subprocess.run([sys.executable, "-c", CRASH, db, str(serial)], timeout=10)
            require(result.returncode == 42 and rows(db) == [(0, 41, serial, 0), (10, 71, 943, 0)]
                    and rows(db, base_only=True) != rows(db), "missing WAL-only commit")
            for file in missing:
                require(file.resolve() == file and file.is_file() and file.stat().st_nlink == 1
                        and not file.stat().st_mode & 0o077, "unsafe fixture file")
                subprocess.run(["/usr/bin/xattr", "-ws", label, identity.decode(), file], check=True)
        path = batch / stage
        prepare(path, store, WORK / "visual-probes/ref-m05-close4", digest, flags=PROFILE)
        for case in path.iterdir():
            check_logs(case / "logs")
        with offline(store, owner) as db:
            row, = rows(db)
            if stage == "discover":
                serial = row[2]
                require(serial >= 0, "missing real user serial")
            if stage == "replace":
                serial -= 1
            require(row == (0, None if stage == "replace" else 41, serial, 0),
                    f"{stage} reconciliation mismatch {row}")
        print(json.dumps(dict(stage=stage, sessions=len(list(path.iterdir())), integrity="ok",
                              checkpoint=True, removed_absent=True, generation=row[1])), flush=True)


if __name__ == "__main__":
    main()
