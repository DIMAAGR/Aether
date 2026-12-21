"""Directed C-stage QuickCore Counter receipt collection; no regime benchmark."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import random
import re
import secrets
import sys

from capture_activity import ROOT, batch, idle, run_session, suite_store
from donos_g11 import check_bench
from matriz_validacao import recorded_session

sys.path.insert(0, str(ROOT / "tests/differential"))
from counter_clicks import PACKAGE, calibration, replay  # noqa: E402

SEED = 169
TARGET = 40
GAP = (0, 400)
ARGS = ["run", PACKAGE, "--regime", "quickcore", "-l", "--hold", "25"]


def schedule():
    rng = random.Random(SEED)
    return [rng.randint(*GAP) for _ in range(TARGET)]


def verify_receipts(session, delays):
    trace = (session / "preview.stdout").read_text()
    clock = calibration(trace)
    if (clock["target"] != TARGET or clock.get("delays_ms") != delays
            or (clock.get("gap_low_ms"), clock.get("gap_high_ms")) != GAP or "end" not in clock):
        raise ValueError("missing or inconsistent Counter delay schedule")
    if trace.splitlines().count("revoked") != 1 or not trace.endswith("revoked\n"):
        raise ValueError("missing Counter presenter revocation")
    result = replay(session, trace, TARGET)
    for index, click in enumerate(result["clicks"]):
        if click["down"]["received_ns"] - result["counts"][index]["verified_ns"] < delays[index] * 1_000_000:
            raise ValueError("click before scheduled delay")
    return result


def verify(path, build, digest, delays):
    failures = batch.fatal(path)
    if failures:
        raise ValueError(", ".join(f"{label} ({source}:{line})" for label, source, line in failures))
    if (path / "exit.txt").read_text().strip() != "0":
        raise ValueError("Counter CLI did not exit successfully")
    if (path / "binary.sha256").read_text().strip() != digest:
        raise ValueError("Counter binary differs from the pinned digest")
    if (json.loads((path / "argv.json").read_text())[1:] != ARGS
            or json.loads((path / "schedule.json").read_text()) != dict(seed=SEED, delays_ms=delays)):
        raise ValueError("unexpected Counter scenario")
    if ((path / "version.exit").read_text().strip() != "0"
            or not re.fullmatch(rf"aether \d+\.\d+\.\d+ \(build {build}\)",
                                (path / "version.stdout").read_text().strip())):
        raise ValueError("unexpected Counter build")
    session = recorded_session(path)
    result = verify_receipts(session, delays)
    plan = json.loads((session / "regime.json").read_text())
    if plan["regime"] != "quickcore":
        raise ValueError("unexpected Counter regime")
    events = [json.loads(line) for line in (session / "activation.jsonl").read_text().splitlines()]
    app, = [row["pid"] for row in events if row["event"] == "activity.spawn"]
    check_bench(session, plan, int((path / "cli.pid").read_text()), app, build)
    return dict(session=session.name, app_pid=app, clicks=len(result["clicks"]), counts=len(result["counts"]))


def collect(path, binary, build, digest):
    if idle() < 60:
        raise batch.Blocked("sessão gráfica ocupada")
    path.mkdir(mode=0o700)
    delays = schedule()
    (path / "schedule.json").write_text(json.dumps(dict(seed=SEED, delays_ms=delays)) + "\n")
    if hashlib.sha256(binary.read_bytes()).hexdigest() != digest:
        raise ValueError("Counter binary changed before the session")
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env.update(AETHER_COUNTER_CLICKS="1", AETHER_COUNTER_TARGET=str(TARGET),
               AETHER_COUNTER_GAP_MS=",".join(map(str, GAP)),
               AETHER_COUNTER_DELAYS_MS=",".join(map(str, delays)))
    command = [binary, *ARGS]
    run_session(path, command, env)
    result = verify(path, build, digest, delays)
    (path / "receipt-summary.json").write_text(json.dumps(result) + "\n")
    (path.parent / ".keep").write_text("AET-169 · primeira coleta dirigida de recibos Counter Q\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="compiled counter-audit binary")
    parser.add_argument("--build", required=True, type=int)
    parser.add_argument("--binary-sha256", required=True)
    args = parser.parse_args()
    if args.build < 95 or not re.fullmatch(r"[0-9a-f]{64}", args.binary_sha256):
        parser.error("expected build >= 95 and a pinned SHA-256")
    if idle() < 60:
        print("aguardando ociosidade para coleta dirigida")
        return 3
    binary = args.binary.resolve(strict=True)
    directory = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("counter-q", "AET-169", "Counter Q · 40 cliques, recibos e retirada",
                      lambda path: collect(path, binary, args.build, args.binary_sha256))
    return batch.run([[case]], directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
