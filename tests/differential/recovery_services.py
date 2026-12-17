"""Summarize complete Counter sessions, without exporting stack arguments."""
from collections import Counter
from datetime import datetime
import json
from pathlib import Path
import re
import sys


def summarize(path):
    threads = {}
    callers = Counter()
    missing = 0
    events = {}
    duplicates = []
    for line in path.read_text(errors="replace").splitlines():
        fields = line.split(None, 6)
        if len(fields) != 7 or not fields[2].isdigit() or not fields[3].isdigit():
            continue
        date, stamp, pid, tid, level, tag, message = fields
        if tag == "KeyStoreAuthorization:":
            key = (pid, tid)
            if "NullPointerException" in message and "IKeystoreAuthorization.onDeviceUnlocked" in message:
                missing += 1
            if "onDeviceUnlocked(KeyStoreAuthorization.java:94)" in message:
                if key in threads:
                    callers["unknown"] += 1
                threads[key] = True
            elif key in threads and message.startswith("at "):
                del threads[key]
                callers[next((name for name in ("TrustManagerService", "LockSettingsService")
                              if "." + name + "." in message), "unknown")] += 1
        match = re.fullmatch(r"(ssm.onUnlockedUser-0_com.android.server.healthconnect\.)?HealthConnectManagerService took to complete: (\d+)ms", message)
        if match:
            events["unlock" if match[1] else "start"] = (tid, int(match[2]), date, stamp)
        if tag == "SQLiteLog:" and "duplicate column name:" in message:
            duplicates.append((tid, date, stamp))
    callers["unknown"] += len(threads)
    result = dict(session=str(path.parent.parent.relative_to(path.parents[4])),
                  callers=dict(callers), null_authorization=missing, duplicate_columns=len(duplicates),
                  sql_threads=sorted({d[0] for d in duplicates}))
    for key, (tid, ms, date, stamp) in events.items():
        result[key + "_ms"] = ms
        result[key + "_thread"] = tid
        if key == "unlock" and duplicates:
            def when(day, time):
                return datetime.strptime("2000-" + day + " " + time, "%Y-%m-%d %H:%M:%S.%f")
            delta = when(*duplicates[0][1:]) - when(date, stamp)
            result["first_sql_after_unlock_ms"] = round(delta.total_seconds() * 1000)
    return result


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        for path in sorted(Path(arg).glob("*/[0-9]/logs/managed.stderr")):
            if (path.parents[1] / "exit.txt").read_text().strip() == "0":
                print(json.dumps(summarize(path)))
