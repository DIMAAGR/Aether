"""Secondary OCR assertions for the locked SDK probes, independent of presentation ACKs."""
import csv
import hashlib
import json
from visual_metrics import session_path
from pathlib import Path
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
REF = ROOT / "target/differential/visual-probes/ref-m05-close5"


def reference(name):
    with (ROOT / "tasks/evidencias/069-referencia.tsv").open() as stream:
        row, = [r for r in csv.DictReader(stream, delimiter="\t") if r["step"] == name]
    image = REF / (name + ".png")
    if hashlib.sha256(image.read_bytes()).hexdigest() != row["png_sha256"]:
        raise ValueError("reference changed")
    xml = (REF / (name + ".xml")).read_bytes()
    if hashlib.sha256(xml).hexdigest() != row["xml_sha256"]:
        raise ValueError("reference hierarchy changed")
    tree = ET.fromstring(xml)
    package = "dev.aether.probes." + name.split("-")[0]
    if (tree.get("rotation") != "0" or row["dpi"] != "420" or row["font_scale"] != "1.0"
            or not any(n.get("package") == package and n.get("text") == row["text"]
                       and n.get("bounds") == row["bounds_px"] for n in tree.iter("node"))):
        raise ValueError(f"{name}: wrong reference node or scale")
    return image


def verify(name, frames, refs):
    first, last, *middle = frames
    if name == "counter":
        # Compare both OCR readings with their independently labelled images.
        # Do not coerce arbitrary letters into digits.
        ok = (first == refs[0] and last == refs[1] and "INCREMENT" in first
              and len(set(tuple(lines) for lines in refs)) == len(refs)
              and all(any(s.startswith("Count:") for s in lines) for lines in refs)
              and middle == refs[2:])
    elif name == "hello":
        ok = first == last == refs[0] == ["Hello, Android!"]
    elif name == "input":
        # Fast OCR cannot reliably read the CJK suffix. Check the second
        # field and preserve the first observation, without claiming CJK.
        ok = (len(first) == len(last) == 2 and first[0] == last[0] and first[0].startswith("Olá")
              and first[1] == "Notes" and "Notes" in refs[0] and last[1] == "Olá")
    elif name == "layout":
        def rows(lines):
            return [int(m[1]) for s in lines if (m := re.fullmatch(r"Row *(\d+)", s))]
        visible = rows(last)
        ok = (first[0] == last[0] == "Layout Probe" and rows(first) == rows(refs[0])
              and rows(first)[:3] == [1, 2, 3] and len(visible) >= 8 and min(visible) > 1
              and max(visible) > max(rows(first)) and visible == sorted(set(visible))
              and visible == rows(refs[1]) and visible[-1] == 24)
        if middle:
            square, landscape, portrait = middle
            ok = (ok and all(lines[0] == "Layout Probe" for lines in middle)
                  and rows(portrait) == rows(first) and rows(square)[:3] == [1, 2, 3]
                  and rows(landscape) == rows(square)[:len(rows(landscape))]
                  and 2 <= len(rows(landscape)) < len(rows(square)) < len(rows(first)))
    else:
        raise ValueError(name)
    if not ok:
        raise RuntimeError(f"{name}: unexpected visible state")


def check(path, log, name, pair, *, keyboard=False, reader=None):
    keys = {"counter": ["counter-initial", "counter-two"], "input": ["input-unicode"],
            "layout": ["layout-initial", "layout-end"], "hello": ["hello"]}[name]
    labels = ["first", "close"]
    # The presenter saves the square, landscape and portrait canvases of the
    # Layout fixture, at the app's whole width (AET-170).
    sizes = re.findall(r"^drawable evidence=(size-\d+x\d+) frame=\d+$",
                       (log / "preview.stdout").read_text(), re.M) if name == "layout" else []
    if sizes:
        if len(sizes) != 3:
            raise ValueError("incomplete layout evidence")
        labels.extend(sizes)
    if keyboard:
        keys.append("input-typed")
        labels.append("typed")
        trace = (log / "preview.stdout").read_text()
        frame, = re.findall(r"^drawable evidence=typed frame=(\d+)$", trace, re.M)
        if f"presented={frame} " not in trace:
            raise ValueError("typed image without receipt")
    if pair:
        labels.append("before")
        keys.append("counter-one")
    tool = [reader] if reader else ["xcrun", "swift", ROOT / "tests/fixtures/graphics-buffer/read_drawable.swift"]
    args = [*tool, *(log / f"drawable-{k}.png" for k in labels), *(reference(key) for key in keys)]
    with (path / "vision.stderr.log").open("wb") as err:
        data = subprocess.check_output(args, stderr=err, timeout=35)
    (path / "vision.stdout.log").write_bytes(data)
    values = json.loads(data)
    if keyboard:
        first, last, typed, initial, expected = values
        if "android" not in typed:
            with (path / "caret.stderr.log").open("wb") as err:
                cleaned = subprocess.check_output([*tool, "--caret", log / "drawable-typed.png"],
                                                  stderr=err, timeout=35)
            (path / "caret.stdout.log").write_bytes(cleaned)
            typed, = json.loads(cleaned)
        if ("Notes" not in initial or "Notes" not in first or "android" not in expected
                or "android" not in typed or not any(line.startswith("android") and len(line) > 7 for line in last)):
            raise RuntimeError("missing typed word or punctuation")
    else:
        verify(name, values[:len(labels)], values[len(labels):])


if __name__ == "__main__":
    for directory in sys.argv[1:]:
        for file in sorted(Path(directory).rglob("summary.json")):
            row = json.loads(file.read_text())
            log = session_path(file, row["session"])
            if not re.fullmatch(r"activity-[0-9a-f]{32}", row["session"]):
                raise ValueError("unknown session")
            output = ROOT / "target/compat" / log.name
            output.mkdir(exist_ok=True)
            check(output, log, row["name"], (log / "drawable-before.png").is_file(), keyboard=row.get("keyboard", False))
            print(log.name, row["name"], "visible state verified")
