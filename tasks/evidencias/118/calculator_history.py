"""AET-149 build 42: read-only inspection of the calculator history.

Copies the installed app's database, WAL and index into a private temporary
directory and reads the copy, so the inspection never takes the app's locks
or rewrites its volume. Inspection evidence, distinct from the UI battery.
"""
import os
import shutil
import sqlite3
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
DATABASES = os.path.join(ROOT, "target/differential/installed-org.fossify.math/volume/data/data/org.fossify.math/databases")
EXPECTED = [("7+8", "15"), ("9×8", "72")]


def main():
    with tempfile.TemporaryDirectory() as private:
        for name in ("calculator.db", "calculator.db-wal", "calculator.db-shm"):
            source = os.path.join(DATABASES, name)
            if os.path.lexists(source):
                if os.path.islink(source) or not os.path.isfile(source):
                    raise SystemExit(f"history: {name} is not a regular file")
                shutil.copyfile(source, os.path.join(private, name))
        with sqlite3.connect(os.path.join(private, "calculator.db")) as db:
            check = db.execute("PRAGMA integrity_check").fetchone()[0]
            rows = db.execute("SELECT formula, result FROM history ORDER BY id").fetchall()
    print(f"history integrity={check} rows={len(rows)} last={rows[-2:]}")
    if check != "ok" or rows[-2:] != EXPECTED:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
