"""Interleaved Counter sessions for two runtime binaries (AET-150, Pós-M06).

Runs `<binary> run dev.aether.probes.counter -l --hold 1` alternately for
each regime, ABBA by round, so drift of the Mac (caches, thermal state,
other load) falls on both. One batch of the suite executor
(target/differential/suites/aet118/..., the performance scenarios group), sessions archived in each case.

usage:
  interleave.py run <rounds> [--evict <file>[,<file>...]] <label>=<binary> <label>=<binary>
  interleave.py profile <seconds> <label>=<binary>...
  interleave.py report <batch dir>... [--json out.jsonl]

The report reads only the archived sessions of approved cases: StartServices
and its phases from SystemServerTiming (services_tree.py) and the opening
phases from activation.jsonl (phases.py). A session during which the Mac
slept is excluded and named: StartServices, timed by the guest's
elapsedRealtime (BOOTTIME, which counts sleep), exceeds the whole case on
the executor's monotonic clock (mach_absolute_time, which does not). Per regime it prints n, median, min-max, p95 and the
median absolute deviation, in ms.

With --evict, every case first drops the host file cache pages of the
given files (tasks/evidencias/151/evict.py, msync MS_INVALIDATE), so each
session starts with them cold, as after minutes of idle on an 8 GB Mac.

`profile` opens the Counter once per regime, in the same executor, and
attributes `sample` of the SystemServer worker (`dex-high-heap`) to guest
symbols with guest_profile.py, from the worker's spawn, into <case>/profile.
"""
import json
import runpy
import statistics
import subprocess
import sys
import time
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
EVIDENCE = ROOT / "tasks/evidencias"
COUNTER = ["run", "dev.aether.probes.counter", "-l", "--hold", "1"]
STEPS = ("StartServices", "startBootstrapServices", "startOtherServices",
         "InitBeforeStartServices", "StartPackageManagerService")
EXTRA = ("readahead_files", "readahead_ms")
PHASES = ("prepare_to_spawn", "system_server_to_offers", "package_binder",
          "preview_open", "first_frame_ms", "prepare_to_first_frame")


def run(rounds, regimes, evict=()):
    suite = runpy.run_path(str(ROOT / "tests/differential/m05_suite.py"))
    drop = runpy.run_path(str(EVIDENCE / "151/evict.py"), run_name="evict")["evict"] if evict else None

    def action(path, args):
        for file in evict:
            drop(file)
        return suite["command"](path, args)

    store = suite["suite_store"]
    cases = []
    for number in range(rounds):
        order = regimes if number % 2 == 0 else regimes[::-1]
        for label, binary in order:
            args = [binary, *COUNTER]
            cases.append(suite["Case"](f"{label}-{number:02d}", "Pós-M06", f"{label}-{number:02d}",
                                       lambda path, args=args: action(path, args)))
    destination = store.destination(store.ROOT, "aet118", uuid.uuid4().hex[:10])
    print(destination, flush=True)
    # One case per cohort: the executor runs a cohort's cases in parallel,
    # and an app opens once per environment.
    return suite["run"]([[case] for case in cases], destination)


def profile_case(path, binary, seconds):
    path.mkdir()
    (path / "expected.txt").write_text("0\n")
    args = [binary, *COUNTER]
    (path / "argv.txt").write_text(repr(args))
    with (path / "stdout.log").open("wb") as out, (path / "stderr.log").open("wb") as err:
        child = subprocess.Popen(args, cwd=ROOT, stdout=out, stderr=err)
        pid = None
        for _ in range(200):
            found = subprocess.run(["pgrep", "-f", "__hosted linux-launch dex-high-heap"],
                                   capture_output=True, text=True).stdout.split()
            if found:
                pid = found[0]
                break
            time.sleep(0.05)
        captured = pid and subprocess.run(
            [sys.executable, "-I", str(EVIDENCE / "134/guest_profile.py"), "capture", pid, str(seconds),
             str(path / "profile")], stdout=out, stderr=err).returncode == 0
        code = child.wait()
    (path / "exit.txt").write_text(f"{code}\n")
    if code or not captured:
        raise RuntimeError(f"{path.name} exit {code}, profile captured: {bool(captured)}")


def profile(seconds, regimes):
    suite = runpy.run_path(str(ROOT / "tests/differential/m05_suite.py"))
    store = suite["suite_store"]
    cases = [suite["Case"](f"profile-{label}", "Pós-M06", f"profile-{label}",
                           lambda path, binary=binary: profile_case(path, binary, seconds))
             for label, binary in regimes]
    destination = store.destination(store.ROOT, "aet118", uuid.uuid4().hex[:10])
    print(destination, flush=True)
    return suite["run"]([[case] for case in cases], destination)


def percentile(values, q):
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, round(q * (len(ordered) - 1)))]


def report(batches, out):
    tree = runpy.run_path(str(EVIDENCE / "140/services_tree.py"))["tree"]
    rows = []
    cases = []
    for batch in map(Path, batches):
        results = [json.loads(line) for line in (batch / "results.jsonl").read_text().splitlines() if line]
        for result in results:
            if result.get("status") != "APPROVED":
                print(f"excluded {batch.name}/{result['name']}: {result.get('status')} {result.get('reason', '')}")
                continue
            cases.append((batch / result["name"], result["seconds"]))
    for case, seconds in cases:
        label = case.name.rsplit("-", 1)[0]
        for session in sorted(case.glob("activity-*")):
            row = {"regime": label, "case": case.name, "session": session.name}
            stderr = session / "managed.stderr"
            if stderr.is_file():
                for _, name, ms in tree(stderr):
                    if name in STEPS:
                        row.setdefault(name, ms)
                # AET-151: the SystemServer worker's classpath read-ahead.
                for line in stderr.read_text(errors="replace").splitlines():
                    if line.startswith("linux: classpath readahead files="):
                        files, total = line.split()[3].removeprefix("files=").split("/")
                        row["readahead_files"] = int(files)
                        row["readahead_jars"] = int(total)
                        row["readahead_ms"] = float(line.rsplit("ms=", 1)[1])
                        break
            if row.get("StartServices", 0) > seconds * 1000:
                print(f"excluded {case.parent.name}/{case.name}: host slept "
                      f"(StartServices {row['StartServices']} ms, case monotonic {seconds:.0f} s)")
                continue
            phases = subprocess.run(
                [sys.executable, "-I", str(EVIDENCE / "118/phases.py"), f"{label}={session}"],
                capture_output=True, text=True)
            if phases.returncode == 0 and phases.stdout.strip():
                record = json.loads(phases.stdout.splitlines()[-1])
                row.update({k: record[k] for k in PHASES if record.get(k) is not None})
            rows.append(row)
    if out:
        out.write_text("".join(json.dumps(r) + "\n" for r in rows))
    for metric in STEPS + PHASES + EXTRA:
        for regime in sorted({r["regime"] for r in rows}):
            values = [r[metric] for r in rows if r["regime"] == regime and metric in r]
            if not values:
                continue
            median = statistics.median(values)
            mad = statistics.median(abs(v - median) for v in values)
            print(f"{metric:26} {regime:8} n={len(values):<3} median={median:8.1f} "
                  f"min-max={min(values):.1f}-{max(values):.1f} p95={percentile(values, 0.95):.1f} mad={mad:.1f}")


def main(argv):
    if argv[:1] == ["run"] and len(argv) >= 4:
        rest, evict = argv[2:], ()
        if rest[:1] == ["--evict"]:
            evict, rest = tuple(rest[1].split(",")), rest[2:]
        regimes = [tuple(a.split("=", 1)) for a in rest]
        sys.exit(run(int(argv[1]), regimes, evict))
    if argv[:1] == ["profile"] and len(argv) >= 3:
        sys.exit(profile(int(argv[1]), [tuple(a.split("=", 1)) for a in argv[2:]]))
    if argv[:1] == ["report"] and len(argv) >= 2:
        args, out = argv[1:], None
        if "--json" in args:
            i = args.index("--json")
            out, args = Path(args[i + 1]), args[:i] + args[i + 2:]
        report(args, out)
        return
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
