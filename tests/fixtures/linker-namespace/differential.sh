#!/bin/sh
# Compara o resultado observado na fixture, com o Bionic fixado da referência.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
cd "$repo"

tests/differential/run.sh --no-start entry_bionic
"$here/reference.sh"

dir="$repo/target/differential/namespace"
cargo test --locked --test differential --no-run --message-format=json > "$dir/driver.jsonl"
driver=$(python3 - "$dir/driver.jsonl" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as stream:
    for line in stream:
        artifact = json.loads(line)
        if artifact.get("executable") and artifact["target"]["name"] == "differential":
            print(artifact["executable"])
            break
    else:
        sys.exit("driver diferencial ausente")
PY
)
status=0
"$driver" linux-launch namespace > "$dir/macos.log" 2>&1 || status=$?
if [ "$status" != 42 ] ||
    ! grep -Fxq 'linux: exit_group=42' "$dir/macos.log" ||
    ! grep -Fq 'is not accessible for the namespace: [name="aether_left"' "$dir/macos.log"; then
    tail -40 "$dir/macos.log" >&2
    echo "macOS namespace: status ou diagnóstico inesperado ($status)" >&2
    exit 1
fi
echo 'macOS namespace: exit_group(42), recusa do caminho pelo Bionic original'
