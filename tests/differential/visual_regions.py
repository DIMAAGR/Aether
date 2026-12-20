"""Offline pixel differences. A difference is not a pass or a diagnosis."""
import argparse
import hashlib
import json
from visual_metrics import session_path
from pathlib import Path
import re
import subprocess
import tempfile

from visual_content import ROOT, reference

ZONES = {"hello": ["greeting"], "counter": ["value", "button"],
         "input": ["greeting", "notes"], "layout": ["title", "viewport"]}
STEPS = {"hello": {"first": "hello", "close": "hello"},
         "counter": {"first": "counter-initial", "before": "counter-one", "close": "counter-two"},
         "input": {"first": "input-unicode"}, "layout": {"first": "layout-initial", "close": "layout-end"}}


def window_extent(trace):
    """Require a single presenter geometry for the full-size captures."""
    extent, = re.findall(r"^window=[1-9]\d* source=APK RGBX=(\d+x\d+)$", trace, re.M)
    return extent


def compare(tool, batch, output=None):
    paths = sorted(batch.rglob("summary.json"))
    if not paths:
        raise ValueError("no hosted sessions")
    for path in paths:
        row = json.loads(path.read_text())
        if not re.fullmatch(r"activity-[0-9a-f]{32}", row["session"]):
            raise ValueError("unexpected generation")
        folder = session_path(path, row["session"])
        name = row["name"]
        steps = dict(STEPS[name])
        if row.get("keyboard"):
            steps["typed"] = "input-typed"
        trace = (folder / "preview.stdout").read_text()
        extent = window_extent(trace)
        for label, step in steps.items():
            image = folder / f"drawable-{label}.png"
            if label == "before" and not image.exists():
                continue
            frame = re.search(rf"^drawable evidence={label} frame=(\d+)$", trace, re.M)
            if not frame or not re.search(rf"^presented={frame[1]} time=", trace, re.M):
                raise ValueError("missing presentation receipt")
            data = json.loads(subprocess.check_output([tool, name, reference(step), image, extent], timeout=20))
            zones = dict(zip(["outside"] + ZONES[name], (r for r in data if r["count"]), strict=True))
            if sum(r["count"] for r in zones.values()) != 1080 * 2400:
                raise ValueError("incomplete grid")
            print(json.dumps(dict(batch=batch.name, session=row["session"], step=step, frame=int(frame[1]),
                                  capture=label, sha256=hashlib.sha256(image.read_bytes()).hexdigest(),
                                  regions=zones), sort_keys=True), file=output, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("batches", type=Path, nargs="+")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        binary = Path(tmp) / "regions"
        subprocess.run(["xcrun", "swiftc", "-O", "-warnings-as-errors",
                        ROOT / "tests/fixtures/graphics-buffer/compare_regions.swift", "-o", binary],
                       check=True, timeout=60)
        for batch in args.batches:
            compare(binary, batch)
