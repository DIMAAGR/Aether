"""Reconcile the hosted user and storage observations without reading private records."""
import csv
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
RUNS = HERE.parents[1] / "target/differential"
EVIDENCE = HERE.parents[1] / "tasks/evidencias"

# Only compare timestamps from the same log after Android's timezone switch.
STAGES = (
    ("phase600", "SystemServiceManager: Starting phase 600"),
    ("phase1000", "SystemServiceManager: Starting phase 1000"),
    ("locked", "ActivityManager: User 0 state changed from BOOTING to RUNNING_LOCKED"),
    ("ce", "LockSettingsService: Unlocked CE storage for unsecured user 0"),
    ("prepare", "SystemServerTiming: prepareUserData-0 took to complete:"),
    ("reconcile", "SystemServerTiming: reconcileAppsData-0 took to complete:"),
    ("unlocking", "ActivityManager: User 0 state changed from RUNNING_LOCKED to RUNNING_UNLOCKING"),
    ("unlocked", "ActivityManager: User 0 state changed from RUNNING_UNLOCKING to RUNNING_UNLOCKED"),
)


def timeline(log):
    times = {}
    for name, marker in STAGES:
        matches = re.findall(r"^\S+ (\d+):(\d+):(\d+)\.(\d+) +\d+ +\d+ [DIV] "
                             + re.escape(marker) + r"(?= |$)", log, re.M)
        if len(matches) > 1:
            raise ValueError(f"ambiguous marker {name}")
        if matches:
            h, m, s, ms = map(int, matches[0])
            times[name] = ((h * 60 + m) * 60 + s) * 1000 + ms
    return times


def observe(record, directory):
    def read(name):
        path = directory / name
        return path.read_text(errors="replace") if path.exists() else ""

    server = read("managed.stderr")
    times = timeline(server)
    vold = read("vold.stderr")
    shell = read("installer.stdout").splitlines()
    prepared = "vold: prepareUserStorage internal CE user 0, layout verified" in vold.splitlines()
    resolved = "PackageManager resolved dev.aether.activityprobe/.ProbeActivity uid=10009" in shell
    reported = any(line.startswith("user 0 unlocked=true ") for line in shell)
    denied = any(line.endswith(": user locked and component unavailable") for line in shell)
    result = dict(run=record["run"], mode=record["mode"], gate=record["gate"],
                  session_exit=record["exit"], **{name: int(name in times) for name, _ in STAGES},
                  vold_prepared=int(prepared), shell_unlocked=int(reported), resolved=int(resolved),
                  locked_denial=int(denied), authorization_warning=int(
                      "KeyStoreAuthorization: Can not connect to keystore" in server))
    for start, end in (("phase600", "phase1000"), ("phase1000", "unlocked"), ("ce", "unlocked")):
        result[start + "_to_" + end + "_ms"] = (
            times[end] - times[start] if start in times and end in times
            and record["clock_gap"] == "0" and times[end] >= times[start] else "-")
    # An incomplete trace is never promoted, even if some transitions happened.
    if record["gate"] == "normal":
        if (len(times) != len(STAGES) or list(times.values()) != sorted(times.values())
                or not (prepared and reported and resolved) or denied or record["events"] != "7"):
            raise ValueError(f'incomplete user projection {record["run"]}')
    elif record["gate"] in ("locked", "transient"):
        if (set(times) != {"phase600"} or prepared or reported or resolved
                or not denied or record["events"] != "0"):
            raise ValueError(f'inconsistent blocked control {record["run"]}')
    elif record["gate"] != "failed":
        raise ValueError("unknown campaign verdict")
    return result


def main():
    seen = set()
    writer = None
    for suffix, expected in (("", 40), ("-profile", 4), ("-repeat", 5)):
        with (EVIDENCE / f"119-ab{suffix}.tsv").open() as stream:
            records = list(csv.DictReader(stream, delimiter="\t"))
        if len(records) != expected:
            raise ValueError("incomplete series")
        for record in records:
            run = record["run"]
            if not re.fullmatch("[0-9a-f]{8}", run) or run in seen:
                raise ValueError("invalid or repeated run")
            seen.add(run)
            directory = RUNS / ("aet-030-window-manager-verified-" + run)
            if not (directory / "managed.stderr").is_file():
                raise FileNotFoundError(directory)
            row = observe(record, directory)
            if writer is None:
                writer = csv.DictWriter(sys.stdout, row.keys(), delimiter="\t", lineterminator="\n")
                writer.writeheader()
            writer.writerow(row)


if __name__ == "__main__":
    main()
