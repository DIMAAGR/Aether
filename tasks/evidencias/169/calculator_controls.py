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
    "contributors": ("about", 295, 1086),
    "issues": ("about", 290, 516),
    "github": ("about", 210, 1510),
    "reddit": ("about", 210, 1658),
    "telegram": ("about", 210, 1805),
    "privacy": ("about", 290, 2080),
    "widget": ("settings", 280, 516),
    "language": ("settings", 200, 935),
    "licenses": ("about", 320, 2228),
}


WEB = {"github", "issues", "reddit", "telegram", "privacy"}
NATIVE = WEB | {"language"}

# Visually inspected 1080 x 150 title strips, lots 86ec6605f5 and d4f785e0e0.
DESTINATIONS = {
    "contributors": "9fbf59bb50a48fd18907df7fde49093128f8de3495db204a43debf02b85426bc",
    "appearance": "e090f4b67ef3f685f7dafbe4a30acdefd7a8fef360dc3db1a17442fca4c6f49f",
    "area": "31fa190e9c91ebb34dadb63744fe40c1f1e70a3d426f0f3da7b945d8371fec64",
    "energy": "6797b8c188b403c2a8d74e33c8518a7fd829af9dc9e59a3cb011182412d1296e",
    "faq": "330d7e803548b96dda529fb96616f6f9a420cafcdffc30344e22f42365884df6",
    "length": "ec45c26ef23a700db5b7b695e5bbe050b00ab37cbdf0e4bddc6a8af5176892d0",
    "licenses": "72b331c98daa373f990e461e64fb43beaf14cd4c7c0a6c672e5d0701e651f694",
    "mass": "7a40dbe5038e09319a518819f0a77c1c97b156a9c00ed868ce77081a74c8a1d4",
    "pressure": "eac83e26ead16fd69e86c261d6d13f62ac00223dfa7810ff0c5e89166122a71d",
    "speed": "a9bb12b05a54589f6e603e380bf5d7be5ff6a5b10f5e708d96bd3711e4802684",
    "temperature": "80f6b13f8d5b5fec71f4645e11e6996d10dc81de5cbaf4f9cedd1c758dbfaebb",
    "time": "70cd2d9e4ecc8c69f42389b90b267b9bba4f78cf4aa8e698f8f042a065440339",
    "volume": "67842e9c09dd5ce232b6951397ac3ad3a8f4d174d93a6580b539258ec609d67d",
}


def script(name, back=False):
    case, x, y = BUTTONS[name]
    title, digest = SCREENS[case]
    prefix, marker, tail = script_for(case).read_text().partition(f"snapshot {title}\n")
    if not marker:
        raise ValueError("missing parent screen")
    # A match consumes the current presentation. Use one full-frame check
    # instead of waiting for another frame after the parent title check.
    before, match, _ = prefix.rpartition("match ")
    if not match:
        raise ValueError("missing parent check")
    parent = f"match 0 0 1080 2400 {digest}\n"
    start = before + parent + marker + f"tap {x} {y}\nwait 2000\n"
    if not back:
        return start + "snapshot after\nclose\n"
    if name in NATIVE:
        # Native actions leave the same Android window current.
        return start + tail
    child = f"match 0 0 1080 150 {DESTINATIONS[name]}\nsnapshot after\n"
    return start + child + "tap 74 80\nwait 2000\n" + parent + "snapshot parent\n" + tail


def collect(name, path, *, back=False):
    if idle() < 60:
        raise batch.Blocked("sessão gráfica ocupada")
    path.mkdir(mode=0o700)
    fixture = path / "control.script"
    fixture.write_text(script(name, back))
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env["AETHER_APP_SCRIPT"] = str(fixture.resolve())
    command = [ROOT / "target/audit-169/release/aether", "run", "org.fossify.math",
               "--regime", "quickcore", "-l", "--hold", "25"]
    _, session = run_session(path, command, env)
    if back:
        verify_back(name, session)
    else:
        verify_capture(name, session)


def verify_back(name, session):
    output = (session / "preview.stdout").read_text()
    steps = [line for line in script(name, True).splitlines() if line and not line.startswith("#")]
    if name in NATIVE:
        _, x, y = BUTTONS[name]
        tap = steps.index(f"tap {x} {y}") + 1
        back = steps.index("tap 74 80") + 1
        markers = ([r"web handoff resolved, automation denied"] if name in WEB else
                   [r"locale picker shown choices=[1-9]\d*", r"locale picker cancelled"])
        events = [rf"script step={tap} tap x={x} y={y} frame=.*", *markers,
                  rf"script step={back} tap x=74 y=80 frame=.*"]
        previous = -1
        for event in events:
            hits = [i for i, line in enumerate(output.splitlines()) if re.fullmatch(event, line)]
            if len(hits) != 1 or hits[0] <= previous:
                raise ValueError("missing, duplicate or out-of-order native action")
            previous = hits[0]
    previous = 0
    matched = None
    for i, line in enumerate(steps, 1):
        op, *args = line.split()
        if op not in ("match", "snapshot"):
            continue
        label = "match=" + args[-1][:16] if op == "match" else "snapshot=" + args[0]
        receipts = re.findall(rf"^script step={i} {label} frame=(\d+) sha256=([0-9a-f]{{64}}) ", output, re.M)
        if len(receipts) != 1:
            raise ValueError(f"missing or duplicate {label}")
        frame = int(receipts[0][0])
        key = "match" if op == "match" else args[0]
        png = (session / f"{i}-{key}.png").read_bytes()
        if hashlib.sha256(png).hexdigest() != receipts[0][1]:
            raise ValueError(f"invalid image for {label}")
        if op == "snapshot":
            if frame != matched:
                raise ValueError("snapshot detached from match")
        else:
            matched = frame
            if frame < 1 << 62:
                if frame <= previous:
                    raise ValueError("stale base receipt")
                previous = frame
            elif steps[i] != "snapshot menu":
                raise ValueError("unexpected modal")
    if f"script complete steps={len(steps)} " not in output or not output.endswith("revoked\n"):
        raise ValueError("missing completion or revocation")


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
    parser.add_argument("--back", action="store_true", help="check destination, both returns and 7+8=15")
    args = parser.parse_args()
    names = dict.fromkeys(args.buttons)
    if not args.back and WEB.intersection(names):
        parser.error("web actions require --back to check the denied handoff")
    if args.back and not names.keys() <= DESTINATIONS.keys() | NATIVE:
        parser.error("missing destination reference for requested button")
    if idle() < 60:
        return 3
    out = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    return batch.run([[batch.Case(name, "AET-169", f"Captura {name}", partial(collect, name, back=args.back))]
                      for name in names], out, workers=1)


if __name__ == "__main__":
    sys.exit(main())
