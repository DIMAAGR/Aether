#!/usr/bin/env python3
"""Attribute Binder requests to the Activity Probe using trace transaction IDs."""

import argparse
from collections import Counter
import json
from pathlib import Path
import re

EVENT = re.compile(r"^\s*.+?-(\d+)\s+\(\s*(\d+)\)\s+\[\d+\].*?"
                   r" (\d+\.\d+): (\w+): (.*)$")
ATTRIBUTED_EVENT = re.compile(r"^\S+\s+\S+\s+(\d+)\s+\d+\s+I AetherActivityProbe:")
METHOD = re.compile(r"B\|\d+\|AIDL::(?:java|cpp)::(\w+)::(\w+)::(?:server|cppServer)$")
FIELDS = re.compile(r"(\w+)=(0x[0-9a-f]+|\d+)")


def collect(trace, pid):
    calls = {}
    pending = {}
    reply_count = 0
    for line in trace:
        event = EVENT.match(line)
        if not event:
            continue
        thread, process, stamp, name, args = event.groups()
        thread, process = int(thread), int(process)
        if name == "tracing_mark_write":
            if thread in pending and (method := METHOD.fullmatch(args)):
                transaction = pending.pop(thread)
                calls[transaction]["method"] = ".".join(method.groups())
            continue
        if name not in ("binder_transaction", "binder_transaction_received", "binder_transaction_alloc_buf"):
            continue
        fields = dict(FIELDS.findall(args))
        if "transaction" not in fields:
            continue
        transaction = int(fields["transaction"])
        if name == "binder_transaction":
            pending.pop(thread, None)
            dest = int(fields["dest_proc"])
            if pid not in (process, dest):
                continue
            if fields["reply"] == "1":
                reply_count += 1
                continue
            calls[transaction] = {
                "transaction": transaction, "time": stamp, "from_pid": process,
                "from_tid": thread, "to_pid": dest, "code": fields["code"],
                "flags": fields["flags"], "method": None,
            }
        elif name == "binder_transaction_received":
            pending.pop(thread, None)
            if transaction in calls and process == calls[transaction]["to_pid"]:
                calls[transaction]["to_tid"] = thread
                pending[thread] = transaction
        elif transaction in calls:
            calls[transaction]["data_size"] = int(fields["data_size"])
            calls[transaction]["offsets_size"] = int(fields["offsets_size"])
    return list(calls.values()), reply_count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    directory = args.directory
    pids = {int(match[1]) for line in (directory / "attributed-events.txt").read_text().splitlines()
            if (match := ATTRIBUTED_EVENT.match(line))}
    if len(pids) != 1:
        parser.error(f"expected exactly one Activity Probe PID; found {sorted(pids)}")
    pid = pids.pop()
    with (directory / "atrace.txt").open() as trace:
        calls, reply_count = collect(trace, pid)
    counts = Counter(call["method"] for call in calls if call["method"])
    for required in ("IActivityManager.attachApplication", "IApplicationThread.bindApplication",
                     "IApplicationThread.scheduleTransaction", "IActivityClientController.finishActivity"):
        if required not in counts:
            parser.error(f"required Binder event not attributed: {required}")
    report = {"app_pid": pid, "request_count": len(calls), "replies_seen": reply_count,
              "named_requests": dict(sorted(counts.items())),
              "unattributed_requests": sum(call["method"] is None for call in calls), "calls": calls}
    (directory / "binder.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"app_pid={pid} requests={len(calls)} replies={reply_count} named={sum(counts.values())}")
    for method, count in sorted(counts.items()):
        print(f"{method}\t{count}")


if __name__ == "__main__":
    main()
