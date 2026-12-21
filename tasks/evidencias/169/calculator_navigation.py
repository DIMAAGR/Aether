"""Stage D only. Run separate QuickCore sessions for the popup and Activity visit."""
import hashlib
import os
from pathlib import Path
import re
import secrets
import sys

from capture_activity import ROOT, batch, idle, modal_frame, run_session, suite_store


def script_for(case):
    return Path(__file__).resolve().with_name(f"calculator-{case}-1080x2400.script")


def verify(session, case):
    script = [line.split() for line in script_for(case).read_text().splitlines()
              if line.strip() and not line.startswith("#")]
    output = (session / "preview.stdout").read_text().splitlines()
    if output.count(f"script steps={len(script)} drawable=1080x2400") != 1:
        raise ValueError("missing Calculator fixture geometry")
    index = 0
    modal = previous = None
    for line in output:
        if line.startswith("panel receipt="):
            modal = modal_frame(line)
        if not line.startswith(("script step=", "script complete ")):
            continue
        if index >= len(script):
            raise ValueError("unexpected extra step")
        op, *args = script[index]
        step = index + 1
        if line.startswith(f"script step={step} waiting digest=") and op == "match":
            continue
        if op == "close":
            expected = f"script complete steps={step}"
        elif op == "wait":
            expected = f"script step={step} wait={args[0]}"
        else:
            if op == "tap":
                marker = f"tap x={args[0]} y={args[1]}"
                modal = None
            elif op == "match":
                marker = f"match={args[-1][:16]}"
            elif op == "snapshot":
                marker = f"snapshot={args[0]}"
            else:
                raise ValueError("unexpected operation")
            frame = re.search(r" frame=(\d+) ", line)
            if not frame:
                raise ValueError("missing frame")
            number = int(frame[1])
            expected = f"script step={step} {marker} frame={number}"
            if op == "snapshot" and number != previous:
                raise ValueError("snapshot detached from match")
            if case == "menu" and marker == "snapshot=menu" and number != modal:
                raise ValueError("missing post-tap modal receipt")
            if case == "visit" and (number >= 1 << 62 or
                                    (op == "match" and previous is not None and number <= previous)):
                raise ValueError("stale Activity frame")
            previous = number
            if op != "tap":
                name = "match" if op == "match" else args[0]
                png = (session / f"{step}-{name}.png").read_bytes()
                expected += f" sha256={hashlib.sha256(png).hexdigest()}"
        if not re.fullmatch(re.escape(expected) + r" at_ms=\d+", line):
            raise ValueError(f"invalid {case} step {step}")
        index += 1
    if index != len(script):
        raise ValueError("incomplete Calculator navigation")


def collect(path):
    path.mkdir(mode=0o700)
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env["AETHER_APP_SCRIPT"] = str(script_for(path.name))
    command = [ROOT / "target/audit-169/release/aether", "run", "org.fossify.math",
               "--regime", "quickcore", "-l", "--hold", "25"]
    _, session = run_session(path, command, env)
    verify(session, path.name)


def main():
    if idle() < 60:
        print("aguardando ociosidade para validar a Calculator")
        return 3
    run = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    return batch.run([[batch.Case("menu", "AET-169", "Abrir e dispensar o menu", collect)],
                      [batch.Case("visit", "AET-169", "Conversor e volta com cálculo", collect)]],
                     run, workers=1)


if __name__ == "__main__":
    sys.exit(main())
