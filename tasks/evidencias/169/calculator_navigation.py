"""Calculator navigation cases. Full matrix in D; --case for a focused repair check."""
import argparse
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
    visible_panels = set()
    previous = last_base = None
    resize_receipts = set()
    for line in output:
        if re.fullmatch(r"resize presented=\d+x\d+ frame=\d+", line):
            resize_receipts.add(line)
        if line.startswith("panel receipt="):
            modal = modal_frame(line)
            if modal is None:
                visible_panels.clear()
            else:
                # Repeated presentations may retain identical pixels. The script
                # keeps the first such frame, whose own receipt must be visible.
                visible_panels.add(modal)
        if not line.startswith(("script step=", "script complete ")):
            continue
        if index >= len(script):
            raise ValueError("unexpected extra step")
        op, *args = script[index]
        step = index + 1
        if ((op == "match" and line.startswith(f"script step={step} waiting digest="))
                or (op == "expect" and line.startswith(f"script step={step} waiting seen="))):
            continue
        if op == "close":
            expected = f"script complete steps={step}"
        elif op == "wait":
            expected = f"script step={step} wait={args[0]}"
        else:
            if op == "tap":
                marker = f"tap x={args[0]} y={args[1]}"
                visible_panels.clear()
            elif op == "resize":
                marker = f"resize={args[0]}x{args[1]}"
            elif op == "match":
                marker = f"match={args[-1][:16]}"
            elif op == "expect":
                marker = f"expect={args[-1]}"
            elif op == "snapshot":
                marker = f"snapshot={args[0]}"
            else:
                raise ValueError("unexpected operation")
            frame = re.search(r" frame=(\d+) ", line)
            if not frame:
                raise ValueError("missing frame")
            number = int(frame[1])
            expected = f"script step={step} {marker} frame={number}"
            if op == "resize" and (number >= 1 << 62 or previous is None or number <= previous
                                   or f"resize presented={args[0]}x{args[1]} frame={number}" not in resize_receipts):
                raise ValueError("missing fresh resized presentation")
            if op == "snapshot" and number != previous:
                raise ValueError("snapshot detached from match")
            if marker == "snapshot=menu" and number not in visible_panels:
                raise ValueError("missing post-tap modal receipt")
            if case in ("settings", "about"):
                if marker == f"snapshot={case}" and number >= 1 << 62:
                    raise ValueError("destination still in modal frame")
                if op == "expect" and (number >= 1 << 62 or last_base is None or number <= last_base):
                    raise ValueError("missing fresh destination")
                if op == "match" and number < 1 << 62 and last_base is not None and number <= last_base:
                    raise ValueError("stale Calculator frame")
                if number < 1 << 62:
                    if last_base is not None and number < last_base:
                        raise ValueError("base presentation regressed")
                    last_base = number
            if case == "visit" and (number >= 1 << 62 or
                                    (op == "match" and previous is not None and number <= previous)):
                raise ValueError("stale Activity frame")
            previous = number
            if op not in ("tap", "resize"):
                name = op if op in ("match", "expect") else args[0]
                png = (session / f"{step}-{name}.png").read_bytes()
                expected += f" sha256={hashlib.sha256(png).hexdigest()}"
        if not re.fullmatch(re.escape(expected) + r" at_ms=\d+", line):
            raise ValueError(f"invalid {case} step {step}")
        index += 1
    if index != len(script):
        raise ValueError("incomplete Calculator navigation")
    if case == "resize":
        base, = session.glob("*-base.png")
        dismissed, = session.glob("*-dismissed.png")
        if base.read_bytes() != dismissed.read_bytes():
            raise ValueError("dismissal did not restore the resized drawable")


def collect(path):
    if idle() < 60:
        raise batch.Blocked("sessão gráfica ocupada")
    path.mkdir(mode=0o700)
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env["AETHER_APP_SCRIPT"] = str(script_for(path.name))
    command = [ROOT / "target/audit-169/release/aether", "run", "org.fossify.math",
               "--regime", "quickcore", "-l", "--hold", "25"]
    _, session = run_session(path, command, env)
    verify(session, path.name)


def main():
    cases = {"menu": "Abrir e dispensar o menu", "visit": "Conversor e volta com cálculo",
             "settings": "Configurações e volta com cálculo", "about": "About e volta com cálculo",
             "resize": "Abrir e dispensar menu após redimensionar"}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", action="append", choices=cases, help="casos independentes selecionados")
    args = parser.parse_args()
    selected = list(dict.fromkeys(args.case or cases))
    if idle() < 60:
        print("aguardando ociosidade para validar a Calculator")
        return 3
    run = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    return batch.run([[batch.Case(name, "AET-169", cases[name], collect)] for name in selected],
                     run, workers=1)


if __name__ == "__main__":
    sys.exit(main())
