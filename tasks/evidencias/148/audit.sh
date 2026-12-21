#!/bin/sh
# Post-session audits (builds 31 to 33), over one v6 batch and one native batch.
# usage: audit.sh <v6-batch-dir> <native-batch-dir> <suffix> <tsv>
cd /Users/italomatos/developer/miscelaneous/aether || exit 2
E=$HOME/.local/share/aether-context-tools/bin/evidence-run
V6=$1; NATIVE=$2; SUF=$3; OUT=$4
: > "$OUT"
DIRS=$(ls -d "$V6"/v6-public/activity-* "$V6"/v6-temporary/activity-* "$NATIVE"/native-counter/activity-* | tr '\n' ' ')
VIS="$(ls -d "$V6"/v6-public/activity-*) $(for d in "$V6"/v6-temporary/activity-*; do [ -f $d/activity-probe.stderr ] && echo $d; done) $(ls -d "$NATIVE"/native-counter/activity-*)"
ACTS=$(for d in $DIRS; do printf '%s/activation.jsonl ' "$d"; done)
EV=tasks/evidencias/148
step() {
  name=$1; file=$2; shift 2
  line=$("$E" "$@" 2>&1 | sed -n 's/^Evidência completa: //p')
  rc=$(cat "$line/exit.txt")
  [ -n "$file" ] && cp "$line/stdout.log" "$EV/$file"
  printf '%s\t%s\t%s\n' "$name" "$rc" "$line" >> "$OUT"
}
step session-snapshot "session$SUF.jsonl" target/session_snapshot32 $DIRS
step visual-files "files$SUF.jsonl" sh tasks/evidencias/141/visual_files.sh $VIS
step visual-io "visual$SUF.jsonl" sh tasks/evidencias/141/visual_io.sh $VIS
step artifact-io "artifact$SUF.jsonl" sh tasks/evidencias/141/artifact_io.sh $DIRS
step reuse "reuse$SUF.jsonl" sh tasks/evidencias/141/reuse.sh $DIRS
step native-snapshot "projection$SUF.jsonl" target/native_snapshot32 $DIRS
step launch-cost "launch$SUF.jsonl" cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example launch_cost -- $VIS
step readiness "readiness$SUF.jsonl" jq -nce -f tasks/evidencias/134/readiness.jq $ACTS
step counter-cost "counter$SUF.jsonl" cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example counter_cost -- "$V6"
step confinement "confinement$SUF.jsonl" sh tasks/evidencias/149/confinement.sh $DIRS
step pty "" python3 tests/support/dashboard/terminal_test.py "$(basename "$V6" | sed 's/.*-//')"
echo done >> "$OUT"
