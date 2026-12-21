"""Own-app SDK/Parcel reference for the observed read-only UiMode and Search calls."""
import math
import re
import secrets
import struct
import sys

from probe_apk import ROOT, batch, instrument, suite_store

PACKAGE = "dev.aether.probes.parcelread"
SOURCE = ROOT / "tests/fixtures/quickcore/parcel-read"
PREFIX = "INSTRUMENTATION_RESULT: parcelread="
UI = "android.app.IUiModeManager"
SEARCH = "android.app.ISearchManager"


def string16(value):
    encoded = value.encode("utf-16le") + b"\x00\x00"
    return struct.pack("<i", len(value.encode("utf-16le")) // 2) + encoded + bytes((-len(encoded)) % 4)


def verify_wire(pair, descriptor, expected_tail, reply_value):
    halves = pair.split(",")
    if len(halves) != 2 or any(not re.fullmatch(r"(?:[0-9a-f]{2})+", value) for value in halves):
        raise ValueError("invalid Parcel hex")
    request, reply = map(bytes.fromhex, halves)
    if len(request) < 12 or struct.unpack_from("<I", request, 8)[0] != 0x53595354:
        raise ValueError("unexpected interface header")
    if request[12:] != string16(descriptor) + expected_tail:
        raise ValueError("unexpected token or request tail")
    if reply != struct.pack("<iI", 0, reply_value):
        raise ValueError("unexpected reply status, value or tail")


def validate(output):
    lines = output.splitlines()
    if any(pattern.search(line.encode()) for line in lines for _, pattern in batch.FATAL):
        raise ValueError("fatal instrumentation")
    if any(line.startswith(("INSTRUMENTATION_FAILED", "INSTRUMENTATION_ABORTED")) for line in lines):
        raise ValueError("failed instrumentation")
    results = [i for i, line in enumerate(lines) if line.startswith("INSTRUMENTATION_RESULT:")]
    exits = [i for i, line in enumerate(lines) if line.startswith("INSTRUMENTATION_CODE:")]
    if (len(results) != 1 or len(exits) != 1 or results[0] >= exits[0]
            or not lines[results[0]].startswith(PREFIX) or lines[exits[0]] != "INSTRUMENTATION_CODE: -1"):
        raise ValueError("incomplete instrumentation")
    fields = [field.split("=", 1) for field in lines[results[0]][len(PREFIX):].split("|")]
    names = ("package", "pid", "uid", "mode", "night", "contrast", "ui5", "ui7", "ui27", "searchOwn", "searchNull")
    if any(len(field) != 2 for field in fields) or tuple(key for key, _ in fields) != names:
        raise ValueError("invalid report")
    report = dict(fields)
    if report["package"] != PACKAGE or any(not re.fullmatch(r"[0-9]+", report[k]) for k in names[1:6]):
        raise ValueError("invalid identity or values")
    pid, uid, mode, night, contrast = (int(report[k]) for k in names[1:6])
    if pid <= 0 or not 10000 <= uid < 20000 or mode != 1 or night not in (1, 2) or contrast >= 2**32:
        raise ValueError("unmodelled reference profile")
    value = struct.unpack("<f", struct.pack("<I", contrast))[0]
    if not math.isfinite(value) or not -1 <= value <= 1:
        raise ValueError("unmodelled contrast")
    for key, number in (("ui5", mode), ("ui7", night), ("ui27", contrast)):
        verify_wire(report[key], UI, b"", number)
    own = struct.pack("<i", 1) + string16(PACKAGE) + string16(PACKAGE + ".ParcelReadProbe$PlainActivity")
    verify_wire(report["searchOwn"], SEARCH, own, 0)
    verify_wire(report["searchNull"], SEARCH, struct.pack("<i", 0), 0)


def collect(path):
    instrument(path, SOURCE, PACKAGE, "ParcelReadProbe", validate)
    (path.parent / ".keep").write_text("AET-169 · UiMode and Search read-only reference Parcels\n")


if __name__ == "__main__":
    directory = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("parcel-read", "AET-169", "UiMode/Search own-app read-only Binder parcels", collect)
    sys.exit(batch.run([[case]], directory, workers=1))
