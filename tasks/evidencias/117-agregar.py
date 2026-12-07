#!/usr/bin/env python3
"""Conferência dos resultados por rodada da AET-117 sem imprimir logs brutos."""
from collections import Counter
from pathlib import Path
import re
import sys

root = Path.home() / ".local/share/aether-context-tools/logs"
suite = re.compile(r"test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;")
cases = {
    "platforms::macos::memory::jit::tests::published_code_is_not_writable_outside_the_window",
    "platforms::macos::memory::jit::tests::published_code_runs_and_reads_as_effective_rx",
}

rows = [
    line.split("\t")
    for manifest in map(Path, sys.argv[1:])
    for line in manifest.read_text().splitlines()
    if line.startswith("jit corrigido ") and line.split("\t")[1].startswith("run-")
]
assert len(rows) == 500, len(rows)
assert len({log for _, log, _ in rows}) == len(rows)
assert [int(label.rsplit(" ", 1)[1]) for label, _, _ in rows] == list(range(1, 501))
segments = {100: Counter(), 400: Counter()}
incidents = []
executables = set()
for round_, (_, log, code) in enumerate(rows, 1):
    directory = root / log
    actual = (directory / "exit.txt").read_text().strip()
    assert code == actual, (round_, log, code, actual)
    with (directory / "stderr.log").open() as stderr:
        libtests = [line.strip().split("(", 1)[1].removesuffix(")")
                    for line in stderr if "Running unittests src/lib.rs (" in line]
    assert len(libtests) == 1, (round_, log, libtests)
    executables.update(libtests)
    args = (directory / "argv.nul").read_bytes().rstrip(b"\0").split(b"\0")
    assert args[-4:] == [b"test", b"--all-targets", b"--features", b"jit-publication"], (round_, args)
    checks = Counter()
    counts = Counter()
    with (directory / "stdout.log").open() as output:
        for line in output:
            if line.startswith("test ") and line.rstrip().endswith(" ... ok"):
                case = line.removeprefix("test ").rstrip().removesuffix(" ... ok")
                if case in cases:
                    checks[case] += 1
            if match := suite.match(line):
                status, passed, failed, ignored = match.groups()
                counts.update(passed=int(passed), failed=int(failed), ignored=int(ignored))
    summary = segments[100 if round_ <= 100 else 400]
    summary["rodadas"] += 1
    passed = code == "0" and counts == {"passed": 140, "failed": 0, "ignored": 0}
    checks_ok = checks == dict.fromkeys(cases, 1)
    summary["suite_ok"] += passed
    summary["protecao_ok"] += checks_ok
    if not (passed and checks_ok):
        incidents.append(f"rodada={round_} log={log} exit={code} testes={dict(counts)} proteção={dict(checks)}")
for group, result in segments.items():
    print(f"bloco={group} {dict(result)}")
print(f"total={len(rows)} suite_ok={sum(x['suite_ok'] for x in segments.values())} "
      f"protecao_ok={sum(x['protecao_ok'] for x in segments.values())}")
assert len(executables) == 1, executables
print("executável libtest:", next(iter(executables)))
for line in incidents:
    print(line)
sys.exit(bool(incidents))
