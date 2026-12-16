"""Replay a balanced Counter window experiment from four evidence-run directories."""
import json
from pathlib import Path
import re
import sys

from counter_clicks import audit
from graphics_profile import public_sample


def trial(raw, hidden):
    if (raw / "exit.txt").read_text().strip() != "0":
        raise ValueError("command failed")
    output = raw / "stdout.log"
    name, = re.findall(r"^evidência .*/(activity-[0-9a-f]{32})$", output.read_text(), re.M)
    folder = Path("target/differential") / name
    proof = audit(folder, output)
    sample = public_sample(folder)
    timings = re.findall(r"^window_hidden_ms=([0-9.]+)$", (folder / "preview.stdout").read_text(), re.M)
    if len(timings) != int(hidden):
        raise ValueError("unexpected window variant")
    sample.pop("batch")
    return dict(raw=raw.name, mode="B" if hidden else "A", **sample,
                hidden_ms=round(float(timings[0]), 3) if hidden else None,
                clicks=proof["clicks"], counts=proof["counts"])


if __name__ == "__main__":
    seen = set()
    ok = True
    for raw, mode in zip(sys.argv[1:], "ABBA", strict=True):
        try:
            row = trial(Path(raw), mode == "B")
            if row["session"] in seen:
                raise ValueError("duplicate session")
            seen.add(row["session"])
            print(json.dumps(row), flush=True)
        except Exception as exc:
            ok = False
            print(Path(raw).name, str(exc), file=sys.stderr)
    sys.exit(0 if ok else 1)
