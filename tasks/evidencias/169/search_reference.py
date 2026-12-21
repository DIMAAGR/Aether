"""G10.3b: own SDK SearchManager contract on the dedicated Android reference.

The instrumentation does not launch an Activity or query global search lists.
Running this script builds, installs, instruments and removes the own fixture;
only the parser tests are offline. The reference AVD must already be ready.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import secrets
import sys

from probe_apk import ROOT, batch, instrument, suite_store

SOURCE = ROOT / "tests/fixtures/quickcore/search"
PACKAGE = "dev.aether.probes.search"
PREFIX = "INSTRUMENTATION_RESULT: search="
FINAL = "INSTRUMENTATION_CODE: -1"
FIELDS = (
    "package", "pid", "uid", "contextUid", "unlocked", "sameManager",
    "applicationMetadataAbsent", "plainDeclared", "noMetadataDeclared",
    "positiveDeclared", "referenceDeclared", "actionsMatch", "absentNotFound",
    "foreignNotFound", "plainBefore", "noMetadataBefore", "absentBefore",
    "nullBefore", "foreignBefore", "firstPositive", "attempts", "positiveMatch",
    "referenceMatch", "positiveRepeated", "plainAfter", "noMetadataAfter",
    "absentAfter", "nullAfter", "foreignAfter", "finalPid", "finalUid",
)
NUMBERS = {"pid", "uid", "contextUid", "attempts", "finalPid", "finalUid"}


def validate(output):
    lines = output.splitlines()
    # The shared suite scans stderr. An Android instrumentation can emit a
    # fatal exception on stdout, so apply the same patterns to that report.
    if any(pattern.search(line.encode()) for line in lines for _, pattern in batch.FATAL):
        raise ValueError("fatal Android instrumentation output")
    if any(line.startswith(("INSTRUMENTATION_FAILED", "INSTRUMENTATION_ABORTED",
                            "INSTRUMENTATION_RESULT: shortMsg=")) for line in lines):
        raise ValueError("failed instrumentation")
    exits = [index for index, line in enumerate(lines) if line.startswith("INSTRUMENTATION_CODE:")]
    results = [index for index, line in enumerate(lines) if line.startswith("INSTRUMENTATION_RESULT:")]
    if (len(exits) != 1 or lines[exits[0]] != FINAL or len(results) != 1
            or results[0] >= exits[0] or not lines[results[0]].startswith(PREFIX)):
        raise ValueError("incomplete or ambiguous instrumentation")
    fields = [field.split("=", 1) for field in lines[results[0]][len(PREFIX):].split("|")]
    if any(len(field) != 2 for field in fields) or tuple(key for key, _ in fields) != FIELDS:
        raise ValueError("unexpected or incomplete search report")
    report = dict(fields)
    if report["package"] != PACKAGE:
        raise ValueError("unexpected package")
    if any(not report[key].isascii() or not report[key].isdecimal() for key in NUMBERS):
        raise ValueError("invalid numeric observations")
    pid, uid = int(report["pid"]), int(report["uid"])
    if (pid <= 0 or not 10000 <= uid < 20000 or int(report["contextUid"]) != uid
            or int(report["finalPid"]) != pid or int(report["finalUid"]) != uid):
        raise ValueError("app identity changed or not an ordinary user-0 app")
    if any(report[key] != "true" for key in set(FIELDS) - NUMBERS - {"package", "firstPositive"}):
        raise ValueError("unexpected search result or metadata")
    attempts = int(report["attempts"])
    if not 1 <= attempts <= 20 or report["firstPositive"] != ("true" if attempts == 1 else "false"):
        raise ValueError("inconsistent searchable readiness")
    return attempts


def load_prepared(directory):
    """Recover the own fixture previously built and verified in this checkout."""
    directory = Path(directory)
    metadata = json.loads((directory / "prepared.json").read_text())
    def digest(path):
        return hashlib.sha256(path.read_bytes()).hexdigest()
    source = {str(path.relative_to(SOURCE)): digest(path)
              for path in sorted(SOURCE.rglob("*")) if path.is_file()}
    apk = directory / "search-probe.apk"
    if (metadata.get("package") != PACKAGE or metadata.get("source") != source
            or apk.is_symlink() or metadata.get("sha256") != digest(apk)):
        raise ValueError("prepared fixture identity or sources changed")
    for step in ("signed-identity", "verify"):
        if (directory / (step + ".exit")).read_text().strip() != "0":
            raise ValueError("prepared fixture verification incomplete")
    identity = (directory / "signed-identity.stdout").read_text().split()[0]
    certs = re.findall(r"^Signer #\d+ certificate SHA-256 digest: ([a-f0-9]{64})$",
                       (directory / "verify.stdout").read_text(), re.M)
    if identity != metadata["sha256"] or len(certs) != 1:
        raise ValueError("prepared fixture digest or signer evidence changed")
    return apk, identity, certs[0]


def collect(path, prepared=None):
    instrument(path, SOURCE, PACKAGE, "SearchProbe", validate, prepared=prepared)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prepared", type=Path, help="previously built own fixture and verification logs")
    args = parser.parse_args()
    prepared = None if args.prepared is None else load_prepared(args.prepared)
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("search", "AET-169", "Busca do próprio componente no Android",
                      lambda path: collect(path, prepared))
    sys.exit(batch.run([[case]], folder, workers=1))
