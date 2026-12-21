"""G10.3b: observe the ordinary app UiModeManager SDK on the dedicated API 35 AVD."""
import secrets
import struct
import sys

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


def validate(output):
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
    if any(len(pair) != 2 for pair in pairs) or tuple(key for key, _ in pairs) != FIELDS:
        raise ValueError("unexpected or incomplete UI mode report")
    report = dict(pairs)
    if report["package"] != PACKAGE or report["unlocked"] != "true" or report["sameManager"] != "true":
        raise ValueError("UI mode setup changed")
    numeric = {key: value for key, value in pairs if key not in {"package", "unlocked", "sameManager"}}
    if any(not value.isascii() or not value.isdecimal() or len(value) > 10 for value in numeric.values()):
        raise ValueError("invalid numeric observation")
    values = {key: int(value) for key, value in numeric.items()}
    if (values["pid"] <= 0 or not 10000 <= values["uid"] < 20000
            or values["uid"] != values["contextUid"]
            or values["pid"] != values["finalPid"] or values["uid"] != values["finalUid"]):
        raise ValueError("app identity changed or not an ordinary user-0 app")
    for field in ("configuration", "mode", "night", "contrastBits"):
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
    if values["firstCallbacks"] or values["secondCallbacks"]:
        raise ValueError("contrast changed or delivered an unsolicited callback")
    return values


if __name__ == "__main__":
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("uimode", "AET-169", "Perfil UI imutável via UiModeManager",
                      lambda path: instrument(path, SOURCE, PACKAGE, "UiModeProbe", validate))
    sys.exit(batch.run([[case]], folder, workers=1))
