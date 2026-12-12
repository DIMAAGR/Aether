#!/usr/bin/env python3
"""Compare a fresh SystemServer Watchlist database with Android's SQLite VFS."""
import argparse
from pathlib import Path
import re
import shlex
import sqlite3
import sys
import subprocess

HERE = Path(__file__).resolve().parent
# WatchlistReportDbHelper.java, android-15.0.0_r1.
DDL = "CREATE TABLE records(app_digest BLOB,cnc_domain TEXT,timestamp INTEGER DEFAULT 0 )"
QUERY = "PRAGMA integrity_check; PRAGMA user_version; SELECT sql FROM sqlite_master WHERE name='records';"


def compare(logs):
    log = (logs / "managed.stderr").read_text()
    start = log.index("WatchlistLoggingHandler: Start aggregating watchlist records.")
    log.index("WatchlistLoggingHandler: Milliseconds spent on tryAggregateRecords()", start)
    db = logs.resolve() / "installd-data/system/watchlist_report.db"
    journal = db.with_name(db.name + "-journal")
    if journal.exists() and journal.stat().st_size:
        raise RuntimeError("unsettled Watchlist journal")
    with sqlite3.connect(db.as_uri() + "?mode=ro", uri=True) as connection:
        actual = [str(connection.execute(q).fetchone()[0]) for q in QUERY.split(";") if q.strip()]

    subprocess.run([HERE / "reference.sh", "check"], check=True)
    serial = subprocess.check_output([HERE / "reference.sh", "serial"], text=True).strip()
    sql = ("PRAGMA synchronous=FULL; PRAGMA journal_mode=TRUNCATE; BEGIN; "
           + DDL + "; PRAGMA user_version=2; COMMIT; " + QUERY)
    command = """
set -eu
d=$(mktemp -d /data/local/tmp/aether-watchlist.XXXXXXXX)
trap 'rm -f "$d/watchlist_report.db" "$d/watchlist_report.db-journal"; rmdir "$d"' EXIT
echo "$d"
strace -yy -e trace=openat,fdatasync,fsync,close sqlite3 "$d/watchlist_report.db" """ + shlex.quote(sql)
    result = subprocess.run(["adb", "-s", serial, "shell", "-T", command],
                            capture_output=True, text=True, timeout=30)
    print(result.stdout, end="")
    print(result.stderr, end="", file=sys.stderr)
    result.check_returncode()
    root, mode, *expected = result.stdout.splitlines()
    if mode != "truncate" or expected != ["ok", "2", DDL] or actual != expected:
        raise RuntimeError(f"Watchlist mismatch: {actual!r}, Android={expected!r}")
    name = re.escape(root)
    trace = result.stderr
    sequence = [
        rf"fdatasync\(\d+<{name}/watchlist_report.db-journal>\)\s+= 0",
        rf'openat\(AT_FDCWD, "{name}", O_RDONLY\|O_CLOEXEC\)\s+= (\d+)<{name}>',
        rf"fdatasync\(FD<{name}>\)\s+= 0",
        rf"close\(FD<{name}>\)\s+= 0",
        rf"fdatasync\(\d+<{name}/watchlist_report.db>\)\s+= 0",
    ]
    fd = ""
    for pattern in sequence:
        match = re.search(pattern.replace("FD<", fd + "<"), trace)
        if not match:
            raise RuntimeError(f"Android SQLite sync sequence: missing {pattern}")
        if match.groups():
            fd = match.group(1)
        trace = trace[match.end():]
    print("Watchlist: Android directory sync and close, matching schema v2, integrity ok")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("logs", type=Path)
    compare(parser.parse_args().logs)
