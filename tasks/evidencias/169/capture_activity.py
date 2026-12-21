"""AET-169 G12.4ad/ai. Collect SystemServer handoffs or diagnose guarded QuickCore navigation."""
from pathlib import Path
import argparse
import hashlib
import json
import os
import re
import secrets
import subprocess
import sys

from measure import idle

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
import batch  # noqa: E402
import suite_store  # noqa: E402

CONTROLLER = "android.app.IActivityClientController"
SPEC = ";".join((
    "android.app.IActivityTaskManager:1",
    "android.app.IApplicationThread:5,54",
    "android.app.IActivityManager:25,26,31",
    "android.content.pm.IPackageManager:11,14,15,35",
    "android.os.storage.IStorageManager:30,35",
))


def activity_handle(data, offset):
    # ARM64 flat_binder_object and stability. Handles are local to the sender.
    if (offset < 0 or offset % 4 or offset + 28 > len(data)
            or data[offset:offset + 4] != bytes.fromhex("852a6873")):
        raise ValueError("missing Activity handle")
    handle = int.from_bytes(data[offset + 8:offset + 12], "little")
    if not 0 < handle <= 0x7fffffff:
        raise ValueError("invalid Activity handle")
    return handle


def launches(lines, *, picker=False):
    source = None
    paused = None
    pause_ok = stopped = False
    found = []
    pending = set()
    seen = set()
    for line in lines:
        if not line.startswith("binder-capture "):
            continue
        fields = dict(item.split("=", 1) for item in line.split()[1:])
        from_app = (fields["dir"] == "request" and fields["sender"] == "org.fossify.math"
                    and fields["target"] == "system_server")
        if (from_app and fields["code"] == "1"
                and fields["interface"] == "android.app.IActivityTaskManager"):
            parcel = bytes.fromhex(fields["hex"])
            first, second = map(int, fields["objects"].split(","))
            if (fields["id"] in seen or first < 0 or first % 4 or second % 4
                    or first + 24 > second or second + 24 > len(parcel)):
                raise ValueError("invalid startActivity objects or request id")
            seen.add(fields["id"])
            pending.add(fields["id"])
            found.append(parcel)
            if picker and len(found) == 2:
                source = activity_handle(parcel, second)
        elif (source is not None and from_app and fields["interface"] == CONTROLLER
              and fields["code"] in ("5", "6")):
            data = bytes.fromhex(fields["hex"])
            objects = list(map(int, fields["objects"].split(",")))
            if activity_handle(data, objects[0]) != source:
                continue
            if fields["id"] in seen:
                raise ValueError("replayed lifecycle request")
            seen.add(fields["id"])
            if fields["code"] == "5":
                if paused is not None or len(objects) != 1 or objects[0] + 28 != len(data):
                    raise ValueError("unexpected pause")
                paused = fields["id"]
            else:
                # activityStopped is one-way. Do not decode saved state or
                # require the synchronous pause reply to have arrived yet.
                if paused is None or stopped or len(data) < objects[0] + 40:
                    raise ValueError("unexpected stop")
                stopped = True
        elif fields["dir"] == "reply" and fields["id"] == paused:
            if (pause_ok or fields["status"] != "0" or fields["objects"] != "-"
                    or bytes.fromhex(fields["hex"]) != bytes(4)):
                raise ValueError("failed pause")
            pause_ok = True
        elif fields["dir"] == "reply" and fields["id"] in seen:
            if fields["id"] not in pending:
                raise ValueError("duplicate startActivity reply")
            if (fields["status"], fields["objects"], bytes.fromhex(fields["hex"])) != ("0", "-", bytes(8)):
                raise ValueError("startActivity did not return START_SUCCESS")
            pending.remove(fields["id"])
    if pending:
        raise ValueError("missing startActivity reply")
    if picker and not (pause_ok and stopped):
        raise ValueError("missing pause or stop for the picker caller")
    return found


def modal_frame(line):
    receipt = re.fullmatch(r"panel receipt=(\d+) alpha=(\S+) time=(\S+)", line)
    if receipt and 0 < float(receipt[2]) <= 1 and float(receipt[3]) > 0:
        serial = int(receipt[1])
        if 1 << 61 < serial < 1 << 62:
            return serial + (1 << 62)
    return None


def menu_presented(output):
    # Modal serials carry both the panel and modal bits. Require the same
    # serial in the presenter's receipt and the snapshot after our tap.
    lines = output.splitlines()
    taps = [i for i, line in enumerate(lines) if " tap x=" in line]
    if len(taps) != 1 or not lines[taps[0]].startswith("script step=3 tap x=1022 y=80 "):
        return False
    if not any("step=2 match=d6f4bd1971a83645 " in line for line in lines[:taps[0]]):
        return False
    active = None
    for i in range(taps[0] + 1, len(lines)):
        line = lines[i]
        if line.startswith("panel receipt="):
            active = modal_frame(line)
        if active and line == f"script panel frame={active}" and i + 2 < len(lines):
            return (lines[i + 1].startswith(f"script step=5 snapshot=menu frame={active} ")
                    and lines[i + 2].startswith("script complete steps=6 "))
    return False


def picker_script(direct):
    steps = ["wait 800", "match 867 40 80 80 07f808f10692fe1fd15d0314edbf507ebcfb75d6ffa5e674ee6d0ca10f54655e",
             "tap 907 80", "wait 2000"]
    if direct:
        steps.append("snapshot picker")
    return "\n".join([*steps, "close", ""])


def picker_image(output):
    # A laboratory image for choosing a future return control. A changed
    # drawable alone does not establish which Activity supplied its content.
    tap = re.search(r"^script step=3 tap x=907 y=80 frame=(\d+) ", output, re.M)
    image = re.search(r"^script step=5 snapshot=picker frame=(\d+) ", output, re.M)
    return bool(tap and image and output.count(" tap x=") == 1
                and "step=2 match=07f808f10692fe1f " in output[:tap.start()]
                and tap.end() < image.start() and int(tap[1]) < int(image[1]) < 1 << 62
                and "script complete steps=6 " in output[image.end():])


def return_image(output):
    steps = ["match=07f808f10692fe1f", "tap x=134 y=1332", "tap x=944 y=1944",
             "tap x=404 y=1332", "match=6d1baa8419e97255", "snapshot=expression", "tap x=907 y=80",
             "match=e69e9dfbe13b036b", "snapshot=converter", "tap x=74 y=80",
             "match=6d1baa8419e97255", "snapshot=returned"]
    frames = []
    messages = [line for line in output.splitlines() if line.startswith("script step=")
                and " wait=" not in line and " waiting " not in line]
    if len(messages) != len(steps) or "script complete steps=16 " not in output:
        return False
    for number, step, line in zip([2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 14, 15], steps, messages, strict=True):
        match = re.fullmatch(f"script step={number} " + re.escape(step) + r" frame=(\d+) .*", line)
        if not match or not 0 < int(match[1]) < 1 << 62:
            return False
        frames.append(int(match[1]))
    return (frames == sorted(frames) and frames[6] < frames[7] and frames[9] < frames[10]
            and frames[4] == frames[5] and frames[7] == frames[8] and frames[10] == frames[11])


def run_session(path, command, env):
    binary = Path(command[0])
    with binary.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    (path / "argv.json").write_text(json.dumps(list(map(str, command))) + "\n")
    (path / "binary.sha256").write_text(digest + "\n")
    script = env.get("AETHER_APP_SCRIPT")
    if script:
        (path / "script.sha256").write_text(hashlib.sha256(Path(script).read_bytes()).hexdigest() + "\n")
    with (path / "version.stdout").open("wb") as out, (path / "version.stderr").open("wb") as err:
        version = subprocess.run([binary, "--version"], cwd=ROOT, stdout=out, stderr=err, env=env)
    (path / "version.exit").write_text(str(version.returncode) + "\n")
    version.check_returncode()
    with (path / "stdout.log").open("wb") as out, (path / "stderr.log").open("wb") as err:
        with subprocess.Popen(command, cwd=ROOT, stdout=out, stderr=err, env=env) as child:
            (path / "cli.pid").write_text(f"{child.pid}\n")
            code = child.wait()
    (path / "exit.txt").write_text(f"{code}\n")
    if code:
        raise subprocess.CalledProcessError(code, command)
    with binary.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
            raise ValueError("binary changed during the session")
    sessions = batch.sessions(path)
    if len(sessions) != 2 or not (sessions[1] / "authority.stderr").is_file():
        raise RuntimeError("missing reference session")
    return sessions


def collect(path, picker=False, menu=False, direct=False, back=False):
    path.mkdir(mode=0o700)
    interactive = picker or menu or back
    binary = "target/audit-169/release/aether" if interactive else "target/release/aether"
    command = [ROOT / binary, "run", "org.fossify.math",
               "--regime", "quickcore" if direct else "systemserver", "-l", "--hold", "25" if interactive else "3"]
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    callbacks = "1,2,4,5,6,7,15,21" if picker else "1,2,4,5,7,15,21"
    env["AETHER_BINDER_CAPTURE"] = f"{SPEC};{CONTROLLER}:{callbacks}"
    if interactive:
        # 20261219-220302-calculator-snapshot / c3c3fa0d, 1080x2400. The
        # reference bitmap is required before sending any local event.
        if back:
            script = Path(__file__).with_name("calculator-return-1080x2400.script")
        elif menu:
            script = path / "menu.txt"
            script.write_text("wait 800\nmatch 982 40 80 80 "
                              "d6f4bd1971a83645fdfcdb6d855e40ce667e2a6f07daa21b728dc3c37c0a5e5c\n"
                              "tap 1022 80\nwait 2000\npanel menu\nclose\n")
        else:
            script = path / "picker.txt"
            script.write_text(picker_script(direct))
        env["AETHER_APP_SCRIPT"] = str(script.resolve())
        if direct:
            # Do not collect the app's saved state.
            del env["AETHER_BINDER_CAPTURE"]
            env["AETHER_BINDER_COUNT"] = "1"
        else:
            env["AETHER_BINDER_CAPTURE"] += ";android.view.IWindowSession:2,4,6,10"
    sessions = run_session(path, command, env)
    if direct:
        output = (sessions[1] / "preview.stdout").read_text()
        verify = return_image if back else menu_presented if menu else picker_image
        if not verify(output):
            raise RuntimeError("missing post-tap drawable")
        return
    with (sessions[1] / "authority.stderr").open(errors="replace") as stream:
        calls = launches(stream, picker=picker)
    if menu:
        output = (sessions[1] / "preview.stdout").read_text()
        if not menu_presented(output):
            raise RuntimeError("incomplete menu input")
    expected = ["MainActivity"]
    if picker:
        output = (sessions[1] / "preview.stdout").read_text()
        if (output.count(" tap x=") != 1 or "script complete steps=5" not in output
                or "match=07f808f10692fe1f" not in output):
            raise RuntimeError("incomplete picker input")
        expected.append("UnitConverterPickerActivity")
    if len(calls) != len(expected) or any(
            ("org.fossify.math.activities." + name).encode("utf-16le") not in data
            for name, data in zip(expected, calls)):
        raise RuntimeError("unexpected startActivity sequence")
    label = "G12.4am" if menu else "G12.4ai" if picker else "G12.4ad"
    (path.parent / ".keep").write_text(f"AET-169 {label} · referência local da transição de Activity\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--picker", action="store_true")
    modes.add_argument("--menu", action="store_true")
    modes.add_argument("--back", action="store_true", help="direct return with an unfinished expression")
    parser.add_argument("--direct", action="store_true", help="QuickCore diagnostic only")
    args = parser.parse_args()
    if args.back and not args.direct:
        parser.error("--back requires --direct")
    if args.direct and not (args.menu or args.picker or args.back):
        parser.error("--direct requires --menu, --picker or --back")
    picker, menu = args.picker, args.menu
    if idle() < 60:
        print("aguardando ociosidade para coletar a referência")
        return 3
    run = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    title = "Referência Binder de Activity" + (" menu" if menu else " após toque" if picker else "")
    if args.direct:
        title = "Diagnóstico QuickCore · " + ("menu" if menu else "retorno" if args.back else "conversor")
    case = batch.Case("handoff", "AET-169", title, lambda path: collect(path, picker, menu, args.direct, args.back))
    return batch.run([[case]], run, workers=1)


if __name__ == "__main__":
    sys.exit(main())
