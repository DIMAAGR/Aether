#!/usr/bin/env python3
"""Conta a suíte convencional registrada pelo Cargo, inclusive testes ignorados."""
import json
import os
import platform
from pathlib import Path
import re
import subprocess

root = Path(__file__).resolve().parents[2]
inventory = subprocess.check_output(["cargo", "test", "--locked", "--", "--list"], cwd=root, text=True)
planned = sum(line.endswith(": test") for line in inventory.splitlines())
run = subprocess.run(["cargo", "test", "--locked", "--no-fail-fast"], cwd=root, text=True, stdout=subprocess.PIPE)
print(run.stdout)
counts = re.findall(r"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed;", run.stdout)
passed = sum(int(p) for p, _ in counts)
executed = passed + sum(int(f) for _, f in counts)
result = {
    "plataforma": {
        "arquitetura": platform.machine(),
        "macos": platform.mac_ver()[0],
        "build_macos": subprocess.check_output(["sw_vers", "-buildVersion"], text=True).strip(),
        "pagina_host": os.sysconf("SC_PAGE_SIZE"),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "cargo": subprocess.check_output(["cargo", "--version"], text=True).strip(),
    },
    "implementation_correctness": {"passaram": passed, "executados": executed, "planejados": planned},
}
report = root / "target/differential/correctness.json"
report.parent.mkdir(exist_ok=True, parents=True)
report.write_text(json.dumps(result, indent=2) + "\n")
print(report.read_text())
raise SystemExit(run.returncode or int(not planned or passed != planned))
