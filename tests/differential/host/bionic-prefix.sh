#!/bin/sh
# Requer a cópia já conferida por tests/differential/run.sh entry_bionic.
set -eu
cd "$(dirname "$0")/../../.."
driver=${AETHER_DIFF_DRIVER:-}
if [ -z "$driver" ]; then
    driver=$(cargo test --locked --test differential --no-run --message-format=json |
    python3 -c 'import json, sys
records = list(map(json.loads, sys.stdin))
if not records or not records[-1].get("success"):
    sys.exit("Cargo não concluiu o build do driver")
print(next(r["executable"] for r in records if r.get("executable") and r["target"]["name"] == "differential"))')
fi
mode=original-prefix
breakpoint=bionic_boundary
case "$#:${1:-}" in
    0:) observer="observe(lldb.debugger, False)"; marker=TLS_BOUNDARY; log=target/differential/bionic-prefix.log ;;
    1:--through-tls) observer="observe(lldb.debugger, True)"; marker=SYSCALL_BOUNDARY; log=target/differential/bionic-tls.log ;;
    1:--adapted) mode=process; observer="observe_adapted(lldb.debugger)"; marker=ADAPTED_BOUNDARY; log=target/differential/bionic-adapted.log ;;
    1:--contagem) mode=process; observer="observe_adapted(lldb.debugger, True)"; marker=TLS_EXECUCOES; log=target/differential/bionic-contagem.log ;;
    1:--completo-tlv|1:--completo-bridge)
        strategy=${1#--completo-}
        export AETHER_BIONIC_TLS="$strategy"
        export AETHER_BIONIC_NO_TRACE=1
        breakpoint=bionic_worker_boundary
        mode=linux-worker
        observer="observe_complete(lldb.debugger, '$strategy')"
        marker=TLS_
        log="target/differential/bionic-completo-$strategy.log"
        ;;
    *) echo "uso: $0 [--through-tls|--adapted|--contagem|--completo-tlv|--completo-bridge]" >&2; exit 2 ;;
esac
local_log=$(mktemp "${log}.XXXXXX")
trap 'rm -f "$local_log"' EXIT
python3 -c 'import subprocess,sys; sys.exit(subprocess.run(sys.argv[1:],timeout=90).returncode)' \
    xcrun lldb -b -o "breakpoint set -r 'process::$breakpoint'" -o run \
    -o 'command script import tests/differential/host/bionic_prefix.py' \
    -o "script bionic_prefix.$observer" -- "$driver" "$mode" \
    "${AETHER_OBSERVED_PIE:-tests/fixtures/process-entry/build/bionic-entry}" 1 AETHER_PROBE=5 > "$local_log" 2>&1
cp "$local_log" "$log"
if [ "$marker" = ADAPTED_BOUNDARY ]; then grep "^TLS_HASHES " "$local_log"; fi
if [ "$marker" = TLS_EXECUCOES ]; then grep "^ADAPTED_BOUNDARY " "$local_log"; fi
grep "^${marker}" "$local_log"
