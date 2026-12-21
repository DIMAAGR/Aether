"""Revalidate the one approved benchmark in the pinned priority diagnostic."""
import json
from pathlib import Path
import re
import secrets
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "169"))
from bench_regimes import HOST_COLUMNS, batch, check_bench, parse, suite_store
from matriz_validacao import recorded_session

SOURCE = "20261221-022731-1429cf12cc"
CASE = "priority-after"
VERSION = "0.10.15 (build 92)"
DIGEST = "8a715f36392b91502477741b3cb3558f9d9ad53ab56c3250954d1d40ab1e32f2"
ARGS = ["run", "org.fossify.math", "--regime", "quickcore", "--bench", "-l"]


def verify(root):
    if root.resolve() != root or root.name != SOURCE or root.parent.name != "aet-169":
        raise ValueError("unexpected source batch")
    events = [json.loads(line) for line in (root / "events.jsonl").read_text().splitlines()]
    final = [event for event in events if event.get("done") is True]
    statuses = {event["name"]: event["status"] for event in events if "name" in event}
    approvals = [event for event in events if event.get("name") == CASE and event.get("status") == "APPROVED"]
    if (final != [events[-1]] or final[0]["exit"] != 1 or statuses.get("priority-before") != "FAILED"
            or statuses.get(CASE) != "APPROVED" or len(approvals) != 1 or approvals[0]["component"] != "AET-169"):
        raise ValueError("source diagnostic states differ")
    case = root / CASE
    if case.resolve() != case or (case / "exit.txt").read_text().strip() != "0":
        raise ValueError("source case failed")
    if (json.loads((case / "argv.json").read_text())[1:] != ARGS
            or (case / "version.exit").read_text().strip() != "0"
            or (case / "version.stdout").read_text().strip() != "aether " + VERSION
            or (case / "binary.sha256").read_text().strip() != DIGEST):
        raise ValueError("source binary or invocation differs")
    output = (case / "stdout.log").read_text()
    conditions, values, app_pid = parse(output, "quickcore")
    if conditions[0] != VERSION or any(values[k] is not None for k in HOST_COLUMNS + (
            "max_fds", "peak_fds", "idle_fds", "complete_fd_samples", "total_fd_samples")):
        raise ValueError("unexpected fields for historical build")
    cli_pid = int((case / "cli.pid").read_text())
    session = recorded_session(case)
    if session.parent != case or session.resolve() != session:
        raise ValueError("source session not archived in the case")
    plan = json.loads((session / "regime.json").read_text())
    if plan["regime"] != "quickcore":
        raise ValueError("source regime differs")
    check_bench(session, plan, cli_pid, app_pid, 92)
    preview = (session / "preview.stdout").read_text().splitlines()
    start = [line for line in preview if line.startswith("startup pid=")]
    first = [line for line in preview if line.startswith("presented=")]
    lifecycle = [line for line in preview if line.startswith("bench idle ") or line in ("close sent", "revoked")]
    if (len(start) != 1 or not first or not re.fullmatch(rf"startup pid={app_pid} frame=[1-9]\d* received=\d+ presented=\d+", start[0])
            or not first[0].startswith("presented=" + start[0].split()[2].split("=")[1] + " time=")
            or lifecycle != ["bench idle completed", "close sent", "revoked"] or preview[-1] != "revoked"
            or batch.fatal(case)):
        raise ValueError("source receipt, withdrawal or fatal check failed")
    return dict(source=SOURCE, source_case=CASE, source_exit=1, session=session.name,
                app_pid=app_pid, cli_pid=cli_pid, regime="quickcore", version=conditions[0],
                pressure=conditions[1], power=conditions[2], binary_sha256=DIGEST, metrics=values)


def collect(path):
    result = verify(suite_store.ROOT / "suites/aet-169" / SOURCE)
    path.mkdir(mode=0o700)
    (path / "summary.json").write_text(json.dumps(result, indent=2, allow_nan=False) + "\n")
    print(json.dumps(result, allow_nan=False))
    (path.parent / ".keep").write_text("AET-147 · historical individual benchmark replay\n")


if __name__ == "__main__":
    directory = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("priority-bench-replay", "AET-147", "Directed build 92 benchmark evidence", collect)
    sys.exit(batch.run([[case]], directory, workers=1))
