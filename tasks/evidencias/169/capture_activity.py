"""AET-169 G12.4ad/ai. Collect SystemServer handoffs, optionally after one guarded local tap."""
from pathlib import Path
import argparse
import os
import subprocess
import sys
from datetime import datetime, timezone

from measure import idle

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
import batch  # noqa: E402
import suite_store  # noqa: E402

SPEC = ";".join((
    "android.app.IActivityTaskManager:1",
    "android.app.IApplicationThread:5,54",
    "android.app.IActivityManager:25,26,31",
    "android.app.IActivityClientController:1,2,4,5,7,15,21",
    "android.content.pm.IPackageManager:11,14,15,35",
    "android.os.storage.IStorageManager:30,35",
))


def launches(lines):
    found = []
    pending = set()
    seen = set()
    for line in lines:
        if not line.startswith("binder-capture "):
            continue
        fields = dict(item.split("=", 1) for item in line.split()[1:])
        if (fields.get("dir") == "request" and fields["sender"] == "org.fossify.math"
                and fields["target"] == "system_server" and fields["code"] == "1"
                and fields["interface"] == "android.app.IActivityTaskManager"):
            parcel = bytes.fromhex(fields["hex"])
            first, second = map(int, fields["objects"].split(","))
            if (fields["id"] in seen or first < 0 or first % 4 or second % 4
                    or first + 24 > second or second + 24 > len(parcel)):
                raise ValueError("invalid startActivity objects or request id")
            seen.add(fields["id"])
            pending.add(fields["id"])
            found.append(parcel)
        elif fields["dir"] == "reply" and fields["id"] in seen:
            if fields["id"] not in pending:
                raise ValueError("duplicate startActivity reply")
            if (fields["status"], fields["objects"], bytes.fromhex(fields["hex"])) != ("0", "-", bytes(8)):
                raise ValueError("startActivity did not return START_SUCCESS")
            pending.remove(fields["id"])
    if pending:
        raise ValueError("missing startActivity reply")
    return found


def collect(path, picker=False):
    path.mkdir(mode=0o700)
    label = "G12.4ai" if picker else "G12.4ad"
    (path.parent / ".keep").write_text(f"AET-169 {label} · referência local da transição de Activity\n")
    binary = "target/audit-169/release/aether" if picker else "target/release/aether"
    command = [ROOT / binary, "run", "org.fossify.math",
               "--regime", "systemserver", "-l", "--hold", "25" if picker else "3"]
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env["AETHER_BINDER_CAPTURE"] = SPEC
    if picker:
        # 20261219-220302-calculator-snapshot / c3c3fa0d, 1080x2400. The
        # reference bitmap is required before sending any local event.
        script = path / "picker.txt"
        script.write_text("wait 800\nmatch 867 40 80 80 "
                          "07f808f10692fe1fd15d0314edbf507ebcfb75d6ffa5e674ee6d0ca10f54655e\n"
                          "tap 907 80\nwait 2000\nclose\n")
        env["AETHER_APP_SCRIPT"] = str(script.resolve())
        env["AETHER_BINDER_CAPTURE"] += ";android.view.IWindowSession:2,4,6,10"
    with (path / "stdout.log").open("wb") as out, (path / "stderr.log").open("wb") as err:
        result = subprocess.run(command, cwd=ROOT, stdout=out, stderr=err, env=env)
    (path / "exit.txt").write_text(str(result.returncode) + "\n")
    result.check_returncode()
    sessions = batch.sessions(path)
    if len(sessions) != 2 or not (sessions[1] / "authority.stderr").is_file():
        raise RuntimeError("missing reference session")
    with (sessions[1] / "authority.stderr").open(errors="replace") as stream:
        calls = launches(stream)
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picker", action="store_true")
    picker = parser.parse_args().picker
    if idle() < 60:
        print("aguardando ociosidade para coletar a referência")
        return 3
    directory = suite_store.ROOT / "suites" / "aet-169"
    directory.mkdir(parents=True, exist_ok=True)
    name = "picker" if picker else "activity"
    run = directory / datetime.now(timezone.utc).strftime(f"%Y%m%d-%H%M%S-{name}-reference")
    case = batch.Case("handoff", "AET-169", "Referência Binder de Activity", lambda path: collect(path, picker))
    status = batch.run([[case]], run, workers=1)
    suite_store.collect(suite_store.ROOT, run)
    return status


if __name__ == "__main__":
    sys.exit(main())
