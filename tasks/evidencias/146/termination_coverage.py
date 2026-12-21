"""Replay paired resource observations for the five explicitly stopped workers."""
import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/differential"))
sys.path.insert(0, str(ROOT / "tests/support"))
import batch
from worker_inventory import group, measurements

ROLES = {"installd", "vold", "provider", "gatekeeper", "keystore"}


def replay(lot, require_pairs):
    case = lot / "jni-startreg"
    events = [json.loads(line) for line in (lot / "events.jsonl").read_text().splitlines()]
    result = next(row for row in reversed(events) if row.get("name") == "jni-startreg")
    if (events[-1].get("done") is not True or events[-1].get("exit") != 0
            or result.get("status") != "APPROVED" or result.get("component") != "AET-156"
            or (case / "exit.txt").read_text().strip() != "0" or batch.fatal(case)):
        raise ValueError("missing approved own normal activity source")
    trace = [json.loads(line) for line in (case / "logs/activation.jsonl").read_text().splitlines()]
    origin, = [row["monotonic_ns"] for row in trace if row["event"] == "session.prepare"]
    workers = group(trace)
    if len(workers) != 42:
        raise ValueError("changed process population")
    for worker in workers.values():
        measurements(worker, origin)
    selected = {w["name"]: w for w in workers.values() if w["name"] in ROLES}
    if selected.keys() != ROLES:
        raise ValueError("missing persistent workers")
    for name, worker in selected.items():
        if worker["exit"] != -15 or worker["kill_requested"]:
            raise ValueError(f"unexpected withdrawal {name}")
        if require_pairs and (worker["delta"] is None or [s["event"] for s in worker["samples"]]
                              != [f"worker.{name}.started", f"{name}.before_stop"]):
            raise ValueError(f"missing live pair {name}")
    return dict(lot=lot.name, workers=len(workers), cpu_pairs=sum(w["delta"] is not None for w in workers.values()),
                energy_pairs=sum(w["delta"] is not None and "energy_nj" in w["delta"] for w in workers.values()),
                selected=selected)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lot", type=Path)
    parser.add_argument("--require-pairs", action="store_true")
    args = parser.parse_args()
    print(json.dumps(replay(args.lot, args.require_pairs), indent=2))
