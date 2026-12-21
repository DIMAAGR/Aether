"""AET-169 implementation diagnostics. Guard both clicks with the Calculator drawable."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import secrets
import sys

from capture_activity import CONTROLLER, ROOT, SPEC, batch, idle, modal_frame, run_session, suite_store

ITEMS = {"settings": (210, "org.fossify.math.activities.SettingsActivity"),
         "about": (338, "org.fossify.commons.activities.AboutActivity")}


def script(name):
    y, _ = ITEMS[name]
    return f"""wait 800
match 982 40 80 80 d6f4bd1971a83645fdfcdb6d855e40ce667e2a6f07daa21b728dc3c37c0a5e5c
tap 1022 80
wait 2000
match 539 125 515 294 1ca47570f5b3707710aa1dbcea7a8897133b2daf8f5a2f8c3984ecab0d601a3b
snapshot menu
tap 660 {y}
wait 2400
snapshot {name}
close
"""


def collect(path, regime, binary=None, binary_digest=None, extended=False):
    if idle() < 60:
        raise batch.Blocked("aguardando ociosidade para diagnóstico da Calculator")
    path.mkdir(mode=0o700)
    source = path / "menu.txt"
    source.write_text(script(path.name))
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    # Avoid saved state, Binder callbacks and unrelated services.
    env.update(AETHER_APP_SCRIPT=str(source.resolve()), AETHER_BINDER_COUNT="1",
               AETHER_BINDER_CAPTURE="android.app.IActivityTaskManager:1")
    if extended:
        env["AETHER_BINDER_CAPTURE"] = (
            f"{SPEC};{CONTROLLER}:1,2,4,5,7,15,21;android.view.IWindowSession:2,4,6,10;"
            "android.ui.ISurfaceComposer:8;android.media.IAudioFlingerService:35,36,37")
        (path.parent / ".keep").write_text("AET-169 · referência dirigida de modal gerenciado\n")
    binary = binary or ROOT / "target/audit-169/release/aether"
    if binary_digest and hashlib.sha256(binary.read_bytes()).hexdigest() != binary_digest:
        raise ValueError("audit binary differs from pinned SHA-256")
    command = [binary, "run", "org.fossify.math",
               "--regime", regime, "-l", "--hold", "25"]
    _, session = run_session(path, command, env)
    with (session / "authority.stderr").open() as stream:
        verify(path.name, regime, (session / "preview.stdout").read_text(), stream)


def verify(name, regime, preview, authority):
    y, component = ITEMS[name]
    if (preview.count(" tap x=") != 2 or f"step=7 tap x=660 y={y} " not in preview
            or f"step=9 snapshot={name} " not in preview or "script complete steps=10 " not in preview):
        raise ValueError("missing menu selection or destination snapshot")
    base = re.search(r"^script step=3 tap x=1022 y=80 frame=(\d+) ", preview, re.M)
    tapped = re.search(r"^script step=7 tap x=660 y=\d+ frame=(\d+) ", preview, re.M)
    menu = re.search(r"^script step=6 snapshot=menu frame=(\d+) sha256=([0-9a-f]{64}) ", preview, re.M)
    destination = re.search(r"^script step=9 snapshot=\w+ frame=(\d+) sha256=([0-9a-f]{64}) ", preview, re.M)
    if not (base and tapped and menu and destination and int(tapped[1]) >= 1 << 62
            and 0 < int(base[1]) < int(destination[1]) < 1 << 62
            and base.start() < menu.start() < tapped.start() < destination.start()
            and int(menu[1]) == int(tapped[1]) and menu[2] != destination[2]
            and int(menu[1]) in {modal_frame(line) for line in preview[:menu.start()].splitlines()}
            and preview.endswith("revoked\n")):
        raise ValueError("missing base-frame presentation after modal selection")
    target = "system_server" if regime == "systemserver" else "quickcore_activity"
    requests = []
    replies = {}
    for line in authority:
        if not line.startswith("binder-capture "):
            continue
        fields = dict(part.split("=", 1) for part in line.split()[1:])
        if (fields["dir"] == "request"
                and fields.get("sender") == "org.fossify.math"
                and fields.get("target") == target
                and fields.get("interface") == "android.app.IActivityTaskManager"
                and fields.get("code") == "1"):
            requests.append(fields)
        elif fields["dir"] == "reply":
            if fields["id"] in replies:
                raise ValueError("duplicate reply")
            replies[fields["id"]] = fields
    if len(requests) != 2 or component.encode("utf-16le") not in bytes.fromhex(requests[-1]["hex"]):
        raise ValueError("unexpected Activity destination")
    for request in requests:
        reply = replies.get(request["id"])
        if not reply or (reply["status"], reply["objects"], bytes.fromhex(reply["hex"])) != ("0", "-", bytes(8)):
            raise ValueError("missing START_SUCCESS")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", action="store_true", help="explicit SystemServer reference collection")
    parser.add_argument("--case", action="append", choices=ITEMS)
    parser.add_argument("--binary", type=Path, help="specific audit build")
    parser.add_argument("--binary-sha256", help="digest fixed before collection")
    parser.add_argument("--extended-capture", action="store_true", help="capture managed modal and audio reference")
    args = parser.parse_args()
    if bool(args.binary) != bool(args.binary_sha256) or (args.binary_sha256 and not re.fullmatch(r"[0-9a-f]{64}", args.binary_sha256)):
        parser.error("--binary and --binary-sha256 require each other")
    if args.extended_capture and not args.reference:
        parser.error("--extended-capture requires --reference")
    regime = "systemserver" if args.reference else "quickcore"
    if idle() < 60:
        return 3
    directory = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    cases = [[batch.Case(name, "AET-169", regime + " · " + name,
                         lambda path: collect(path, regime, args.binary.resolve() if args.binary else None,
                                              args.binary_sha256, args.extended_capture))]
             for name in dict.fromkeys(args.case or ITEMS)]
    return batch.run(cases, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
