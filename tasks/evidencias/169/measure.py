#!/usr/bin/env python3
"""AET-169 A0/G: the measurement batch of one regime, pinned in its own suite.

run BINARY AUDIT_BINARY LAUNCHES CLICK_SESSIONS OUTDIR
    LAUNCHES public Counter openings (normal binary, --hold 3), then
    CLICK_SESSIONS instrumented sessions of 40 clicks with random gaps of
    0-400 ms (counter-audit binary, AET-152 protocol). Every session is moved
    into OUTDIR, which gets a .keep. A run starts only with the user idle for
    at least 60 s, and the batch stops (exit 3) as soon as the user is active.
report OUTDIR
    launch.tsv: per opening, in ms from session.prepare (host monotonic, the
    clock of activation.jsonl and of the presenter's CACurrentMediaTime):
    the Core up to managed.spawn, SystemServer up to package.offers.observed,
    up to activity.spawn, up to the first presented frame, the close
    sequence, plus the footprint of each worker at its last sample (stop or
    cleanup). clicks: only sessions that exited 0. clicks.md/json: the
    stage table of tasks/evidencias/152/timeline.py over every click session.

Only the instrumented presenter clicks. Nothing captures the desktop or posts
global events.
"""
import json, os, re, shutil, statistics, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
WORKSPACE = ROOT / "target/differential"
COUNTER = ["run", "dev.aether.probes.counter", "-l", "--hold"]
CLICKS = {"AETHER_COUNTER_CLICKS": "1", "AETHER_COUNTER_TARGET": "40",
          "AETHER_COUNTER_GAP_MS": "0,400", "AETHER_COUNTER_TEXT": "1"}
PRESENTED = re.compile(r"^presented=1 time=([0-9.]+)$", re.M)


def idle():
    out = subprocess.run(["ioreg", "-c", "IOHIDSystem"], capture_output=True, text=True).stdout
    return int(next(l for l in out.splitlines() if "HIDIdleTime" in l).split()[-1]) // 10**9


def one(binary, hold, env, out):
    out.mkdir(parents=True)
    before = set(WORKSPACE.glob("activity-*"))
    meta = {"binary": binary, "hold": hold, "env": env, "idle_s": idle(),
            "load": os.getloadavg(), "started_monotonic": time.monotonic()}
    with (out / "run.stdout").open("wb") as so, (out / "run.stderr").open("wb") as se:
        code = subprocess.run([binary, *COUNTER, str(hold)], cwd=ROOT, stdout=so, stderr=se,
                              env={**os.environ, **env}).returncode
    meta["ended_monotonic"] = time.monotonic()
    meta["exit"] = code
    for session in set(WORKSPACE.glob("activity-*")) - before:
        shutil.move(str(session), str(out / session.name))
    (out / "meta.json").write_text(json.dumps(meta, indent=1))
    return code


def run(binary, audit, launches, clicks, outdir):
    outdir = Path(outdir)
    outdir.mkdir(parents=True)
    (outdir / ".keep").write_text("AET-169 A0: lote de medição fixado\n")
    plan = [("launch", binary, 3, {})] * launches + [("clicks", audit, 25, CLICKS)] * clicks
    for index, (kind, exe, hold, env) in enumerate(plan):
        if idle() < 60:
            print(f"usuário ativo antes de {kind}-{index:02d}: lote interrompido")
            return 3
        code = one(exe, hold, env, outdir / f"{kind}-{index:02d}")
        print(f"{kind}-{index:02d} exit={code}", flush=True)
    return 0


def events(session):
    return [json.loads(l) for l in (session / "activation.jsonl").read_text().splitlines()]


def launch_row(case):
    meta = json.loads((case / "meta.json").read_text())
    session = next(case.glob("activity-*"))
    rows = events(session)
    first = {}
    peak = {}
    for r in rows:
        first.setdefault(r["event"], r["monotonic_ns"])
        if "footprint_bytes" in r and r["event"].startswith("worker."):
            kind = r["event"].split(".")[1]
            peak[kind] = r["footprint_bytes"]  # last sample, taken at stop or cleanup
    t0 = first["session.prepare"]
    ms = lambda e: round((first[e] - t0) / 1e6, 1) if e in first else None
    shown = PRESENTED.search((session / "preview.stdout").read_text())
    return {
        "case": case.name, "exit": meta["exit"],
        "cli_to_prepare": round((t0 / 1e9 - meta["started_monotonic"]) * 1e3, 1),
        "managed_spawn": ms("managed.spawn"), "offers": ms("package.offers.observed"),
        "activity_spawn": ms("activity.spawn"),
        "first_present": round((float(shown.group(1)) - t0 / 1e9) * 1e3, 1) if shown else None,
        "close_to_withdrawn": round((first["session.readiness.withdrawn"] - first["visual.preview.closed"]) / 1e6, 1)
        if "visual.preview.closed" in first and "session.readiness.withdrawn" in first else None,
        "managed_last_mib": round(peak.get("managed", 0) / 2**20, 1),
        "workers_last_sum_mib": round(sum(peak.values()) / 2**20, 1),
        "workers": len(peak),
    }


def report(outdir):
    outdir = Path(outdir)
    launches = [launch_row(c) for c in sorted(outdir.glob("launch-*"))]
    if launches:
        keys = list(launches[0])
        lines = ["\t".join(keys)] + ["\t".join(str(r[k]) for k in keys) for r in launches]
        for k in keys[2:]:
            vals = [r[k] for r in launches if isinstance(r[k], (int, float))]
            if vals:
                lines.append(f"# {k}\tn={len(vals)}\tmediana={statistics.median(vals)}\tmín={min(vals)}\tmáx={max(vals)}")
        (outdir / "launch.tsv").write_text("\n".join(lines) + "\n")
        print("\n".join(lines))
    runs = [f"{next(c.glob('activity-*'))}:{c / 'run.stdout'}" for c in sorted(outdir.glob("clicks-*"))
            if json.loads((c / "meta.json").read_text())["exit"] == 0]
    if runs:
        timeline = ROOT / "tasks/evidencias/152/timeline.py"
        res = subprocess.run([sys.executable, str(timeline), *runs, "--json", str(outdir / "clicks.json")],
                             capture_output=True, text=True)
        (outdir / "clicks.md").write_text(res.stdout + res.stderr)
        print(res.stdout[-4000:], res.stderr[-2000:], f"timeline exit={res.returncode}")


if __name__ == "__main__":
    if sys.argv[1:2] == ["run"] and len(sys.argv) == 7:
        sys.exit(run(sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5]), sys.argv[6]))
    if sys.argv[1:2] == ["report"] and len(sys.argv) == 3:
        sys.exit(report(sys.argv[2]))
    sys.exit(__doc__)
