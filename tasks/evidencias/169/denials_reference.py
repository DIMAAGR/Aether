"""Ordinary own package reference for denied Location/DropBox/UsageStats SDK reads."""
import re
import secrets
import sys

from probe_apk import ROOT, batch, instrument, suite_store

PACKAGE = "dev.aether.probes.permissionedservices"
PREFIX = "INSTRUMENTATION_RESULT: denials="
FIELDS = ("package", "pid", "uid", "contextUid", "target", "permissions", "before", "after",
          "location", "dropbox", "usage", "repeat")


def check_fatal(text):
    if any(pattern.search(line.encode()) for line in text.splitlines() for _, pattern in batch.FATAL):
        raise ValueError("fatal own instrumentation log")


def validate(output):
    check_fatal(output)
    lines = output.splitlines()
    results = [line for line in lines if line.startswith("INSTRUMENTATION_RESULT:")]
    codes = [line for line in lines if line.startswith("INSTRUMENTATION_CODE:")]
    if (len(results) != 1 or not results[0].startswith(PREFIX) or codes != ["INSTRUMENTATION_CODE: -1"]
            or lines.index(results[0]) >= lines.index(codes[0])
            or any(line.startswith(("INSTRUMENTATION_FAILED", "INSTRUMENTATION_ABORTED")) for line in lines)):
        raise ValueError("missing or failed instrumentation")
    fields = [part.split("=", 1) for part in results[0][len(PREFIX):].split("|")]
    if any(len(part) != 2 for part in fields) or tuple(k for k, _ in fields) != FIELDS:
        raise ValueError("unexpected result fields")
    row = dict(fields)
    if row["package"] != PACKAGE or not all(re.fullmatch(r"[0-9]+", row[k]) for k in ("pid", "uid", "contextUid")):
        raise ValueError("unexpected app identity")
    if int(row["pid"]) <= 0 or not 10000 <= int(row["uid"]) < 20000 or row["uid"] != row["contextUid"]:
        raise ValueError("unexpected app uid/pid")
    if row["before"] not in ("1", "3") or row["before"] != row["after"]:
        raise ValueError("usage app op not denied or changed")
    if (row["target"], row["permissions"], row["location"], row["dropbox"], row["usage"], row["repeat"]) != (
            "35", "denied", "denied", "denied", "empty", "true"):
        raise ValueError("SDK denial contract differs")
    return row


def exercise(path, run, adb, component):
    report = validate(run("probe", *adb, "shell", "am", "instrument", "-w", component))
    check_fatal(run("own-log", *adb, "shell", "logcat", "--pid=" + report["pid"], "-d", "-v", "threadtime"))


def collect(path):
    (path.parent / ".keep").write_text("AET-169 own SDK permission-denial reference\n")
    instrument(path, ROOT / "tests/fixtures/quickcore/permissioned-services", PACKAGE,
               "PermissionedServicesProbe", validate, exercise=exercise)


if __name__ == "__main__":
    lot = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    sys.exit(batch.run([[batch.Case("permissioned-services", "AET-169", "Own read-only SDK denial queries", collect)]], lot, workers=1))
