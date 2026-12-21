"""G10.3b: observe the ordinary app UiModeManager SDK on the dedicated API 35 AVD."""
import argparse
import queue
import re
import secrets
import struct
import subprocess
import sys
import threading
import time

from probe_apk import ROOT, batch, instrument, suite_store

SOURCE = ROOT / "tests/fixtures/quickcore/uimode"
PACKAGE = "dev.aether.probes.uimode"
PREFIX = "INSTRUMENTATION_RESULT: uimode="
FIELDS = (
    "package", "pid", "uid", "contextUid", "unlocked", "sameManager",
    "configuration", "mode", "night", "contrastBits", "firstCallbacks",
    "secondCallbacks", "finalConfiguration", "finalMode", "finalNight",
    "finalContrastBits", "finalPid", "finalUid",
)
WIRE_FIELDS = ("objectOffset", "requestSize", "headerHex", "replyHex", "rawCalls", "rawCode", "rawFlags",
               "callerUid", "rawBits", "callbackHex")
HEX_FIELDS = {"headerHex", "replyHex", "callbackHex"}


def parcel_tail(value, descriptor):
    if not re.fullmatch(r"(?:[0-9a-f]{2})+", value):
        raise ValueError("invalid reference Parcel hex")
    data = bytes.fromhex(value)
    name = descriptor.encode("utf-16-le")
    end = (16 + len(name) + 2 + 3) & ~3
    if (len(data) < end or data[8:12] != b"TSYS" or struct.unpack_from("<i", data, 12)[0] != len(descriptor)
            or data[16:16+len(name)] != name or any(data[16+len(name):end])):
        raise ValueError("unexpected reference Parcel descriptor")
    return data[end:]


def validate(output, cycle=False, wire=False):
    lines = output.splitlines()
    if any(pattern.search(line.encode()) for line in lines for _, pattern in batch.FATAL):
        raise ValueError("fatal Android instrumentation output")
    if any(line.startswith(("INSTRUMENTATION_FAILED", "INSTRUMENTATION_ABORTED")) for line in lines):
        raise ValueError("failed instrumentation")
    results = [i for i, line in enumerate(lines) if line.startswith("INSTRUMENTATION_RESULT:")]
    exits = [i for i, line in enumerate(lines) if line.startswith("INSTRUMENTATION_CODE:")]
    if (len(results) != 1 or len(exits) != 1 or results[0] >= exits[0]
            or lines[exits[0]] != "INSTRUMENTATION_CODE: -1"
            or not lines[results[0]].startswith(PREFIX)):
        raise ValueError("incomplete or ambiguous instrumentation")
    pairs = [field.split("=", 1) for field in lines[results[0]][len(PREFIX):].split("|")]
    fields = FIELDS + (("targetBits", "callbackBits") if cycle else ()) + (WIRE_FIELDS if wire else ())
    if any(len(pair) != 2 for pair in pairs) or tuple(key for key, _ in pairs) != fields:
        raise ValueError("unexpected or incomplete UI mode report")
    report = dict(pairs)
    if report["package"] != PACKAGE or report["unlocked"] != "true" or report["sameManager"] != "true":
        raise ValueError("UI mode setup changed")
    numeric = {key: value for key, value in pairs if key not in {"package", "unlocked", "sameManager"} | HEX_FIELDS}
    if any(not value.isascii() or not value.isdecimal() or len(value) > 10 for value in numeric.values()):
        raise ValueError("invalid numeric observation")
    values = {key: int(value) for key, value in numeric.items()}
    if (values["pid"] <= 0 or not 10000 <= values["uid"] < 20000
            or values["uid"] != values["contextUid"]
            or values["pid"] != values["finalPid"] or values["uid"] != values["finalUid"]):
        raise ValueError("app identity changed or not an ordinary user-0 app")
    for field in ("configuration", "mode", "night") + (() if cycle else ("contrastBits",)):
        if values[field] != values["final" + field[0].upper() + field[1:]]:
            raise ValueError("reference UI policy changed during the probe")
    mode, night, config = values["mode"], values["night"], values["configuration"]
    if not 1 <= mode <= 7 or mode != config & 0x0f or night not in range(4):
        raise ValueError("inconsistent configuration and mode")
    if (night == 1 and config & 0x30 != 0x10) or (night == 2 and config & 0x30 != 0x20):
        raise ValueError("explicit night mode differs from configuration")
    bits = values["contrastBits"]
    if bits > 0xffffffff or not -1 <= struct.unpack(">f", struct.pack(">I", bits))[0] <= 1:
        raise ValueError("contrast outside the public SDK range")
    if cycle:
        target = values["targetBits"]
        if (target not in (1056964608, 3204448256) or target == bits
                or values["firstCallbacks"] != 0 or values["secondCallbacks"] != 1
                or values["callbackBits"] != target or values["finalContrastBits"] != target):
            raise ValueError("contrast cycle diverged")
        stages = [line for line in lines if line.startswith("INSTRUMENTATION_STATUS: contrastStage=")]
        if stages != ["INSTRUMENTATION_STATUS: contrastStage=ready", "INSTRUMENTATION_STATUS: contrastStage=changed"]:
            raise ValueError("missing or reordered contrast stages")
    elif values["firstCallbacks"] or values["secondCallbacks"]:
        raise ValueError("contrast changed or delivered an unsolicited callback")
    if wire:
        # IPCThreadState::transact sets TF_ACCEPT_FDS alongside TF_ONE_WAY.
        if (not cycle or values["rawCalls"] != 1 or values["rawCode"] != 1 or values["rawFlags"] != 0x11
                or values["callerUid"] != 1000 or values["rawBits"] != values["targetBits"]
                or values["objectOffset"] != len(report["headerHex"]) // 2
                or values["requestSize"] != values["objectOffset"] + 28
                or report["replyHex"] != "00000000"
                or parcel_tail(report["headerHex"], "android.app.IUiModeManager")
                or parcel_tail(report["callbackHex"], "android.app.IUiModeManagerCallback") != struct.pack("<I", values["targetBits"])):
            raise ValueError("reference callback wire contract diverged")
        values.update({key: report[key] for key in HEX_FIELDS})
    return values


def cycle_probe(path, run, adb, component, wire=False):
    if wire:
        (path.parent / ".keep").write_text("AET-169 UiMode callback reference\n")
    settings = (*adb, "shell", "settings", "--user", "0")
    original = run("contrast-before", *settings, "get", "secure", "contrast_level").strip()
    # The pinned AVD is the sole writer here. Refuse an unmodelled prior value.
    original_float = 0.0 if original == "null" else float(original)
    if not -1 <= original_float <= 1:
        raise ValueError("reference contrast outside SDK range")
    before = validate(run("before", *adb, "shell", "am", "instrument", "-w", component))
    bits = struct.unpack(">I", struct.pack(">f", original_float))[0]
    if before["contrastBits"] != bits:
        raise ValueError("reference settings and SDK disagree")
    target = "-0.5" if bits == 1056964608 else "0.5"
    expected = struct.unpack(">I", struct.pack(">f", float(target)))[0]
    argv = (*adb, "shell", "am", "instrument", "-w", "-e", "mode", "wire" if wire else "cycle", "-e", "target", target, component)
    events = queue.Queue()
    changed = False
    try:
        with (path / "cycle.stdout").open("xb") as stdout, (path / "cycle.stderr").open("xb") as stderr:
            with subprocess.Popen(argv, cwd=ROOT, stdout=subprocess.PIPE, stderr=stderr) as proc:
                def read():
                    for line in proc.stdout:
                        stdout.write(line)
                        stdout.flush()
                        if line.startswith(b"INSTRUMENTATION_STATUS: contrastStage="):
                            events.put(line.strip())
                    events.put(None)

                reader = threading.Thread(target=read)
                reader.start()
                try:
                    if events.get(timeout=30) != b"INSTRUMENTATION_STATUS: contrastStage=ready":
                        raise ValueError("reference listener not ready")
                    changed = True
                    run("contrast-change", *settings, "put", "secure", "contrast_level", target)
                    if events.get(timeout=15) != b"INSTRUMENTATION_STATUS: contrastStage=changed":
                        raise ValueError("reference listener did not receive the change")
                    start = time.monotonic()
                    run("contrast-repeat", *settings, "put", "secure", "contrast_level", target)
                    elapsed = time.monotonic() - start
                    (path / "repeat-seconds.txt").write_text(f"{elapsed:.6f}\n")
                    if elapsed >= 1 or proc.poll() is not None:
                        raise ValueError("repeated setting missed the live listener window")
                    proc.wait(timeout=15)
                finally:
                    if proc.poll() is None:
                        proc.kill()
                        proc.wait()
                    reader.join()
                    (path / "cycle.exit").write_text(f"{proc.returncode}\n")
                if proc.returncode != 0:
                    raise RuntimeError("contrast instrumentation failed")
        report = validate((path / "cycle.stdout").read_text(), cycle=True, wire=wire)
        if report["contrastBits"] != bits or report["targetBits"] != expected:
            raise ValueError("contrast cycle did not use the fixed values")
    finally:
        if changed:
            if original == "null":
                run("contrast-restore", *settings, "delete", "secure", "contrast_level")
            else:
                run("contrast-restore", *settings, "put", "secure", "contrast_level", original)
            if run("contrast-after", *settings, "get", "secure", "contrast_level").strip() != original:
                raise ValueError("reference contrast was not restored")
    after = validate(run("after", *adb, "shell", "am", "instrument", "-w", component))
    if (after["pid"] == report["pid"] or report["pid"] == before["pid"]
            or any(before[field] != after[field] for field in ("uid", "configuration", "mode", "night", "contrastBits"))):
        raise ValueError("reopened process diverged from the restored UI profile")
    if wire:
        (path / "wire.tsv").write_text("\t".join(WIRE_FIELDS) + "\n" + "\t".join(str(report[key]) for key in WIRE_FIELDS) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--cycle", action="store_true", help="change and restore contrast in the exclusive AVD")
    modes.add_argument("--wire", action="store_true", help="also observe an own callback Binder registration and delivery")
    args = parser.parse_args()
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    exercise = (lambda path, run, adb, component: cycle_probe(path, run, adb, component, wire=args.wire)) if args.cycle or args.wire else None
    case = batch.Case("uimode-wire" if args.wire else "uimode-cycle" if args.cycle else "uimode", "AET-169",
                      "Ciclo de listeners via UiModeManager" if exercise else "Perfil UI imutável via UiModeManager",
                      lambda path: instrument(path, SOURCE, PACKAGE, "UiModeProbe", validate,
                                              exercise=exercise))
    return batch.run([[case]], folder, workers=1)


if __name__ == "__main__":
    sys.exit(main())
