#!/usr/bin/env bash
# Mede uma etapa da receita: tempo, ações do Ninja e pico de memória.
# Uso: measure.sh <rótulo> <comando...>
# Não faz parte da identidade da receita. Seu SHA-256 entra no relatório.
set -euo pipefail
export LC_ALL=C

(( $# >= 2 )) || { echo "uso: $0 <rótulo> <comando...>" >&2; exit 2; }
label=$1
shift
root=${AETHER_ROOT:-/content/aether-art-r1}
meminfo=${AETHER_MEMINFO:-/proc/meminfo}
metrics=$root/state/metrics
mkdir -p "$metrics"
run=$label-$(date -u +%Y%m%dT%H%M%SZ)
log=$metrics/$run.log
samples=$metrics/$run.memory.tsv
ninja_before=$metrics/$run.ninja-before.tsv

# Linhas de cada .ninja_log antes da etapa.
: > "$ninja_before"
if [[ -d $root/aosp/out ]]; then
    find "$root/aosp/out" -maxdepth 3 -name .ninja_log -type f -print0 |
        while IFS= read -r -d '' file; do
            printf '%s\t%s\n' "$file" "$(wc -l < "$file")"
        done > "$ninja_before"
fi

cgroup=/sys/fs/cgroup$(awk -F: '$1 == "0" {print $3}' /proc/self/cgroup 2>/dev/null || true)
sample() {
    while :; do
        awk -v t="$EPOCHREALTIME" '
            /^MemTotal:/ {total = $2} /^MemAvailable:/ {available = $2}
            /^SwapTotal:/ {swap = $2} /^SwapFree:/ {swap_free = $2}
            END {printf "%s\t%d\t%d\t%d", t, total, total - available, swap - swap_free}
        ' "$meminfo"
        printf '\t%s\n' "$(cat "$cgroup/memory.current" 2>/dev/null || echo -)"
        sleep 2
    done
}
sample > "$samples" 9>&- &
sampler=$!
trap 'kill "$sampler" 2>/dev/null || true' EXIT

start=$EPOCHREALTIME
set +e
"$@" 2>&1 | {
    while IFS= read -r line; do
        printf '%s\n' "$line"
        printf '%s\t%s\n' "$EPOCHREALTIME" "$line" >&3
    done
} 3>> "$log"
status=${PIPESTATUS[0]}
set -e
end=$EPOCHREALTIME
kill "$sampler" 2>/dev/null || true
wait "$sampler" 2>/dev/null || true

AETHER_RUN=$run AETHER_LABEL=$label AETHER_STATUS=$status AETHER_START=$start \
AETHER_END=$end AETHER_LOG=$log AETHER_SAMPLES=$samples \
AETHER_NINJA_BEFORE=$ninja_before AETHER_OUT=$root/aosp/out \
AETHER_CGROUP_PEAK=$(cat "$cgroup/memory.peak" 2>/dev/null || echo -) \
AETHER_MEASURE_SHA=$(sha256sum "$0" | cut -d ' ' -f1) \
python3 - "$metrics/$run.json" <<'PY'
import json, os, re, sys
from pathlib import Path

env = os.environ
start, end = float(env["AETHER_START"]), float(env["AETHER_END"])
lines = []
for row in Path(env["AETHER_LOG"]).read_text(errors="replace").splitlines():
    stamp, _, text = row.partition("\t")
    lines.append((float(stamp), text))

# Fase de compilação: até o início do checkpoint de out, quando houver.
saving = next((t for t, text in lines if text.startswith("Saving out in ")), None)
soong = [m.group(0) for _, text in lines
         for m in [re.search(r"#### (build completed successfully|failed to build some targets).*####", text)] if m]

# Progresso do soong_ui. Cada fase reinicia o contador.
phases, actions = [], []
for _, text in lines:
    m = re.match(r"^\[\s*\d+% (\d+)/(\d+)\] ?(.*)", text)
    if not m:
        continue
    done, total = int(m.group(1)), int(m.group(2))
    if not phases or total != phases[-1]["total"] or done < phases[-1]["last"]:
        phases.append({"total": total, "last": done})
    phases[-1]["last"] = done
    actions.append(m.group(3))
Path(env["AETHER_LOG"]).with_suffix(".actions.txt").write_text("\n".join(actions) + "\n")

# Entradas do .ninja_log escritas durante a etapa.
before = {}
for row in Path(env["AETHER_NINJA_BEFORE"]).read_text().splitlines():
    path, count = row.rsplit("\t", 1)
    before[path] = int(count)
ninja = []
out = Path(env["AETHER_OUT"])
logs = sorted(out.glob(".ninja_log")) + sorted(out.glob("*/.ninja_log")) + sorted(out.glob("*/*/.ninja_log"))
for log in logs:
    text = log.read_text(errors="replace").splitlines()
    rows = [r.split("\t") for r in text if r and not r.startswith("#")]
    fresh = 0
    for r in rows:
        if len(r) >= 3 and r[2].isdigit():
            mtime = int(r[2])
            fresh += (mtime / 1e9 if mtime > 1e14 else mtime) >= start
    count = len(text)
    ninja.append({"arquivo": str(log.relative_to(out)),
                  "linhas_novas": count - before.get(str(log), 0) if str(log) in before else None,
                  "saidas_com_mtime_na_etapa": fresh})

memory = [r.split("\t") for r in Path(env["AETHER_SAMPLES"]).read_text().splitlines()]
memory = [r for r in memory if len(r) == 5]
kib = lambda i: max((int(r[i]) for r in memory), default=None)
cgroup = [int(r[4]) for r in memory if r[4].isdigit()]
report = {
    "etapa": env["AETHER_LABEL"], "execucao": env["AETHER_RUN"], "status": int(env["AETHER_STATUS"]),
    "measure_sha256": env["AETHER_MEASURE_SHA"],
    "segundos_totais": round(end - start, 1),
    "segundos_compilacao": round((saving or end) - start, 1),
    "segundos_checkpoint": round(end - saving, 1) if saving else 0.0,
    "soong": soong,
    "fases_ninja": phases,
    "acoes_ninja_executadas": sum(p["last"] for p in phases),
    "ninja_log": ninja,
    "memoria": {
        "amostras_2s": len(memory),
        "ram_total_kib": kib(1),
        "pico_ram_usada_kib": kib(2),
        "pico_swap_usado_kib": kib(3),
        "pico_cgroup_current_bytes": max(cgroup, default=None),
        "cgroup_memory_peak_bytes": env["AETHER_CGROUP_PEAK"],
        "definicao": "ram usada = MemTotal - MemAvailable; memory.peak cobre a vida do cgroup",
    },
}
Path(sys.argv[1]).write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
print(json.dumps(report, ensure_ascii=False, indent=2))
PY
exit "$status"
