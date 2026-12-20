"""AET-169 G12.4ad. Collect the SystemServer handoff, without input or screenshots."""
from pathlib import Path
import os
import subprocess
import sys
from datetime import datetime, timezone

from measure import idle

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
import batch  # noqa: E402
import suite_store  # noqa: E402

SPEC = ";".join((
    "android.app.IActivityTaskManager:1",
    "android.app.IApplicationThread:5,54",
    "android.app.IActivityManager:25,26,31",
    "android.app.IActivityClientController:1,2,4,5,7,15,21",
    "android.content.pm.IPackageManager:11,14,15,35",
    "android.os.storage.IStorageManager:30,35",
))


def collect(path):
    path.mkdir(mode=0o700)
    (path.parent / ".keep").write_text("AET-169 G12.4ad · referência local da transição de Activity\n")
    command = [ROOT / "target/release/aether", "run", "org.fossify.math",
               "--regime", "systemserver", "-l", "--hold", "3"]
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env["AETHER_BINDER_CAPTURE"] = SPEC
    with (path / "stdout.log").open("wb") as out, (path / "stderr.log").open("wb") as err:
        result = subprocess.run(command, cwd=ROOT, stdout=out, stderr=err, env=env)
    (path / "exit.txt").write_text(str(result.returncode) + "\n")
    result.check_returncode()
    sessions = batch.sessions(path)
    if len(sessions) != 2 or not (sessions[1] / "authority.stderr").is_file():
        raise RuntimeError("missing reference session")
    with (sessions[1] / "authority.stderr").open("rb") as stream:
        if not any(line.startswith(b"binder-capture ") and
                   b"interface=android.app.IActivityTaskManager code=1 " in line
                   and b"sender=org.fossify.math " in line for line in stream):
            raise RuntimeError("missing second startActivity")


def main():
    if idle() < 60:
        print("aguardando ociosidade para coletar a referência")
        return 3
    directory = suite_store.ROOT / "suites" / "aet-169"
    directory.mkdir(parents=True, exist_ok=True)
    run = directory / datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-activity-reference")
    case = batch.Case("handoff", "AET-169", "Referência Binder da segunda Activity", collect)
    status = batch.run([[case]], run, workers=1)
    suite_store.collect(suite_store.ROOT, run)
    return status


if __name__ == "__main__":
    sys.exit(main())
