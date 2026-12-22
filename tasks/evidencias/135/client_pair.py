"""AET-135 S6/S9: the ART and the Rust launch client over one SystemServer environment.

client_pair.py <aether with art-launch-client> <aether> [pairs] [regime]
One sampled pair counts the processes, then the pairs run without the sampler, whose ps would enter
the CPU time. Alternates the order. Prints one JSON line per opening.
A pair with a compiler running beside it is printed and repeated. Uses a disposable HOME.
cpu_s is the whole session: every process the CLI collected.
"""
import json
from pathlib import Path
import re
import resource
import statistics
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(root / p) for p in ("tests/differential", "tests/support", "tasks/evidencias/172")]
import builds
import container_campaign as campaign
import suite_store
from compat_sources import checked
from idle import window

binaries = {"art": Path(sys.argv[1]).resolve(), "rust": Path(sys.argv[2]).resolve()}
pairs = int(sys.argv[3]) if sys.argv[3:] else 2
regime = sys.argv[4] if sys.argv[4:] else "systemserver"
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR")
out = root / "target/differential/suites/aet-135" / f"{time.strftime('%Y%m%d-%H%M%S')}-client-pair"
suite_store.rotate(out)
out.parent.mkdir(parents=True, exist_ok=True)


def cpu():
    used = resource.getrusage(resource.RUSAGE_CHILDREN)
    return used.ru_utime + used.ru_stime


def plain(user, *args):
    log = out / "opening.log"
    with open(log, "w") as file:
        done = subprocess.run([campaign.CLI, *args], env=user.env, stdin=subprocess.DEVNULL, stdout=file,
                              stderr=subprocess.STDOUT, timeout=240)
    text = log.read_text(errors="replace")
    user.log += f"$ {args} -> {done.returncode}\n{text}"
    checked(done.returncode == 0, text[-600:])
    return {"commands": []}


def opened(user, kind, counted=False):
    campaign.CLI = binaries[kind]
    before = len(user.log)
    start, spent = time.monotonic(), cpu()
    run = campaign.sampled if counted else plain
    result = run(user, "run", campaign.COUNTER, "--env", "lab", "--regime", regime, "-l", "--hold", "1")
    seconds, spent = time.monotonic() - start, cpu() - spent
    names = re.findall(r"activity-[0-9a-f]{32}", user.log[before:])
    logs = root / "target/differential" / names[-1]
    commands = {(p, c) for p, c in result["commands"]}
    shell = (logs / "installer.stdout").read_text(errors="replace")
    accepted = len(re.findall(r"^ActivityManager accepted ", shell, re.M))
    checked(accepted == 1, f"{kind}: accepted {accepted}")
    for name in ("managed.stderr", "activity-probe.stderr"):
        checked(not FATAL.search((logs / name).read_text(errors="replace")), f"{kind}: fatal line in {name}")
    events = [json.loads(line) for line in (logs / "activation.jsonl").read_text().splitlines()]
    return {"client": kind, "seconds": round(seconds, 2), "cpu_s": round(spent, 2), "evidence": logs.name,
            "art": len({p for p, c in commands if "dex-high-heap" in c}),
            "rust_client": len({p for p, c in commands if "launch-client" in c}),
            "starts": sum(e["event"] == "activity.spawn" for e in events)}


with campaign.home(out) as user, window(3, 900), builds.watch(out / "builds.txt") as compilers:
    # The first opening also lets SystemServer prepare the environment.
    opened(user, "art")
    for kind, expected in (("art", (3, 0)), ("rust", (2, 1))):
        row = opened(user, kind, counted=True)
        print(json.dumps(row), flush=True)
        checked((row["art"], row["rust_client"]) == expected, row)
    rows = []
    for turn in range(pairs):
        while True:
            start = compilers.quiet()
            pair = [opened(user, kind) for kind in (("art", "rust") if turn % 2 == 0 else ("rust", "art"))]
            beside = compilers.beside(start)
            for row in pair:
                print(json.dumps(row | {"compiler": beside}), flush=True)
            if not beside:
                break
        rows += pair
(out / "rows.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
for row in rows:
    checked(row["starts"] == 1, row)
for kind in binaries:
    mine = [r for r in rows if r["client"] == kind]
    print(kind, *(f"{k}={min(v)}/{statistics.median(v):.2f}/{max(v)}"
                  for k in ("cpu_s", "seconds") for v in [[r[k] for r in mine]]), "min/median/max")
print("approved", out)
