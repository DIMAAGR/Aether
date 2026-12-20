"""AET-169. Diagnose one local Counter click in QuickCore, no global events."""
from datetime import datetime, timezone
import os
from pathlib import Path
import subprocess
import sys

from measure import idle

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
import batch  # noqa: E402
import suite_store  # noqa: E402


def collect(path):
    path.mkdir(mode=0o700)
    (path.parent / ".keep").write_text("AET-169 G12.5x · diagnóstico de entrada\n")
    # AET-069, 1080x2400. Scope the point to the instrumented drawable.
    script = path / "click.txt"
    script.write_text("wait 800\ntap 540 1260\nwait 1500\nclose\n")
    command = [ROOT / "target/audit-169/release/aether", "run", "counter",
               "--regime", "quickcore", "-l", "--hold", "25"]
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env.update(AETHER_APP_SCRIPT=str(script.resolve()), AETHER_BINDER_COUNT="1")
    with (path / "stdout.log").open("wb") as out, (path / "stderr.log").open("wb") as err:
        result = subprocess.run(command, cwd=ROOT, stdout=out, stderr=err, env=env)
    (path / "exit.txt").write_text(str(result.returncode) + "\n")
    result.check_returncode()
    _, session = batch.sessions(path)
    output = (session / "preview.stdout").read_text()
    if ("drawable=1080x2400" not in output or output.count(" tap x=") != 1
            or "script complete steps=4" not in output):
        raise RuntimeError("incomplete click diagnostic")


def main():
    if idle() < 60:
        return 3
    directory = suite_store.ROOT / "suites" / "aet-169"
    directory.mkdir(parents=True, exist_ok=True)
    run = directory / datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-click")
    case = batch.Case("click", "AET-169", "Diagnóstico de um toque", collect)
    status = batch.run([[case]], run, workers=1)
    suite_store.collect(suite_store.ROOT, run)
    return status


if __name__ == "__main__":
    sys.exit(main())
