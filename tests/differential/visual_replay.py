"""Recheck a completed M06 recording without running a guest or activating AppKit."""
import argparse
import json
from pathlib import Path
import re
import tempfile

from m06_suite import Case, PROBES, WORK, command, region_check, run, suite_store
from visual_content import check
from visual_frames import audit
from visual_ownership import verify

APPS = ("hello", "counter", "input", "keyboard", "layout")


def recording(batch, key):
    case = "v6-" + key
    rows = [json.loads(line) for line in (batch / "results.jsonl").read_text().splitlines()]
    source, = [r for r in rows if r["name"] == case]
    folder = batch / case
    row = json.loads((folder / "summary.json").read_text())
    if (source["status"] != "APPROVED" or row["exit"] != 0 or row["content"] != "verified"
            or row["name"] != ("input" if key == "keyboard" else key)
            or row.get("keyboard", False) != (key == "keyboard")
            or not re.fullmatch(r"activity-[0-9a-f]{32}", row["session"])):
        raise ValueError("unverified or mismatched source")
    log = folder / row["session"]
    if not log.is_dir() or log.resolve() != log.absolute():
        raise ValueError("archived generation required")
    if list(folder.glob("activity-*")) != [log] or any(p.is_symlink() for p in folder.rglob("*")):
        raise ValueError("ambiguous or linked evidence")
    return row, log


def replay(batch, key, path, mode):
    row, log = recording(batch, key)
    if mode == "pixels":
        region_check(path, key, archive=batch)
        return
    path.mkdir()
    if mode == "ocr":
        check(path, log, row["name"], False, keyboard=key == "keyboard",
              reader=path.parent / "vision/read")
    else:
        history = audit(log, row["name"], row["activity_pid"])
        owner = verify(log, (log / "preview.stdout").read_text(), dict(row, frame_history=history), False)
        (path / "frames.json").write_text(json.dumps(dict(history=history, ownership=owner)))
        if json.loads(json.dumps(owner)) != row["ownership"]:
            raise ValueError("ownership differs from original")
        for field, value in json.loads(json.dumps(history)).items():
            if row["frame_history"][field] != value:
                raise ValueError("frame history differs from original: " + field)
        if key == "layout" and [s for s, _ in history["resizes"][-3:]] != [
                "1200x1200", "1200x750", "1200x2667"]:
            raise ValueError("incomplete layout sequence")
    (path / "source.txt").write_text(batch.name + "/" + log.name + "\n")


def plan(batch, keys):
    # Compile from the working tree. Never execute a tool from a recording.
    yield [Case(name, "Offline", source,
                lambda p, s=source, b=binary: command(p, ["xcrun", "swiftc", "-O", "-warnings-as-errors",
                                                         PROBES / s, "-o", p / b]))
           for name, source, binary in [("vision", "read_drawable.swift", "read"),
                                        ("v6-regions", "compare_regions.swift", "compare")]]
    yield [Case(key + "-" + mode, "Offline › " + key, mode,
                lambda p, k=key, m=mode: replay(batch, k, p, m), needs)
           for key in keys for mode, needs in [("frames", ()), ("ocr", ("vision",)), ("pixels", ("v6-regions",))]]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--batch", help="archived M06 directory name")
    parser.add_argument("--only", choices=APPS, action="append")
    parser.add_argument("--jobs", type=int, choices=(1, 2), default=2)
    parser.add_argument("--output", type=Path, help="new directory for persistent diagnostics")
    args = parser.parse_args()
    keys = tuple(dict.fromkeys(args.only or APPS))
    batches = [p for p in suite_store.runs(WORK) if p.parent.name == "m06" and suite_store.finished(p)
               and (p.name == args.batch if args.batch else
                    all((p / ("v6-" + k) / "summary.json").is_file() for k in keys))]
    if not batches:
        parser.error("no matching completed M06 recording")
    batch = batches[0]
    print("Offline ·", batch.name, flush=True)
    with tempfile.TemporaryDirectory() as tmp:
        output = args.output or Path(tmp) / "replay"
        raise SystemExit(run(plan(batch, keys), output.absolute(), workers=args.jobs))
