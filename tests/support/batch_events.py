"""Append-only UI events, separate from command streams and final verdicts."""
import json
from threading import Lock
import time


class Journal:
    def __init__(self, root):
        self.path = root / "events.jsonl"
        self.lock = Lock()
        self.origin = time.monotonic()

    def emit(self, **fields):
        with self.lock, self.path.open("a") as stream:
            fields["elapsed"] = round(time.monotonic() - self.origin, 4)
            print(json.dumps(fields, ensure_ascii=False), file=stream)


def read_events(stream):
    while True:
        start = stream.tell()
        line = stream.readline()
        if not line.endswith("\n"):
            stream.seek(start)
            return
        yield json.loads(line)
