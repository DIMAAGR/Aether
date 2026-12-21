"""Checkout with known data for gui.py. Its `aether` is a stand-in that records
every request and runs one process of its own, so no test opens Android."""
import ctypes
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

REPOSITORY = Path(__file__).resolve().parents[3]
PACKAGE = "dev.aether.probes.counter"


def start_ticks(pid):
    """ri_proc_start_abstime, the identity the runtime publishes with a PID."""
    info = (ctypes.c_uint64 * 64)()
    if ctypes.CDLL(None).proc_pid_rusage(pid, 4, info):
        raise OSError("proc_pid_rusage")
    return info[2 + 8]


def session(root, argument):
    """What `aether run` publishes, with one real worker that can be observed."""
    name = os.urandom(16).hex()
    # The runtime writes in a scratch directory and publishes it when it ends.
    kept = root / f"target/differential/activity-{name}"
    folder = kept.with_suffix(".scratch") / "session"
    folder.mkdir(parents=True)
    origin = time.monotonic_ns()
    journal = open(folder / "activation.jsonl", "a", buffering=1)

    def event(kind, pid=None, **more):
        record = {"event": kind, "monotonic_ns": time.monotonic_ns()}
        if pid:
            record |= {
                "pid": pid, "start_ticks": start_ticks(pid), "timebase": [125, 3],
                "user_ticks": 24_000_000, "system_ticks": 2_400_000, "threads": 1,
                "footprint_bytes": 12 << 20, "resident_bytes": 20 << 20,
            }
        journal.write(json.dumps(record | more) + "\n")

    for step in ("session.prepare", "core.visual.planned", "managed.prepare", "storage.dispatch.available",
                 "user.unlock.observed", "core.visual.dispatch", "storage.admitted", "activity.authorized"):
        event(step)
    work = "import time\nwhile 1:\n  t=time.time()+.02\n  while time.time()<t: pass\n  time.sleep(.08)"
    worker = subprocess.Popen([sys.executable, "-c", work])
    event("worker.activity-probe.started", worker.pid)
    event("activity.spawn", worker.pid)
    event("core.visual.attached", worker.pid)
    (folder / "lmkd.stderr").write_text(f"lmkd: registered '{argument}' ({worker.pid}) at 0\n")
    stop = root / "stop"
    while not stop.exists() and time.monotonic_ns() - origin < 120e9:
        time.sleep(0.05)
    event("session.stop.requested")
    event("worker.activity-probe.before_cleanup", worker.pid)
    worker.terminate()
    worker.wait()
    journal.write(json.dumps({"event": "worker.activity-probe.already_exited.reaped", "pid": worker.pid,
                              "returncode": 0, "monotonic_ns": time.monotonic_ns()}) + "\n")
    event("session.readiness.withdrawn")
    (folder / "activity-probe.stdout").write_text(f"visual: observing {argument}\n")
    folder.rename(kept)
    folder.parent.rmdir()


def bench(regime, samples):
    """Output of `aether run --bench`. The second sample is refused."""
    for n in range(1, samples + 1):
        if samples > 1:
            print(f"execução {n}/{samples}")
        if n == 2:
            print("erro: falha fatal no processo hospedado · linha 4 · exceção Java não capturada")
            print("execução 2 inválida (exit status: 3)")
            continue
        phases = [(k + n) * 1_000_000 for k in range(1, 10)]
        print(f"bench · {regime} · 0.6.2 (build 7) · PID 44 · pressão inicial Normal · energia ao fim AC Power")
        print("     44     99.00           90.00       80.00         120.00           40/     38  aether (app)")
        print("bench phases_ns", *phases)
        print("bench maxima 7 90\nbench memory 300 200 na 7 90 6 80")
        print(f"bench startup_ns={sum(phases)} shutdown_ns=5")


def recorded(root):
    """A kept session: services, layers and an uncaught exception."""
    folder = root / "target/differential/activity-0123456789abcdef0123456789abcdef"
    folder.mkdir(parents=True)
    lines(folder / "activation.jsonl", [
        {"event": "session.prepare", "monotonic_ns": 1_000_000},
        {"event": "worker.authority.started", "monotonic_ns": 2_000_000, "pid": 7},
        {"event": "session.core.collected", "monotonic_ns": 900_000_000}])
    (folder / "regime.json").write_text('{"regime":"systemserver"}')
    (folder / "authority.stderr").write_text(
        "binder-offer us=10 pid=1 name=activity\nbinder-offer us=11 pid=1 name=clipboard\n"
        f"binder-first us=40 pid=7 role={PACKAGE} name=activity code=25 since_offer_us=30\n"
        'surfaceflinger: created layer "Task=7#2" parent=None flags=0x80004 metadata=0\n'
        'surfaceflinger: created layer "a1 org.a/org.a.Main#50" parent=Some(2) flags=0x4 metadata=0\n'
        "surfaceflinger: queued layer=50 number=1 id=9\n")
    (folder / "activity-probe.stderr").write_text(
        "12-20 11:23:54.813 7 7 I fixture: heap.cc:441 Using CollectorTypeSS GC.\n"
        "12-20 11:33:29.470 7 7 I fixture: heap.cc:2962 Alloc semispace GC freed 1MB AllocSpace bytes, "
        "0(0B) LOS objects, 50% free, 2MB/4MB, paused 6ms total 7ms\n"
        'Exception in thread "main" java.lang.reflect.InvocationTargetException\n'
        "\tat java.lang.reflect.Method.invoke(Native Method)\n"
        "Caused by: java.lang.IllegalStateException: fixture cause\n"
        "\tat org.a.Main.onCreate(Main.java:4)\n")


def command(root, args):
    with open(root / "calls.jsonl", "a") as calls:
        calls.write(json.dumps(args) + "\n")
    match args:
        case ["--version"]:
            print("aether 0.6.2 (build 7)")
        case ["list", "apps", "--json"]:
            for package, origin, state in (
                    (PACKAGE, "fixture", "installed"),
                    ("org.example.waiting", "third-party", "installed-pending-admission")):
                print(json.dumps({"name": package, "package": package, "version": 1, "target_sdk": 35,
                                  "origin": origin, "state": state, "sha256": "0" * 64, "launcher": "x"}))
        case ["run", _, "--bench", "--regime", regime, *more]:
            bench(regime, int(more[1]) if more else 1)
        case ["run", package, *_]:
            session(root, package)
        case ["doctor", apk]:
            print(f"verificado [apk] pacote org.example.refused, 3 entradas ZIP, SHA-256 {'0' * 64}")
        case ["inspect", "--signature", apk]:
            print("API=35 scheme=v3")
        case ["install", "--check", apk]:
            print("install: APK fora do perfil visual assinado", file=sys.stderr)
            return 2
        case ["test", "m06", "--list"]:
            for name in ("v6-build", "v6-public", "v6-temporary"):
                print(name, "M06 › CLI", f"Contract of {name}", sep="\t")
    return 0


def lines(path, records):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("".join(json.dumps(r) + "\n" for r in records))


def batch(root, name, cases):
    base = root / "target/differential/suites/m06" / name
    events = []
    for status in ("PENDING", "RUNNING", None):
        for at, case in enumerate(cases):
            events.append(case | {"status": status or case["status"], "elapsed": at + 1.0,
                                  "reason": case["reason"] if status is None else ""})
    failed = any(c["status"] == "FAILED" for c in cases)
    lines(base / "events.jsonl", events + [{"done": True, "exit": int(failed), "elapsed": 12.5}])
    lines(base / "results.jsonl", cases)
    for case in cases:
        (base / case["log"]).write_text(f"log of {case['name']}\n")


def case(number, name, status, seconds, reason=""):
    return {"number": number, "name": name, "component": "M06 › CLI",
            "contract": f"Contract of {name}", "status": status, "reason": reason,
            "seconds": seconds, "log": f"{name}.log"}


def build(root):
    for name in ("Cargo.toml", "MARCOS.md", "README.md", "RULES.md", "AGENTS.md", "CONTRIBUTING.md"):
        shutil.copy(REPOSITORY / name, root)
    shutil.copytree(REPOSITORY / "docs", root / "docs")
    shutil.copytree(REPOSITORY / "tasks", root / "tasks")
    for name in ("tests/fixtures/visual-probes/verified.lock", ".github/roadmap"):
        source, target = REPOSITORY / name, root / name
        if source.is_dir():
            shutil.copytree(source, target)
        elif source.exists():
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(source, target)
    cli = root / "target/release/aether"
    cli.parent.mkdir(parents=True)
    cli.write_text(f"#!/bin/sh\nexec {sys.executable} {Path(__file__).resolve()} {root} \"$@\"\n")
    cli.chmod(0o755)
    request = root / "tests/support/dashboard/request.py"
    request.parent.mkdir(parents=True)
    request.write_text("import json, sys\n"
                       f"open({str(root / 'calls.jsonl')!r}, 'a').write(json.dumps(['request', *sys.argv[1:]]) + '\\n')\n"
                       "print('1234 target/dashboard/x.log')\n")
    volume = root / f"target/differential/installed-{PACKAGE}"
    (volume / "volume").mkdir(parents=True)
    (volume / "launcher-v1").write_text("fixture\n")
    batch(root, "20261201-100000-aaaaaaaaaa", [
        case(1, "v6-build", "APPROVED", 1.0), case(2, "v6-public", "APPROVED", 20.0)])
    time.sleep(1.1)
    batch(root, "20261202-100000-bbbbbbbbbb", [
        case(1, "v6-build", "APPROVED", 1.1), case(2, "v6-public", "FAILED", 31.0, "window never appeared"),
        case(3, "v6-temporary", "BLOCKED", 0.0, "needs v6-public")])
    recorded(root)
    (root / "refused.apk").write_bytes(b"PK\5\6" + bytes(18))
    git = ["git", "-C", str(root), "-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid"]
    for args in (["init", "-q", "-b", "main"], ["add", "Cargo.toml"], ["commit", "-qm", "Fixture commit"]):
        subprocess.run([*git, *args], check=True)


if __name__ == "__main__":
    if sys.argv[1] == "build":
        sys.exit(build(Path(sys.argv[2]).resolve()))
    sys.exit(command(Path(sys.argv[1]), sys.argv[2:]))
