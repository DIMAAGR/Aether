"""Exercise the actual bundle with local stages and both Core projections."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def main(app, stage):
    subprocess.run(["codesign", "--verify", "--strict", "--deep", app], check=True)
    binary = app / "Contents/MacOS/aether-traces"

    def check(path, expected):
        result = subprocess.run([binary, "--check", path], capture_output=True, text=True, timeout=15)
        if expected is None:
            if result.returncode != 1:
                raise RuntimeError("invalid input was not rejected")
        elif result.returncode or not result.stdout.startswith(expected):
            raise RuntimeError(f"failed capture check for {expected}")
        else:
            print(result.stdout.strip())

    check(stage, "stages rows=")
    with tempfile.TemporaryDirectory(prefix="aether-traces-") as tmp:
        path = Path(tmp) / "capture.json"
        header = dict(v=2, pid=3, session="1", generation="4", process="5", mode="Detailed",
                      closed=True, expired=False, fragmented=False, discarded="0",
                      loss={"full": "0", "invalid": "0", "depth": "0", "disconnected": "0"})
        site = dict(name="session.apex", module="test", file="test.rs", line=123,
                    exclusive_ns="20", bytes="182")
        event = dict(site, start_ns="9876543210987654321", end_ns="9876543210987654341",
                     inclusive_ns="20", cpu_ns="2", wait_ns=None, critical_ns="10",
                     allocations="3", thread="7", trace="33", span="1", parent=None,
                     outcome="Panicked")
        path.write_text(json.dumps(dict(header, events=[event])))
        check(path, "events rows=1 duration_ns=20 failed_rows=1")
        method = dict(site, calls="4", errors="1", max_ns="18", total_ns="25")
        path.write_text(json.dumps(dict(header, methods=[method], mode="Aggregate")))
        check(path, "methods rows=1 duration_ns=n/a failed_rows=1")
        path.write_text(json.dumps(dict(header, events=[event], v=3)))
        check(path, None)
        print("unknown version rejected")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
