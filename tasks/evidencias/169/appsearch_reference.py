"""Local AppSearch CRUD and reopen on the exclusive API 35 reference."""
import secrets
import sys

from probe_apk import ROOT, batch, instrument, suite_store

PACKAGE = "dev.aether.probes.appsearch"
SOURCE = ROOT / "tests/fixtures/quickcore/appsearch"
PREFIX = "INSTRUMENTATION_RESULT: appsearch="
PHASES = ("write", "reopen", "empty")


def validate(output, phase):
    lines = output.splitlines()
    if any(pattern.search(line.encode()) for line in lines for _, pattern in batch.FATAL):
        raise ValueError("fatal instrumentation")
    if any(line.startswith(("INSTRUMENTATION_FAILED", "INSTRUMENTATION_ABORTED")) for line in lines):
        raise ValueError("failed instrumentation")
    results = [i for i, line in enumerate(lines) if line.startswith("INSTRUMENTATION_RESULT:")]
    exits = [i for i, line in enumerate(lines) if line.startswith("INSTRUMENTATION_CODE:")]
    if (len(results) != 1 or len(exits) != 1 or results[0] >= exits[0]
            or not lines[results[0]].startswith(PREFIX) or lines[exits[0]] != "INSTRUMENTATION_CODE: -1"):
        raise ValueError("missing or ambiguous instrumentation")
    fields = [field.split("=", 1) for field in lines[results[0]][len(PREFIX):].split("|")]
    expected = ("phase", "package", "pid", "uid", "schema", "documents", "hits", "missing", "usage", "removed")
    if any(len(field) != 2 for field in fields) or tuple(key for key, _ in fields) != expected:
        raise ValueError("invalid report")
    report = dict(fields)
    if report["phase"] != phase or report["package"] != PACKAGE:
        raise ValueError("unexpected phase or package")
    if any(not report[k].isascii() or not report[k].isdecimal() for k in expected[2:]):
        raise ValueError("invalid numeric measurement")
    values = {k: int(report[k]) for k in expected[2:]}
    if (values["pid"] <= 0 or not 10000 <= values["uid"] < 20000 or values["schema"] != 1
            or values["documents"] != (0 if phase == "empty" else 2)
            or values["hits"] != (0 if phase == "empty" else 1) or values["missing"] != 2
            or values["usage"] != (1 if phase == "write" else 0)
            or values["removed"] != (2 if phase == "reopen" else 0)):
        raise ValueError("unexpected AppSearch result")
    return values


def validate_reopen(reports):
    if len(reports) != 3 or len({r["uid"] for r in reports}) != 1 or len({r["pid"] for r in reports}) != 3:
        raise ValueError("AppSearch process or app identity did not reopen")


def exercise(path, run, adb, component):
    reports = []
    for phase in PHASES:
        reports.append(validate(run(phase, *adb, "shell", "am", "instrument", "-w",
                                    "-e", "phase", phase, component), phase))
    validate_reopen(reports)
    (path.parent / ".keep").write_text("AET-169 · SDK AppSearch CRUD and reopen\n")


if __name__ == "__main__":
    directory = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("appsearch", "AET-169", "AppSearch CRUD and reopen in own package",
                      lambda path: instrument(path, SOURCE, PACKAGE, "AppSearchProbe", validate, exercise=exercise))
    sys.exit(batch.run([[case]], directory, workers=1))
