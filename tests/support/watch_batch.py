"""Read-only macOS terminal following the current local Aether batch."""
from contextlib import ExitStack, closing
import json
import os
from pathlib import Path
import re
import select

from batch import render

ROOT = Path(__file__).resolve().parents[2] / "target/differential"


def watch(queue, file):
    event = select.kevent(file.fileno(), filter=select.KQ_FILTER_VNODE,
                          flags=select.KQ_EV_ADD | select.KQ_EV_CLEAR,
                          fflags=select.KQ_NOTE_WRITE | select.KQ_NOTE_RENAME | select.KQ_NOTE_DELETE)
    queue.control([event], 0, 0)


def follow():
    ROOT.mkdir(parents=True, exist_ok=True)
    print("Aether  ·  Testes ao vivo    Ctrl+C para sair", flush=True)
    with closing(select.kqueue()) as queue, ExitStack() as stack:
        fd = os.open(ROOT, os.O_RDONLY | os.O_DIRECTORY)
        stack.callback(os.close, fd)
        event = select.kevent(fd, filter=select.KQ_FILTER_VNODE,
                              flags=select.KQ_EV_ADD | select.KQ_EV_CLEAR, fflags=select.KQ_NOTE_WRITE)
        queue.control([event], 0, 0)
        current = None
        streams = stack.enter_context(ExitStack())
        while True:
            newest = max((p for p in ROOT.glob("m05-suite-*") if re.fullmatch("m05-suite-[a-f0-9]{10}", p.name)
                          and not p.is_symlink() and p.is_dir()), key=lambda p: p.stat().st_birthtime, default=None)
            if newest != current:
                streams.close()
                current = newest
                print(f"\n  {current.name}\n", flush=True)
                files = {}
            if current:
                for name in ("unit/tests.jsonl", "results.jsonl"):
                    path = current / name
                    if name not in files and path.is_file() and not path.is_symlink():
                        stream = streams.enter_context(path.open())
                        watch(queue, stream)
                        files[name] = stream
                    if name not in files:
                        continue
                    stream = files[name]
                    while True:
                        offset = stream.tell()
                        line = stream.readline()
                        if not line.endswith("\n"):
                            stream.seek(offset)
                            break
                        row = json.loads(line)
                        if not line.rstrip().isprintable():
                            continue
                        number = str(row["number"]).zfill(2)
                        if "test" in row:
                            render("  " + number, row["group"], row["test"].replace("_", " "),
                                   row["status"], current / "unit/stdout.log")
                        elif re.fullmatch(r"[\w-]+\.log", row["log"]):
                            render(number, row["component"], row["contract"], row["status"], current / row["log"])
            # A new directory can precede its files. Wake for registration only
            # until results.jsonl exists. No timer while waiting between batches.
            queue.control([], 1, 0.25 if current and "results.jsonl" not in files else None)


if __name__ == "__main__":
    try:
        follow()
    except KeyboardInterrupt:
        pass
