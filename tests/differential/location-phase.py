"""Compare the phase-600 location callback and main-thread continuation with API 35."""
import argparse
from pathlib import Path
import re

PHASE = "PhaseThirdPartyAppsCanStart"
LOCATION = "OnBootPhase_600_com.android.server.location.LocationManagerService$Lifecycle"
NEXT = "OnBootPhase_600_com.android.server.timezonedetector.TimeZoneDetectorService$Lifecycle"


def check(log):
    # TimingsTraceAndSlog closes spans even on a throw. Require the next callbacks.
    expected = [("D", PHASE), ("D", LOCATION), ("V", LOCATION), ("D", NEXT),
                ("V", NEXT), ("V", PHASE), ("D", "StartNetworkStack")]
    seen = []
    main = None
    for line in log.read_text().splitlines():
        match = re.search(r"\s(\d+)\s+(\d+) ([DV]) SystemServerTiming: (\S+)(.*)$", line)
        if not match or match[4] not in (PHASE, LOCATION, NEXT, "StartNetworkStack"):
            continue
        pid, tid, level, name, suffix = match.groups()
        if pid != tid or main not in (None, pid):
            raise ValueError(f"{log}: inconsistent main thread")
        main = pid
        if not re.fullmatch(r" took to complete: \d+ms" if level == "V" else "", suffix):
            raise ValueError(f"{log}: malformed timing")
        seen.append((level, name))
        if name == "StartNetworkStack":
            break
    if seen != expected:
        raise ValueError(f"{log}: unexpected phase 600 sequence: {seen}")
    print(log, len(seen), "events through StartNetworkStack")


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("reference", type=Path)
parser.add_argument("hosted", type=Path)
args = parser.parse_args()
check(args.reference)
check(args.hosted / "managed.stderr")
