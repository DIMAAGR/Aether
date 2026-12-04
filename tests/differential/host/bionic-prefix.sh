#!/bin/sh
# Requer a cópia já conferida por tests/differential/run.sh entry_bionic.
set -eu
cd "$(dirname "$0")/../../.."
driver=$(cargo test --locked --test differential --no-run --message-format=json |
    python3 -c 'import json, sys
records = list(map(json.loads, sys.stdin))
if not records or not records[-1].get("success"):
    sys.exit("Cargo não concluiu o build do driver")
print(next(r["executable"] for r in records if r.get("executable") and r["target"]["name"] == "differential"))')
log=target/differential/bionic-prefix.log
python3 -c 'import subprocess,sys; sys.exit(subprocess.run(sys.argv[1:],timeout=90).returncode)' \
    xcrun lldb -b -o 'breakpoint set -r "process::bionic_boundary"' -o run \
    -o 'command script import tests/differential/host/bionic_prefix.py' \
    -o 'script bionic_prefix.observe(lldb.debugger)' -- "$driver" process \
    tests/fixtures/process-entry/build/bionic-entry 1 AETHER_PROBE=5 > "$log" 2>&1
grep '^TLS_BOUNDARY ' "$log"
