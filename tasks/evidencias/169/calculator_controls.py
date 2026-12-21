"""Directed QuickCore captures, not acceptance of the destination semantics."""
import argparse
import hashlib
from functools import partial
import os
import re
import secrets
import sys

from calculator_navigation import ROOT, batch, idle, run_session, script_for, suite_store

# Calculator 1.4.0. Guard every tap against the entire laboratory screen.
SCREENS = {
    "visit": ("converter", "da46f2b655b40b84afd69b2c8cc47e0c72d7fdd909a5e5305e29302d66640c3d"),
    "settings": ("settings", "fe5a12531abd46de61f3c7e104337fcf8617f4adbcca4f88ec99574a8c3a9069"),
    "about": ("about", "11b5e769b84d360cb05f19922e5416dc280a4cb4dad1eb614464573f3f6cc4cb"),
}
BUTTONS = {
    "length": ("visit", 208, 336),
    "area": ("visit", 540, 336),
    "volume": ("visit", 872, 336),
    "mass": ("visit", 208, 674),
    "temperature": ("visit", 540, 674),
    "time": ("visit", 872, 674),
    "speed": ("visit", 208, 1010),
    "pressure": ("visit", 540, 1010),
    "energy": ("visit", 872, 1010),
    "appearance": ("settings", 280, 368),
    "faq": ("about", 310, 368),
    "widget": ("settings", 280, 516),
    "language": ("settings", 200, 935),
    "licenses": ("about", 320, 2228),
}


def script(name):
    case, x, y = BUTTONS[name]
    title, digest = SCREENS[case]
    prefix, marker, _ = script_for(case).read_text().partition(f"snapshot {title}\n")
    if not marker:
        raise ValueError("missing parent screen")
    # A match consumes the current presentation. Use one full-frame check
    # instead of waiting for another frame after the parent title check.
    before, match, _ = prefix.rpartition("match ")
    if not match:
        raise ValueError("missing parent check")
    return (before + f"match 0 0 1080 2400 {digest}\n" + marker +
            f"tap {x} {y}\nwait 2000\nsnapshot after\nclose\n")


def collect(name, path):
    if idle() < 60:
        raise batch.Blocked("sessão gráfica ocupada")
    path.mkdir(mode=0o700)
    fixture = path / "control.script"
    fixture.write_text(script(name))
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env["AETHER_APP_SCRIPT"] = str(fixture.resolve())
    command = [ROOT / "target/audit-169/release/aether", "run", "org.fossify.math",
               "--regime", "quickcore", "-l", "--hold", "25"]
    _, session = run_session(path, command, env)
    verify_capture(name, session)


def verify_capture(name, session):
    output = (session / "preview.stdout").read_text()
    _, x, y = BUTTONS[name]
    sequence = [line for line in script(name).splitlines() if line and not line.startswith("#")]
    step = len(sequence) - 3
    tap = re.search(rf"script step={step} tap x={x} y={y} frame=(\d+) ", output)
    after = re.search(rf"script step={step+2} snapshot=after frame=(\d+) sha256=([0-9a-f]{{64}}) ", output)
    if not tap or not after or after.start() <= tap.end() or int(after[1]) <= int(tap[1]):
        raise ValueError("missing fresh receipt after tap")
    digest = hashlib.sha256((session / f"{step+2}-after.png").read_bytes()).hexdigest()
    if after[2] != digest:
        raise ValueError("invalid snapshot")
    if f"script complete steps={len(sequence)} " not in output or not output.endswith("revoked\n"):
        raise ValueError("missing completion or revocation")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("buttons", nargs="+", choices=BUTTONS)
    names = dict.fromkeys(parser.parse_args().buttons)
    if idle() < 60:
        return 3
    out = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    return batch.run([[batch.Case(name, "AET-169", f"Captura {name}", partial(collect, name))]
                      for name in names], out, workers=1)


if __name__ == "__main__":
    sys.exit(main())
