#!/usr/bin/env python3
"""Conta a suíte convencional registrada pelo Cargo, inclusive testes ignorados."""
import json
import os
import platform
from pathlib import Path
import re
import subprocess

# Pedem um insumo que não é do Aether. Não contam como aprovados.
EXTERNAL = {"subsystems::android::package::locale_config::against_installed_resource_table"}
root = Path(__file__).resolve().parents[2]
inventory = subprocess.check_output(["cargo", "test", "--locked", "--", "--list"], cwd=root, text=True)
planned = sum(line.endswith(": test") for line in inventory.splitlines())
run = subprocess.run(["cargo", "test", "--locked", "--no-fail-fast"], cwd=root, text=True, stdout=subprocess.PIPE)
print(run.stdout)
skipped = set(re.findall(r"^test (\S+) \.\.\. ignored", run.stdout, re.M))
# Os demais testes marcados como ignorados rodam aqui, um por vez.
output, status = run.stdout, run.returncode
for name in sorted(skipped - EXTERNAL):
    alone = subprocess.run(["cargo", "test", "--locked", "--lib", "--", "--exact", "--ignored", name],
                           cwd=root, text=True, stdout=subprocess.PIPE)
    print(alone.stdout)
    output += alone.stdout
    status = status or alone.returncode
counts = re.findall(r"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed;", output)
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
    "implementation_correctness": {"passaram": passed, "executados": executed, "planejados": planned,
                                   "sem_insumo": sorted(skipped & EXTERNAL)},
}
report = root / "target/differential/correctness.json"
report.parent.mkdir(exist_ok=True, parents=True)
report.write_text(json.dumps(result, indent=2) + "\n")
print(report.read_text())
raise SystemExit(status or int(not planned or passed != planned - len(skipped & EXTERNAL)))
