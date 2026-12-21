"""Read-only replay of the Calculator navigation, owner and retirement evidence.

This checks a subset of D's contracts. It never starts a session or marks D complete.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

from calculator_navigation import batch, script_for, verify
from donos_g11 import check_bench

CASES = ("menu", "visit", "settings", "about")


def recorded_session(path):
    names = [Path(match[1]) for line in (path / "stdout.log").read_text().splitlines()
             if (match := batch.SESSION.fullmatch(line.strip()))]
    if len(names) != 1:
        raise ValueError("expected exactly one named Calculator session")
    original, = names
    archived = path / original.name
    if archived.exists() and original.exists():
        raise ValueError("ambiguous archived and original sessions")
    session = archived if archived.exists() else original
    if not session.is_dir():
        raise batch.Blocked("session evidence unavailable")
    if session.is_symlink():
        raise ValueError("linked session evidence")
    return session


def check(path, build, binary_digest):
    """Raise on an unexpected outcome, or Blocked for missing provenance."""
    # Keep ADR 084 decisive even if a case has other outstanding prerequisites.
    fatal = batch.fatal(path)
    if fatal:
        details = ", ".join(f"{category} ({file}:{line})" for category, file, line in fatal)
        raise ValueError(details)
    if not path.is_dir() or not (path / "exit.txt").is_file():
        raise batch.Blocked("case or exit status unavailable")
    if (path / "exit.txt").read_text().strip() != "0":
        if batch.screen_locked(path):
            raise batch.Blocked("screen locked during presentation")
        raise ValueError("unexpected Calculator exit")
    session = recorded_session(path)
    if batch.screen_locked(path):
        raise batch.Blocked("screen locked during presentation")
    verify(session, path.name)
    lines = (session / "preview.stdout").read_text().splitlines()
    if (lines.count("close sent") != 1 or not lines or lines[-1] != "revoked"
            or not any(re.fullmatch(r"presented=1 time=[0-9.]+", line) for line in lines)
            or any(line.startswith("script failure=") for line in lines)):
        raise ValueError("missing presentation or orderly revocation")
    files = ("argv.json", "cli.pid", "binary.sha256", "script.sha256", "version.stdout",
             "version.stderr", "version.exit")
    if not all((path / name).is_file() for name in files):
        raise batch.Blocked("navigation passed, independent launch provenance unavailable")
    expected_args = ["run", "org.fossify.math", "--regime", "quickcore", "-l", "--hold", "25"]
    args = json.loads((path / "argv.json").read_text())
    if args[1:] != expected_args or Path(args[0]).name != "aether":
        raise ValueError("unexpected launch arguments")
    version = (path / "version.stdout").read_text().strip()
    if ((path / "version.exit").read_text().strip() != "0"
            or not re.fullmatch(rf"aether \d+\.\d+\.\d+ \(build {build}\)", version)):
        raise ValueError("unexpected recorded build")
    if (path / "binary.sha256").read_text().strip() != binary_digest:
        raise ValueError("binary differs from the pinned digest")
    if (path / "script.sha256").read_text().strip() != hashlib.sha256(script_for(path.name).read_bytes()).hexdigest():
        raise ValueError("navigation fixture differs from the recorded script")
    pid = int((path / "cli.pid").read_text())
    plan = json.loads((session / "regime.json").read_text())
    if plan["regime"] != "quickcore":
        raise ValueError("unexpected regime")
    events = [json.loads(line) for line in (session / "activation.jsonl").read_text().splitlines()]
    app, = [row["pid"] for row in events if row["event"] == "activity.spawn"]
    check_bench(session, plan, pid, app, build)
    return session.name


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lot", type=Path, help="existing aet-169 navigation lot")
    parser.add_argument("--case", action="append", choices=CASES)
    parser.add_argument("--build", type=int, required=True)
    parser.add_argument("--binary-sha256", required=True, help="independently pinned digest of the audit binary")
    args = parser.parse_args()
    if args.build < 90 or not re.fullmatch(r"[0-9a-f]{64}", args.binary_sha256):
        parser.error("expected build >= 90 and a pinned SHA256")
    exit_code = 0
    for case in dict.fromkeys(args.case or CASES):
        try:
            session = check(args.lot / case, args.build, args.binary_sha256)
        except batch.Blocked as error:
            print(json.dumps(dict(case=case, status="BLOCKED", reason=str(error))))
            if not exit_code:
                exit_code = 3
        except (ValueError, TypeError, OSError, KeyError, IndexError) as error:
            print(json.dumps(dict(case=case, status="FAILED", reason=str(error))))
            exit_code = 1
        else:
            print(json.dumps(dict(case=case, status="APPROVED", session=session)))
    print("Only navigation, observed core owner, and recorded withdrawal checked. Full D remains pending.")
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
