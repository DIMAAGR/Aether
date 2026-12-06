#!/usr/bin/env python3
"""Métricas de uma etapa: log com horário, ações do Ninja e pico de memória.

begin  grava o número de linhas de cada .ninja_log antes da etapa.
tee    replica a saída da etapa e grava um log com EPOCH de cada linha.
end    resume a etapa em JSON com a configuração efetiva e a receita.
"""
import argparse
import json
import re
import sys
import time
from pathlib import Path

PROGRESS = re.compile(r"^\[\s*\d+% (\d+)/(\d+)(?: [^\]]*)?\] ?(.*)")


def ninja_logs(out):
    out = Path(out)
    if not out.is_dir():
        return []
    return sorted(out.glob(".ninja_log")) + sorted(out.glob("*/.ninja_log")) \
        + sorted(out.glob("*/*/.ninja_log"))


def begin(options):
    for log in ninja_logs(options.out):
        with open(log, "rb") as stream:
            print(f"{log}\t{sum(1 for _ in stream)}")


def tee(options):
    stamped = open(options.stamped, "ab")
    plain = open(options.plain, "ab") if options.plain else None
    for line in sys.stdin.buffer:
        sys.stdout.buffer.write(line)
        sys.stdout.buffer.flush()
        stamped.write(f"{time.time():.6f}\t".encode() + line)
        if plain:
            plain.write(line)
    stamped.close()
    if plain:
        plain.close()


def summarize(log, start, end, ninja_before, out, samples):
    lines = []
    for row in Path(log).read_text(errors="replace").splitlines():
        stamp, _, text = row.partition("\t")
        lines.append((float(stamp), text))
    soong = [m.group(0) for _, text in lines for m in [re.search(
        r"#### (build completed successfully|failed to build some targets).*####", text)] if m]

    # Progresso do soong_ui: `[ 39% 56/142 17m48s remaining] ação`. O total
    # muda enquanto o Ninja descarta trabalho, mas o contador só reinicia numa
    # nova invocação. Uma fase termina quando o contador volta.
    phases, actions = [], []
    for _, text in lines:
        m = PROGRESS.match(text)
        if not m:
            continue
        done, total = int(m.group(1)), int(m.group(2))
        if not phases or done <= phases[-1]["last"]:
            phases.append({"total": total, "last": done})
        phases[-1].update(total=total, last=done)
        actions.append(m.group(3))

    before = {}
    for row in Path(ninja_before).read_text().splitlines():
        path, count = row.rsplit("\t", 1)
        before[path] = int(count)
    ninja = []
    for log_path in ninja_logs(out):
        text = log_path.read_text(errors="replace").splitlines()
        fresh = 0
        for r in (r.split("\t") for r in text if r and not r.startswith("#")):
            if len(r) >= 3 and r[2].isdigit():
                mtime = int(r[2])
                fresh += (mtime / 1e9 if mtime > 1e14 else mtime) >= start
        ninja.append({"arquivo": str(log_path.relative_to(out)),
                      "linhas_novas": len(text) - before[str(log_path)]
                      if str(log_path) in before else None,
                      "saidas_com_mtime_na_etapa": fresh})

    memory = [r.split("\t") for r in Path(samples).read_text().splitlines()]
    memory = [r for r in memory if len(r) == 5]
    kib = lambda i: max((int(r[i]) for r in memory), default=None)
    cgroup = [int(r[4]) for r in memory if r[4].isdigit()]
    return actions, {
        "segundos_totais": round(end - start, 1),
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
            "definicao": "ram usada = MemTotal - MemAvailable; memory.peak cobre a vida do cgroup",
        },
    }


def end(options):
    actions, summary = summarize(options.log, options.start, options.end,
                                 options.ninja_before, options.out, options.samples)
    Path(options.log).with_suffix(".actions.txt").write_text(
        "\n".join(actions) + ("\n" if actions else ""))
    summary["memoria"]["cgroup_memory_peak_bytes"] = options.cgroup_peak
    report = {"etapa": options.label, "execucao": options.run, "status": options.status,
              **summary,
              "receita": json.loads(Path(options.recipe).read_text()),
              "configuracao": json.loads(Path(options.config).read_text())}
    text = json.dumps(report, ensure_ascii=False, indent=2) + "\n"
    Path(options.output).write_text(text)
    sys.stdout.write(text)


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    p = commands.add_parser("begin")
    p.add_argument("--out", required=True)
    p.set_defaults(handler=begin)
    p = commands.add_parser("tee")
    p.add_argument("--stamped", required=True)
    p.add_argument("--plain")
    p.set_defaults(handler=tee)
    p = commands.add_parser("end")
    for name in ("label", "run", "log", "samples", "ninja-before", "out", "cgroup-peak",
                 "recipe", "config", "output"):
        p.add_argument(f"--{name}", required=True)
    p.add_argument("--status", type=int, required=True)
    p.add_argument("--start", type=float, required=True)
    p.add_argument("--end", type=float, required=True)
    p.set_defaults(handler=end)
    options = parser.parse_args(argv)
    options.handler(options)


if __name__ == "__main__":
    main(sys.argv[1:])
