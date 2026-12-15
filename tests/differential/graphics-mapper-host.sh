#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
if [ "${1:-}" != --built ]; then sh tests/fixtures/graphics-buffer/build-mapper.sh; fi
logs=target/differential/graphics-mapper
cargo test --locked --no-default-features --release --test differential --no-run --message-format=json \
    > "$logs/cargo.jsonl"
driver=$(python3 -c 'import json, sys
for line in sys.stdin:
    row = json.loads(line)
    if row.get("executable") and row["target"]["name"] == "differential":
        print(row["executable"])
' < "$logs/cargo.jsonl")
test -x "$driver"
uuidgen | tr '[:upper:]' '[:lower:]' > "$logs/boot-id"
"$driver" linux-launch graphics-mapper "$logs/boot-id"
