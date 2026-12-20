"""G12.4al: opaque Activity transition and return, observed from app callbacks."""
import secrets
import sys

from probe_apk import ROOT, batch, instrument, suite_store

SOURCE = ROOT / "tests/fixtures/quickcore/lifecycle"
PACKAGE = "dev.aether.probes.lifecycle"


def validate(output):
    prefix = "INSTRUMENTATION_RESULT: events="
    lines = output.splitlines()
    if lines.count("INSTRUMENTATION_CODE: -1") != 1:
        raise ValueError("incomplete instrumentation")
    trace, = [line[len(prefix):] for line in lines if line.startswith(prefix)]
    identity = None
    events = []
    for row in trace.split("|"):
        event, pid, tid, task, finishing = row.split(",")
        if identity is None:
            identity = pid, tid, task
        if (identity != (pid, tid, task) or pid != tid or int(pid) <= 0 or int(task) < 0
                or finishing not in ("true", "false")):
            raise ValueError("changed task or main thread")
        events.append(event + ("!" if finishing == "true" else ""))
    # The commit callback is a renderer observation, not an on-screen receipt.
    if events.count("b.frame") != 1 or not events.index("b.resume") < events.index("b.frame") < events.index("b.pause!"):
        raise ValueError("missing child frame during resumed interval")
    events.remove("b.frame")
    if events != ("a.create a.start a.resume a.frame a.pause b.create b.start b.resume "
                  "a.stop a.save b.pause! a.restart a.start a.resume b.stop! b.destroy! "
                  "a.pause! a.stop! a.destroy!").split():
        raise ValueError("unexpected lifecycle order or finishing state")


def collect(path):
    instrument(path, SOURCE, PACKAGE, "LifecycleProbe", validate)


if __name__ == "__main__":
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("lifecycle", "AET-169", "Pausa e retorno no Android", collect)
    sys.exit(batch.run([[case]], folder, workers=1))
