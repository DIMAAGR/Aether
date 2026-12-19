#!/usr/bin/env python3
"""AET-169 A8: boot cost per responsibility from SystemServer's own timings.

Usage: custos_a8.py SYSTEMSERVER_JAVA A2_TSV OUT_TSV MANAGED_STDERR [...]

Every "SystemServerTiming: NAME took to complete: N ms" line of each session
is a traceBegin/traceEnd block of SystemServer.java r1 (or a boot phase of
SystemServiceManager). Blocks are mapped to the classes they start with the
same parser as iniciados_a3.py. Per class: the median over the sessions of
the sum of the blocks only it starts (boot_ms_exclusivo) and, apart, the
blocks it shares with other classes (StartActivityManager starts ATMS and
AMS; InstallSystemProviders installs SettingsProvider through AMS and starts
DeviceConfigInit). Domain totals split a shared block evenly. Nested blocks (startBootstrapServices, StartServices,
OnBootPhase_*) are reported apart, never added to a class.

The idle cost per thread comes from AET-168 (steady_state.py); this tool only
covers startup. Binder transaction counts need the on-demand counter planned
for stage C (C3).
"""
import re, statistics, sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from iniciados_a3 import DIGEST, blocks  # noqa: E402

TIMING = re.compile(r"SystemServerTiming: ([A-Za-z0-9_]+) took to complete: (\d+)ms")
PHASES = re.compile(r"^(?:start\w+Services|StartServices|OnBootPhase_\d+|PhaseActivityManagerReady|"
                    r"PhaseThirdPartyAppsCanStart|InitBeforeStartServices|startOtherServices)$")


def main():
    java, a2, out, logs = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4:]
    import hashlib
    source = java.read_text()
    if hashlib.sha256(source.encode()).hexdigest()[:16] != DIGEST:
        sys.exit("SystemServer.java não é o r1 esperado")
    traces = blocks(source)
    per_trace = defaultdict(list)
    for log in logs:
        seen = defaultdict(int)
        for name, ms in TIMING.findall(Path(log).read_text(errors="replace")):
            seen[name] += int(ms)
        for name, ms in seen.items():
            per_trace[name].append(ms)
    n = len(logs)
    median = {k: statistics.median(v + [0] * (n - len(v))) for k, v in per_trace.items()}
    rows = [l.split("\t") for l in a2.read_text().splitlines()]
    head, rows = rows[0], rows[1:]
    ix = {k: i for i, k in enumerate(head)}
    shared = {"InstallSystemProviders": {"ActivityManagerService"}}
    owners = {k: set(v) | shared.get(k, set()) for k, v in traces.items()}
    known = {r[0].split(".")[-1] for r in rows}
    lines = ["\t".join(["component", "dominio", "boot_ms_exclusivo", "boot_ms_compartilhado", "blocos"])]
    total = 0
    by_domain = defaultdict(float)
    for r in rows:
        cls = r[0].split(".")[-1]
        names = sorted(k for k, v in owners.items() if cls in v and k in median and not PHASES.match(k))
        mine = [k for k in names if len(owners[k] & known) == 1]
        both = [k for k in names if len(owners[k] & known) > 1]
        ms = sum(median[k] for k in mine)
        part = sum(median[k] for k in both)
        total += ms
        by_domain[r[ix["dominio"]]] += ms + sum(median[k] / len(owners[k] & known) for k in both)
        lines.append("\t".join([r[0], r[ix["dominio"]], f"{ms:g}", f"{part:g}",
                                 ";".join(f"{k}={median[k]:g}" + ("*" if k in both else "") for k in names) or "-"]))
    for k in sorted(median, key=lambda k: -median[k]):
        if PHASES.match(k):
            lines.append(f"# fase {k}\t{median[k]:g}")
    lines.append(f"# sessões {n}; exclusivo somado {total:g} ms; * marca bloco compartilhado; fases aninhadas à parte")
    for d, ms in sorted(by_domain.items(), key=lambda x: -x[1]):
        lines.append(f"# domínio {d}\t{ms:g}")
    out.write_text("\n".join(lines) + "\n")
    for d, ms in sorted(by_domain.items(), key=lambda x: -x[1]):
        print(f"{d}\t{ms:g}")
    print(lines[-1])


if __name__ == "__main__":
    main()
