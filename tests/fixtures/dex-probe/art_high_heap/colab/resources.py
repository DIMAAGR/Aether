#!/usr/bin/env python3
"""Configuração operacional da receita: CLI, detecção do host, --auto e validação.

A configuração muda só o paralelismo, a compressão e as janelas. Ela não entra
na identidade dos insumos da build. colab.sh avalia a saída em shell.
Sem --auto, os valores omitidos usam os padrões conservadores da receita
original: dois jobs, um job highmem, gzip -1 e janelas de 2h e 90m.
"""
import argparse
import json
import math
import os
import re
import shlex
import shutil
import sys

GIB = 1024 ** 3
COMMANDS = ("sync", "graph", "build", "audit", "save", "restore")
DEFAULTS = {
    "jobs": 2,
    "highmem_jobs": 1,
    "go_procs": 2,
    "sync_jobs": 2,
    "compression": "gzip",
    "compression_jobs": 1,
    "compression_level": 1,
}
LIMITS = {"jobs": 256, "highmem_jobs": 256, "go_procs": 1024, "sync_jobs": 64,
          "compression_jobs": 256, "compression_level": 9}
WINDOWS = {"sync": ("2h", "AETHER_SYNC_WINDOW"), "build": ("90m", "AETHER_BUILD_WINDOW")}
# Heurísticas do --auto. Memória estimada por ação comum e por ação highmem.
JOB_MEMORY = 2 * GIB
HIGHMEM_MEMORY = 10 * GIB
MIN_RESERVE = 2 * GIB
RESERVE_FRACTION = 0.10
MAX_SYNC_JOBS = 8
UNITS = {"": 1, "K": 1024, "M": 1024 ** 2, "G": GIB, "T": 1024 ** 4}


class ConfigError(argparse.ArgumentTypeError):
    pass


def parse_size(text):
    match = re.fullmatch(r"(\d+(?:\.\d+)?)\s*([KMGT]?)(?:i?B)?", text.strip(), re.I)
    if not match:
        raise ConfigError(f"tamanho inválido: {text!r}; use, por exemplo, 45G ou 512M")
    return int(float(match.group(1)) * UNITS[match.group(2).upper()])


def parse_window(text):
    if not re.fullmatch(r"[1-9]\d*[smhd]?", text):
        raise ConfigError(f"janela inválida: {text!r}; use, por exemplo, 90m ou 2h")
    return text


def read(path):
    try:
        with open(path) as stream:
            return stream.read()
    except OSError:
        return None


class Host:
    """Recursos visíveis ao processo: afinidade de CPU, /proc/meminfo e cgroup."""

    def __init__(self, proc="/proc", cgroup="/sys/fs/cgroup", cpus=None, which=shutil.which):
        self.proc, self.cgroup, self._cpus, self.which = proc, cgroup, cpus, which

    def _cgroup_dirs(self):
        text = read(os.path.join(self.proc, "self/cgroup")) or ""
        v2, v1 = None, {}
        for line in text.splitlines():
            _, controllers, path = line.split(":", 2)
            if controllers == "":
                v2 = os.path.join(self.cgroup, path.lstrip("/"))
            for name in controllers.split(","):
                if name:
                    v1[name] = os.path.join(self.cgroup, name, path.lstrip("/"))
        return v2, v1

    def cpus(self):
        count = self._cpus
        if count is None and hasattr(os, "sched_getaffinity"):
            count = len(os.sched_getaffinity(0))
        count = count or os.cpu_count()
        v2, v1 = self._cgroup_dirs()
        quota = None
        if v2 and (value := read(os.path.join(v2, "cpu.max"))):
            limit, period = value.split()[:2]
            if limit != "max":
                quota = math.ceil(int(limit) / int(period))
        elif "cpu" in v1:
            limit = read(os.path.join(v1["cpu"], "cpu.cfs_quota_us"))
            period = read(os.path.join(v1["cpu"], "cpu.cfs_period_us"))
            if limit and period and int(limit) > 0:
                quota = math.ceil(int(limit) / int(period))
        return {"vcpus": count, "cota_cgroup": quota,
                "efetivas": min(c for c in (count, quota) if c) if count else quota}

    def memory(self):
        info = {}
        for line in (read(os.path.join(self.proc, "meminfo")) or "").splitlines():
            key, _, value = line.partition(":")
            if value.strip().endswith("kB"):
                info[key] = int(value.split()[0]) * 1024
        total, available = info.get("MemTotal"), info.get("MemAvailable")
        v2, v1 = self._cgroup_dirs()
        limit = usage = None
        if v2:
            raw = (read(os.path.join(v2, "memory.max")) or "").strip()
            limit = int(raw) if raw.isdigit() else None
            current = (read(os.path.join(v2, "memory.current")) or "").strip()
            stat = read(os.path.join(v2, "memory.stat")) or ""
            inactive = next((int(l.split()[1]) for l in stat.splitlines()
                             if l.startswith("inactive_file ")), 0)
            usage = int(current) - inactive if current.isdigit() else None
        elif "memory" in v1:
            raw = (read(os.path.join(v1["memory"], "memory.limit_in_bytes")) or "").strip()
            limit = int(raw) if raw.isdigit() and int(raw) < 1 << 60 else None
            raw = (read(os.path.join(v1["memory"], "memory.usage_in_bytes")) or "").strip()
            usage = int(raw) if raw.isdigit() else None
        if limit and total:
            total = min(total, limit)
        if limit and usage is not None and available is not None:
            available = min(available, max(limit - usage, 0))
        return {"total": total, "disponivel": available, "limite_cgroup": limit}


def build_parser():
    parser = argparse.ArgumentParser(
        prog="colab.sh", description="Receita Colab da APEX ART de heap alto.")
    parser.add_argument("command", choices=COMMANDS)
    parser.add_argument("args", nargs="*", help="sync: caminhos r1; save: sources|out; restore: diretório")
    parser.add_argument("--profile", help="composição: export ou mainline")
    parser.add_argument("--auto", action="store_true", help="deriva os valores omitidos do host")
    parser.add_argument("--dry-run", action="store_true", help="mostra a configuração efetiva e sai")
    parser.add_argument("--local-only", action="store_true", help="sync sem rede")
    parser.add_argument("--jobs", type=int, help="ações paralelas do Ninja")
    parser.add_argument("--ram", type=parse_size, help="orçamento de RAM da build")
    parser.add_argument("--memory-reserve", type=parse_size, help="RAM reservada ao sistema no --auto")
    parser.add_argument("--highmem-jobs", type=int, help="NINJA_HIGHMEM_NUM_JOBS")
    parser.add_argument("--go-procs", type=int, help="GOMAXPROCS do Soong")
    parser.add_argument("--sync-jobs", type=int, help="jobs do repo sync")
    parser.add_argument("--compression", choices=("gzip", "pigz"), help="compressor dos checkpoints")
    parser.add_argument("--compression-jobs", type=int, help="threads do pigz")
    parser.add_argument("--compression-level", type=int, help="nível de 1 a 9")
    parser.add_argument("--window", type=parse_window, help="tempo máximo de sync ou build")
    return parser


def resolve(options, host, environ=os.environ):
    """Valores efetivos, origem de cada um e avisos."""
    warnings, value, origin = [], {}, {}
    cpus = host.cpus()
    memory = host.memory()
    ncpu = cpus["efetivas"]
    total, available = memory["total"], memory["disponivel"]

    def given(name):
        return getattr(options, name) is not None

    for name in DEFAULTS:
        if given(name):
            value[name], origin[name] = getattr(options, name), "cli"
        else:
            value[name], origin[name] = DEFAULTS[name], "padrão"
    for name, limit in LIMITS.items():
        if given(name) and not 1 <= value[name] <= limit:
            raise ConfigError(f"--{name.replace('_', '-')} deve estar entre 1 e {limit}")

    if options.ram is not None:
        if options.ram < GIB:
            raise ConfigError("--ram deve ser de pelo menos 1G")
        if total and options.ram > total:
            raise ConfigError(f"--ram excede a memória total detectada ({total // GIB} GiB)")
    reserve = options.memory_reserve
    if reserve is not None and total and reserve >= total:
        raise ConfigError("--memory-reserve deve ser menor que a memória total")
    if reserve is None and options.auto and total:
        reserve = max(MIN_RESERVE, int(total * RESERVE_FRACTION))
    budget = options.ram
    if budget is None and options.auto and available is not None and reserve is not None:
        budget = available - reserve
    if options.auto and budget is not None and budget < JOB_MEMORY:
        warnings.append("orçamento abaixo de 2 GiB; usando um job")

    def derive(name, computed, reason):
        if not given(name) and computed is not None:
            value[name], origin[name] = computed, "auto"
        elif not given(name):
            warnings.append(f"{name}: {reason}; mantido o padrão conservador")

    if options.auto:
        by_memory = max(budget // JOB_MEMORY, 1) if budget is not None else None
        jobs = min(c for c in (ncpu, by_memory) if c) if (ncpu or by_memory) else None
        derive("jobs", jobs and min(jobs, LIMITS["jobs"]), "CPU e memória não detectadas")
        derive("highmem_jobs", None if budget is None else
               max(1, min(budget // HIGHMEM_MEMORY, value["jobs"])), "memória não detectada")
        derive("go_procs", ncpu and min(ncpu, LIMITS["go_procs"]), "CPU não detectada")
        derive("sync_jobs", ncpu and min(ncpu, MAX_SYNC_JOBS), "CPU não detectada")
        if not given("compression"):
            value["compression"] = "pigz" if host.which("pigz") else "gzip"
            origin["compression"] = "auto"
        if value["compression"] == "pigz":
            derive("compression_jobs", ncpu, "CPU não detectada")

    if value["compression"] == "pigz" and not host.which("pigz"):
        warnings.append("pigz ausente; usando gzip, compatível com os mesmos checkpoints")
        value["compression"], origin["compression"] = "gzip", "fallback"
    if value["compression"] == "gzip" and value["compression_jobs"] != 1:
        if given("compression_jobs"):
            warnings.append("gzip usa uma thread; --compression-jobs ignorado")
        value["compression_jobs"], origin["compression_jobs"] = 1, "gzip"
    if value["highmem_jobs"] > value["jobs"]:
        if given("highmem_jobs"):
            raise ConfigError("--highmem-jobs não pode exceder --jobs")
        value["highmem_jobs"], origin["highmem_jobs"] = value["jobs"], "limitado por jobs"
    if ncpu and value["jobs"] > 2 * ncpu:
        warnings.append(f"--jobs acima do dobro das {ncpu} CPUs efetivas")
    if budget is not None and value["jobs"] * JOB_MEMORY > budget:
        warnings.append("jobs × 2 GiB excede o orçamento de RAM")
    if budget is not None and available is not None and reserve is not None \
            and budget > available - reserve:
        warnings.append("orçamento acima da memória disponível menos a reserva")

    window = None
    if options.command in WINDOWS:
        default, variable = WINDOWS[options.command]
        if options.window:
            window, origin["window"] = options.window, "cli"
        elif environ.get(variable):
            window, origin["window"] = parse_window(environ[variable]), "env"
        else:
            window, origin["window"] = default, "padrão"
    elif options.window:
        warnings.append(f"--window não se aplica a {options.command}")
    value["window"] = window

    return {
        "comando": options.command,
        "modo": "auto" if options.auto else "manual",
        "efetivo": value,
        "origem": origin,
        "memoria": {"total": total, "disponivel": available, "limite_cgroup": memory["limite_cgroup"],
                    "reserva": reserve, "orcamento": budget},
        "cpu": cpus,
        "heuristica": {"memoria_por_job": JOB_MEMORY, "memoria_por_highmem": HIGHMEM_MEMORY,
                       "reserva_minima": MIN_RESERVE, "fracao_reserva": RESERVE_FRACTION},
        "avisos": warnings,
    }


def validate_args(options):
    count = len(options.args)
    if options.command == "restore" and count != 1:
        raise ConfigError("restore exige o diretório do checkpoint")
    if options.command == "save" and (count != 1 or options.args[0] not in ("sources", "out")):
        raise ConfigError("save exige sources ou out")
    if options.command in ("graph", "build", "audit") and count:
        raise ConfigError(f"{options.command} não aceita argumentos")
    if options.local_only and options.command != "sync":
        raise ConfigError("--local-only só se aplica a sync")


def shell(config, options):
    value = config["efetivo"]
    names = {"jobs": "AETHER_JOBS", "highmem_jobs": "AETHER_HIGHMEM_JOBS",
             "go_procs": "AETHER_GO_PROCS", "sync_jobs": "AETHER_SYNC_JOBS",
             "compression": "AETHER_COMPRESSOR", "compression_jobs": "AETHER_COMPRESSION_JOBS",
             "compression_level": "AETHER_COMPRESSION_LEVEL", "window": "AETHER_WINDOW"}
    lines = [f"{names[k]}={shlex.quote(str(value[k] or ''))}" for k in names]
    lines += [
        f"AETHER_COMMAND={options.command}",
        f"AETHER_PROFILE={shlex.quote(options.profile or '')}",
        f"AETHER_DRY_RUN={int(options.dry_run)}",
        f"AETHER_LOCAL_ONLY={int(options.local_only)}",
        f"AETHER_CONFIG_JSON={shlex.quote(json.dumps(config, ensure_ascii=False))}",
        "AETHER_ARGS=(" + " ".join(shlex.quote(a) for a in options.args) + ")",
    ]
    lines += [f"printf '%s\\n' {shlex.quote('aviso: ' + w)} >&2" for w in config["avisos"]]
    return "\n".join(lines) + "\n"


def main(argv, host=None, environ=os.environ):
    parser = build_parser()
    if any(a in ("-h", "--help") for a in argv):
        parser.print_help(sys.stderr)
        return "exit 0\n"
    try:
        options = parser.parse_intermixed_args(argv)
        validate_args(options)
        host = host or Host(environ.get("AETHER_PROC_ROOT", "/proc"),
                            environ.get("AETHER_CGROUP_ROOT", "/sys/fs/cgroup"))
        return shell(resolve(options, host, environ), options)
    except ConfigError as error:
        parser.exit(2, f"erro: {error}\n")


if __name__ == "__main__":
    sys.stdout.write(main(sys.argv[1:]))
