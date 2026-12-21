"""G11.17a: replay the owned restored case, without starting a worker."""
import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/differential"))
sys.path.insert(0, str(ROOT / "tests/support"))
import batch
from worker_inventory import group, measurements, transactions


def require(condition, message):
    if not condition:
        raise ValueError(message)


def replay(lot, expect_live):
    path = lot / "restored"
    events = [json.loads(line) for line in (lot / "events.jsonl").read_text().splitlines()]
    result = next(row for row in reversed(events) if row.get("name") == "restored")
    require(events[-1].get("done") is True and events[-1].get("exit") == 0
            and result.get("component") == "AET-170" and result.get("status") == "APPROVED"
            and (path / "exit.txt").read_text().strip() == "0" and not batch.fatal(path),
            "missing approved restore source")
    logs = path / "logs"
    trace = [json.loads(line) for line in (logs / "activation.jsonl").read_text().splitlines()]
    # The original restore lifecycle checker already validates post-reap
    # reset markers. This inventory only consumes worker lifetime records
    # and the explicit pre-stop sample owned by storaged.
    workers = group([row for row in trace if row["event"].startswith("worker.")
                     or row["event"] == "storaged.before_stop"])
    require(len(workers) == 43, "unexpected restored worker inventory")
    storage, = [w for w in workers.values() if w["name"] == "storaged"]
    managed, = [w for w in workers.values() if w["name"] == "managed"]
    report = (logs / "storaged.stderr").read_text()
    require((logs / "storaged.stdout").read_text().count("storaged: registered") == 1
            and report.count("storaged: loaded empty CE history for user 0") == 1
            and report.count("storaged: started user 0") == 1 and "storaged: rejected" not in report
            and "storaged not found; trying again" not in (logs / "managed.stderr").read_text(),
            "storaged restore contract differs")
    selected = [line for line in (logs / "authority.stderr").read_text().splitlines()
                if line.startswith(("binder-offer ", "binder-first ")) and " name=storaged" in line]
    first = None
    if selected:
        transactions(selected, workers)
        dispatch, = managed["first_dispatches"]
        require(len(storage["offers"]) == 1 and dispatch[1:] == ["system_server", "storaged", 1, storage["pid"]],
                "storaged first dispatch changed")
        first = dict(offer_us=storage["offers"][0][1], dispatch_us=dispatch[0],
                     after_offer_us=dispatch[0]-storage["offers"][0][1], sender_pid=managed["pid"], code=1)
    origin, = [e["monotonic_ns"] for e in trace if e["event"] == "session.prepare"]
    measurements(storage, origin)
    require(storage["exit"] == -15 and not storage["kill_requested"], "unexpected storaged withdrawal")
    if expect_live:
        require(first is not None and storage["delta"] is not None
                and [row["event"] for row in storage["samples"]] == ["worker.storaged.started", "storaged.before_stop"],
                "missing paired storaged samples or first dispatch")
    return dict(lot=lot.name, workers=len(workers), first=first, storaged=storage)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lot", type=Path)
    parser.add_argument("--expect-live", action="store_true")
    args = parser.parse_args()
    print(json.dumps(replay(args.lot, args.expect_live), indent=2))
