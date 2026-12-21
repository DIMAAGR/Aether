"""AET-169. One local Counter click in QuickCore or an explicit keyboard reference."""
import argparse
import os
import secrets
from pathlib import Path
import subprocess
import sys

from measure import idle

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
import batch  # noqa: E402
import suite_store  # noqa: E402


def keyboard_replies(lines):
    pending = {}
    replies = {}
    for line in lines:
        if not line.startswith("binder-capture "):
            continue
        fields = dict(item.split("=", 1) for item in line.split()[1:])
        identity = fields["id"]
        if fields["dir"] == "request":
            if (fields["sender"] == "dev.aether.probes.counter" and fields["target"] == "system_server"
                    and fields["interface"] == "android.hardware.input.IInputManager"):
                if identity in pending:
                    raise ValueError("duplicate input request")
                pending[identity] = int(fields["code"])
        elif fields["dir"] == "reply" and identity in pending:
            code = pending.pop(identity)
            data = bytes.fromhex(fields["hex"])
            if fields["status"] != "0" or fields["objects"] != "-" or data[:4] != bytes(4):
                raise ValueError(f"failed input operation {code}")
            replies.setdefault(code, []).append(data)
    if pending or not {24, 3, 2}.issubset(replies):
        raise ValueError(f"incomplete input reference, got {sorted(replies)}")
    return replies


def collect(path, keyboard=False):
    path.mkdir(mode=0o700)
    # AET-069, 1080x2400. Scope the point to the instrumented drawable.
    script = path / "click.txt"
    action = "key a" if keyboard else "tap 540 1260"
    script.write_text(f"wait 800\n{action}\nwait 1500\nclose\n")
    command = [ROOT / "target/audit-169/release/aether", "run", "counter",
               "--regime", "systemserver" if keyboard else "quickcore", "-l", "--hold", "25"]
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env.update(AETHER_APP_SCRIPT=str(script.resolve()), AETHER_BINDER_COUNT="1")
    if keyboard:
        env["AETHER_BINDER_CAPTURE"] = "android.hardware.input.IInputManager:1,2,3,24"
    with (path / "stdout.log").open("wb") as out, (path / "stderr.log").open("wb") as err:
        result = subprocess.run(command, cwd=ROOT, stdout=out, stderr=err, env=env)
    (path / "exit.txt").write_text(str(result.returncode) + "\n")
    result.check_returncode()
    _, session = batch.sessions(path)
    output = (session / "preview.stdout").read_text()
    if keyboard:
        if output.count(" key=0 ") != 1 or "script complete steps=4" not in output:
            raise RuntimeError("incomplete local key sequence")
        with (session / "authority.stderr").open(errors="replace") as stream:
            keyboard_replies(stream)
    elif ("drawable=1080x2400" not in output or output.count(" tap x=") != 1
            or "script complete steps=4" not in output):
        raise RuntimeError("incomplete click diagnostic")
    if keyboard:
        (path.parent / ".keep").write_text("AET-169 G10.3aa · teclado de referência\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--keyboard-reference", action="store_true")
    keyboard = parser.parse_args().keyboard_reference
    if idle() < 60:
        return 3
    run = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    name = "keyboard-reference" if keyboard else "click"
    title = "Referência Binder do teclado virtual" if keyboard else "Diagnóstico de um toque"
    case = batch.Case(name, "AET-169", title, lambda path: collect(path, keyboard))
    return batch.run([[case]], run, workers=1)


if __name__ == "__main__":
    sys.exit(main())
