"""Exercise own SDK TextClassifier.NO_OP and isolated session lifetime."""
import re
import secrets
import sys

from probe_apk import ROOT, batch, instrument, suite_store

PACKAGE = "dev.aether.probes.textclassification"
PREFIX = "INSTRUMENTATION_RESULT: classification="
FIELDS = ("package", "pid", "uid", "contextUid", "defaultNoOp", "override", "selection", "classification",
          "links", "destroy", "refused", "survivor", "restored")


def validate(output):
    lines = output.splitlines()
    if any(pattern.search(line.encode()) for line in lines for _, pattern in batch.FATAL):
        raise ValueError("fatal instrumentation log")
    results = [line for line in lines if line.startswith("INSTRUMENTATION_RESULT:")]
    codes = [line for line in lines if line.startswith("INSTRUMENTATION_CODE:")]
    if (len(results) != 1 or not results[0].startswith(PREFIX) or codes != ["INSTRUMENTATION_CODE: -1"]
            or lines.index(results[0]) >= lines.index(codes[0])):
        raise ValueError("missing own result")
    if any(line.startswith(("INSTRUMENTATION_FAILED", "INSTRUMENTATION_ABORTED")) for line in lines):
        raise ValueError("failed instrumentation")
    fields = [part.split("=", 1) for part in results[0][len(PREFIX):].split("|")]
    if any(len(part) != 2 for part in fields) or tuple(k for k, _ in fields) != FIELDS:
        raise ValueError("unexpected report fields")
    row = dict(fields)
    if row["package"] != PACKAGE or not all(re.fullmatch(r"[0-9]+", row[k]) for k in ("pid", "uid", "contextUid")):
        raise ValueError("wrong app identity")
    if int(row["pid"]) <= 0 or not 10000 <= int(row["uid"]) < 20000 or row["uid"] != row["contextUid"]:
        raise ValueError("wrong ordinary process")
    if row["defaultNoOp"] not in ("true", "false") or any(row[k] != "true" for k in FIELDS[5:]):
        raise ValueError("fallback or session contract failed")
    return row["defaultNoOp"]


def collect(path):
    instrument(path, ROOT / "tests/fixtures/quickcore/textclassification", PACKAGE, "TextClassificationProbe", validate)
    (path.parent / ".keep").write_text("AET-169 TextClassifier SDK NO_OP reference\n")


if __name__ == "__main__":
    lot = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    sys.exit(batch.run([[batch.Case("textclassification", "AET-169", "Own TextClassifier SDK fallback", collect)]], lot, workers=1))
