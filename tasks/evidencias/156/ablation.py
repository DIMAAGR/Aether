"""Interleaved ablation of the build 52 unlock regression (AET-156, lab only).

Each regime is a CLI binary and the SystemServer runtime library it pins. The
two share the served path target/android-runtime/libaether_runtime_server.so,
so the library of the regime is copied there before each session (every
binary verifies its own digest before any worker starts). Sessions open the
Counter, ABBA by round, and are kept under <outdir>/<label>-NN. At the end the
original library is restored.

usage:
  ablation.py run <rounds> <outdir> <label>=<binary>=<library> ...
  ablation.py report <outdir>

Report: per regime, user unlock to Activity dispatch (activation.jsonl) and
package_binder (worker started to package.binder.acquired), median and range.
"""
import json
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SERVED = ROOT / "target/android-runtime/libaether_runtime_server.so"
WORKSPACE = ROOT / "target/differential"
COUNTER = ["run", "dev.aether.probes.counter", "-l", "--hold", "1"]


def run(rounds, outdir, regimes):
    outdir.mkdir(parents=True)
    original = outdir / "served-original.so"
    shutil.copy2(SERVED, original)
    try:
        for number in range(rounds):
            for label, binary, library in (regimes if number % 2 == 0 else regimes[::-1]):
                shutil.copyfile(library, SERVED)
                case = outdir / f"{label}-{number:02d}"
                case.mkdir()
                started = time.time()
                with (case / "stdout.log").open("wb") as so, (case / "stderr.log").open("wb") as se:
                    code = subprocess.run([binary, *COUNTER], cwd=ROOT, stdout=so, stderr=se).returncode
                sessions = [p for p in WORKSPACE.glob("activity-*") if p.is_dir() and p.stat().st_mtime >= started]
                for session in sessions:
                    shutil.move(str(session), str(case / session.name))
                (case / "exit.txt").write_text(f"{code}\n")
                print(f"{case.name} exit={code}", flush=True)
    finally:
        shutil.copyfile(original, SERVED)


def events(case):
    found = {}
    for f in case.glob("activity-*/activation.jsonl"):
        for line in f.read_text().splitlines():
            e = json.loads(line)
            found.setdefault(e["event"], e["monotonic_ns"])
    return found


def report(outdir):
    rows = {}
    for case in sorted(p for p in outdir.iterdir() if p.is_dir()):
        label = case.name.rsplit("-", 1)[0]
        if (case / "exit.txt").read_text().strip() != "0":
            rows.setdefault(label, {}).setdefault("failed", []).append(case.name)
            continue
        e = events(case)
        def gap(a, b):
            return (e[b] - e[a]) / 1e6 if a in e and b in e else None
        for name, a, b in (("unlock_to_dispatch", "user.unlock.observed", "core.visual.dispatch"),
                           ("package_binder", "worker.keystore.started", "package.binder.acquired"),
                           ("prepare_to_spawn", "session.prepare", "activity.spawn")):
            value = gap(a, b)
            if value is not None:
                rows.setdefault(label, {}).setdefault(name, []).append(round(value))
    for label, metrics in rows.items():
        for name, values in metrics.items():
            if name == "failed":
                print(f"{label:6} failed {values}")
                continue
            print(f"{label:6} {name:20} n={len(values):2} median={statistics.median(values):7.0f} "
                  f"min-max={min(values)}-{max(values)} values={values}")


if __name__ == "__main__":
    if sys.argv[1] == "run":
        run(int(sys.argv[2]), Path(sys.argv[3]), [arg.split("=", 2) for arg in sys.argv[4:]])
    else:
        report(Path(sys.argv[2]))
