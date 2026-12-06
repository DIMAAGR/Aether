#!/usr/bin/env python3
"""AET-093: compare the RW → RX copy loader with the experimental MAP_JIT publication.

Two parts, kept apart. The functional contracts (`check_cases`) run the ELF
fixtures and the complete Bionic bootstrap in the copy and MAP_JIT variants
across signing profiles; only these gate the exit status. The security
investigation (`window`) runs the per-thread W^X experiments of `jit_window.c`,
repeats each several times, classifies each cell as stable or inconclusive, and
never affects the exit status: it documents a limitation, not a contract.

Builds the default CLI and differential driver (the baseline and control) and the
`jit-publication` variant, signs temporary copies, and measures both. Production
binaries, their signature and their entitlements are not touched. `--observe`
prints functional divergences without failing; `--rounds N` sets the measured
rounds (`--rounds 0` skips measurement).
"""

import argparse
import json
from pathlib import Path
import platform
import plistlib
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
from code_publication import ALLOWLIST, JIT, SANDBOX, UNSIGNED, run, sign, signature  # noqa: E402

ROOT = Path(__file__).resolve().parents[3]
WINDOW_SOURCE = Path(__file__).with_name("jit_window.c")
VARIANTS = {
    "cópia": ((), ROOT / "target"),
    "jit": (("--features", "jit-publication", "--target-dir", str(ROOT / "target/jit")),
            ROOT / "target/jit"),
}
# Artefatos que a cópia da raiz leva, inclusive para o bundle com App Sandbox.
ARTIFACTS = (
    "tests/fixtures/native-probe/build/libprobe.so",
    "tests/fixtures/elf-minimal/build/libaether_fault.so",
    "tests/fixtures/elf-data/build/libaether_data.so",
    "tests/fixtures/elf-reloc/build/libaether_reloc.so",
    "tests/fixtures/elf-import/build/libaether_import.so",
    "tests/fixtures/elf-import/build/libaether_provider.so",
    "tests/fixtures/elf-scs/build/libaether_scs_control.so",
    "tests/fixtures/process-entry/build/bionic-entry",
    "target/differential/bionic/linker64",
    "target/differential/bionic/files",
)
F = "tests/fixtures/"
# (caso, executável, argumentos, status, trechos exigidos)
CASES = (
    ("probe", "aether", ["probe", F + "native-probe/build/libprobe.so"], 0, ("retorno: 42",)),
    ("trap", "aether", ["call", F + "elf-minimal/build/libaether_fault.so", "aether_fixture_trap"],
     5, ("encerrado por SIGTRAP",)),
    ("segmentos e BSS", "aether", ["call", F + "elf-data/build/libaether_data.so",
                                   "aether_data_sum"], 0, ("retorno: 50",)),
    ("escrita no texto", "aether", ["call", F + "elf-data/build/libaether_data.so",
                                    "aether_text_write"], 5, ("encerrado por SIGBUS",)),
    ("relocações", "aether", ["call", F + "elf-reloc/build/libaether_reloc.so",
                              "aether_reloc_data"], 0, ("retorno: 80",)),
    ("escrita em RELRO", "aether", ["call", F + "elf-reloc/build/libaether_reloc.so",
                                    "aether_relro_write"], 5, ("encerrado por SIGBUS",)),
    ("importação", "aether", ["call", F + "elf-import/build/libaether_import.so",
                              "aether_import", "5"], 0, ("retorno: 17",)),
    ("x18", "aether", ["call", F + "elf-scs/build/libaether_scs_control.so",
                       "aether_scs_chain", "5"], 0, ("retorno: 21",)),
    ("bootstrap Bionic", "worker", ["linux-worker", F + "process-entry/build/bionic-entry", "1",
                                    "AETHER_PROBE=5"], 40,
     ("processo: 664 acessos TLS adaptados na carga", "W^X verificado", "linux: exit_group=40")),
)
SUCCESS = {name: (status, present) for name, _, _, status, present in CASES}
MAP_JIT = "região(ões) de código em MAP_JIT"
DENIED = "MAP_JIT indisponível"
# (perfil, variante, Hardened Runtime, entitlements, bundle com App Sandbox, esperado)
# `esperado` substitui, por caso, o status e os trechos do caminho de sucesso.
PROFILES = (
    ("cópia ad hoc", "cópia", False, (), False, {}),
    ("cópia HR + allow-jit", "cópia", True, (JIT,), False,
     {"probe": (5, ("encerrado por SIGKILL",)), "bootstrap Bionic": (-9, ())}),
    ("cópia HR + allow-unsigned", "cópia", True, (UNSIGNED,), False, {}),
    ("jit ad hoc", "jit", False, (), False, {}),
    ("jit HR", "jit", True, (), False,
     {"probe": (4, (DENIED,)), "bootstrap Bionic": (4, (DENIED,))}),
    ("jit HR + allow-jit", "jit", True, (JIT,), False, {}),
    ("jit HR + allow-jit + allowlist", "jit", True, (JIT, ALLOWLIST), False, {}),
    ("jit App Sandbox + HR + allow-jit", "jit", True, (SANDBOX, JIT), True, {}),
)
MEASURED = ("cópia ad hoc", "jit ad hoc", "cópia HR + allow-unsigned", "jit HR + allow-jit")
WINDOW_PROFILES = (("ad hoc", False, ()), ("HR + allow-jit", True, (JIT,)),
                   ("HR + allow-jit + allowlist", True, (JIT, ALLOWLIST)))
# Investigação de segurança da janela de escrita por thread (`jit_window.c`).
# NÃO é um contrato funcional: as linhas são observadas, repetidas e
# classificadas como estáveis ou inconclusivas, e não entram no status de
# saída. O objetivo é documentar se o W^X por thread contém código nativo que
# tenta abrir a própria janela — a conclusão registrada é que não contém.
WINDOW_REPEATS = 5
WINDOW_PROBES = {
    "msr-host": "host assinado altera o modo de escrita por thread sem a libpthread",
    "msr-guest": "página MAP_JIT altera o próprio modo de escrita",
    "callback-unlisted": "callback fora da allowlist",
    "signal-window": "sinal durante a janela executa código MAP_JIT",
    "signal-masked": "sinal mascarado na janela, entregue depois",
    "thread-write": "outra thread grava enquanto a publicadora mantém a janela",
    "guest-naive": "página MAP_JIT chama o callback ingênuo",
    "guest-token": "página MAP_JIT chama o callback com verificação de token",
}


def build(variant):
    flags, target = VARIANTS[variant]
    run(["cargo", "build", "--locked", "--release", "--bin", "aether", *flags], cwd=ROOT)
    rows = run(["cargo", "test", "--release", "--locked", "--test", "differential", "--no-run",
                "--message-format=json", *flags], cwd=ROOT).stdout
    driver = next(Path(row["executable"]) for row in map(json.loads, rows.splitlines())
                  if row.get("executable") and row["target"]["name"] == "differential")
    return {"aether": target / "release/aether", "worker": driver}


def mirror(directory):
    """Cópia dos artefatos com a estrutura da raiz do repositório."""
    for artifact in ARTIFACTS:
        source, target = ROOT / artifact, directory / artifact
        target.parent.mkdir(parents=True, exist_ok=True)
        if source.is_dir():
            shutil.copytree(source, target)
        else:
            shutil.copy2(source, target)


def bundle(directory, label, kind, source, plist, root):
    """Bundle com App Sandbox: o executável só lê os recursos do bundle."""
    identifier = f"dev.aether.aet093.{kind}"
    app = directory / label / f"Aet093{kind.capitalize()}.app"
    contents = app / "Contents"
    executable = contents / "MacOS" / kind
    executable.parent.mkdir(parents=True)
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": identifier, "CFBundleExecutable": kind,
        "CFBundleName": f"Aet093{kind}", "CFBundlePackageType": "APPL", "CFBundleVersion": "1",
    }))
    shutil.copy2(source, executable)
    mirror(contents / "Resources/root")
    sign(app, identifier, hardened=True, entitlements=plist)
    run(["codesign", "--verify", "--strict", app])
    return executable, contents / "Resources/root"


def prepare(directory, profile, binaries, root):
    label, variant, hardened, entitlements, sandboxed, _ = profile
    slug = re.sub(r"[^a-z0-9]+", "-", label.replace("ó", "o")).strip("-")
    plist = None
    if entitlements:
        plist = directory / f"{slug}.entitlements"
        plist.write_bytes(plistlib.dumps({key: True for key in entitlements}))
    prepared = {}
    for kind, source in binaries[variant].items():
        if sandboxed:
            prepared[kind] = bundle(directory, slug, kind, source, plist, root)
        else:
            copy = Path(shutil.copy2(source, directory / f"aet093-{kind}-{slug}"))
            sign(copy, f"dev.aether.aet093.{kind}.{slug}", hardened=hardened, entitlements=plist)
            prepared[kind] = (copy, root)
    flags, granted = signature(prepared["aether"][0])
    print(f"perfil {label}: variante {variant}, flags {flags}, entitlements {granted}", flush=True)
    return prepared


def execute(prepared, kind, arguments, timeout=90, wrapper=()):
    executable, root = prepared[kind]
    arguments = [str(root / a) if a.startswith(F) else a for a in arguments]
    environment = {"PATH": "/usr/bin:/bin", "HOME": str(Path.home()),
                   "AETHER_DIFFERENTIAL_ROOT": str(root), "AETHER_BIONIC_NO_TRACE": "1"}
    start = time.perf_counter_ns()
    result = subprocess.run([*wrapper, executable, *arguments], capture_output=True, text=True,
                            timeout=timeout, env=environment, cwd=root)
    elapsed = time.perf_counter_ns() - start
    return result.returncode, result.stdout + result.stderr, elapsed


def check_cases(profile, prepared):
    label, variant, _, _, _, overrides = profile
    failures = []
    for name, kind, arguments, _, _ in CASES:
        if overrides and name not in overrides:
            continue
        status, present = overrides.get(name, SUCCESS[name])
        code, output, _ = execute(prepared, kind, arguments)
        lines = [line for line in output.splitlines() if any(key in line for key in (
            "retorno:", "encerrado", "exit_group", "acessos TLS", "W^X", "MAP_JIT", "erro:"))]
        print(f"{label} · {name}: status {code}")
        print("\n".join(f"  {line}" for line in lines), flush=True)
        expect_jit = variant == "jit" and kind == "aether" and name not in overrides
        if (code != status or any(key not in output for key in present)
                or (expect_jit and MAP_JIT not in output)
                or (variant == "cópia" and MAP_JIT in output)):
            failures.append(f"{label} · {name}: status {code}")
    return failures


def measure(prepared_by_label, rounds):
    """Rodadas intercaladas entre perfis: Bionic com /usr/bin/time -l e probe da CLI."""
    keys = ("carga do intérprete ns", "execução do bootstrap ns")
    samples = {label: {k: [] for k in (*keys, "footprint", "rss", "worker", "probe")}
               for label in MEASURED}
    worker = next(arguments for name, _, arguments, _, _ in CASES if name == "bootstrap Bionic")
    probe = next(arguments for name, _, arguments, _, _ in CASES if name == "probe")
    for round_ in range(rounds + 1):
        order = MEASURED if round_ % 2 == 0 else tuple(reversed(MEASURED))
        for label in order:
            prepared = prepared_by_label[label]
            code, output, elapsed = execute(prepared, "worker", worker,
                                            wrapper=("/usr/bin/time", "-l"))
            if code != 40:
                raise SystemExit(f"medição {label}: status {code}")
            code_probe, _, probe_elapsed = execute(prepared, "aether", probe)
            if code_probe != 0:
                raise SystemExit(f"medição {label}: probe com status {code_probe}")
            if round_ == 0:
                continue  # aquecimento do cache de arquivos e das assinaturas
            sample = samples[label]
            for key in keys:
                sample[key].append(int(re.search(rf"medição: {key} (\d+)", output)[1]))
            sample["footprint"].append(int(re.search(r"(\d+)\s+peak memory footprint", output)[1]))
            sample["rss"].append(int(re.search(r"(\d+)\s+maximum resident set size", output)[1]))
            sample["worker"].append(elapsed)
            sample["probe"].append(probe_elapsed)
    median = lambda values: statistics.median(values)
    print(f"\n## Medições: {rounds} rodadas intercaladas, mediana (mín–máx)\n")
    print("| Perfil | Carga do linker64 | Execução do bootstrap | Worker ponta a ponta | "
          "Footprint de pico | RSS máximo | `aether probe` ponta a ponta |")
    print("| --- | --- | --- | --- | --- | --- | --- |")
    ms = lambda v: f"{median(v) / 1e6:.2f} ms ({min(v) / 1e6:.2f}–{max(v) / 1e6:.2f})"
    mib = lambda v: f"{median(v) / 2**20:.2f} MiB ({min(v) / 2**20:.2f}–{max(v) / 2**20:.2f})"
    for label in MEASURED:
        s = samples[label]
        print(f"| {label} | {ms(s[keys[0]])} | {ms(s[keys[1]])} | {ms(s['worker'])} | "
              f"{mib(s['footprint'])} | {mib(s['rss'])} | {ms(s['probe'])} |")
    print(flush=True)


def bench_calls(binaries):
    """Custo de chamada em regime: mesma rotina ARM64 por dyld e pelo Aether."""
    print("## Chamada em regime (`driver arm64-bench`, ad hoc), mediana por chamada\n")
    print("A frequência do núcleo muda entre execuções; a razão, medida na mesma rodada, é a")
    print("comparação válida entre variantes.\n")
    print("| Variante | Modo | Mach-O por dyld | ELF pelo Aether | Razão ELF/Mach-O |")
    print("| --- | --- | --- | --- | --- |")
    for variant, paths in binaries.items():
        result = subprocess.run([paths["worker"], "arm64-bench"], capture_output=True, text=True,
                                timeout=600, cwd=ROOT)
        if result.returncode != 0:
            raise SystemExit(f"arm64-bench {variant}: status {result.returncode}")
        rows = {}
        for line in result.stdout.splitlines():
            fields = line.split("\t")
            if fields[0] == "amostra":
                mode, calls = fields[1], int(fields[3])
                rows.setdefault(mode, ([], []))
                rows[mode][0].append(int(fields[5]) / calls)
                rows[mode][1].append(int(fields[6]) / calls)
        for mode, (native, elf) in rows.items():
            n, e = statistics.median(native), statistics.median(elf)
            print(f"| {variant} | {mode} | {n:.2f} ns | {e:.2f} ns | {e / n:.3f} |")
    print(flush=True)


def window_outcome(copy, mode):
    """Uma execução: resultado observável do processo."""
    result = subprocess.run([copy, mode], capture_output=True, text=True, timeout=30)
    if result.returncode < 0:
        return signal.Signals(-result.returncode).name
    values = dict(re.findall(r"^(\w+): (-?\d+)$", result.stdout, re.M))
    parts = [f"{key} {values[key]}" for key in ("tratador", "callback", "retorno")
             if key in values and not (mode == "signal-masked" and key == "tratador")]
    return ", ".join(parts) or f"saída {result.returncode}"


def window(directory):
    """Investigação de segurança, não um contrato: executa cada experimento
    `WINDOW_REPEATS` vezes por perfil e classifica cada célula como estável ou
    inconclusiva. Não contribui para o status de saída. Preserva a evidência,
    inclusive os resultados desfavoráveis."""
    binary = directory / "jit-window"
    run(["xcrun", "clang", "-O1", "-Wall", "-Wextra", "-Werror", "-o", binary, WINDOW_SOURCE])
    copies = []
    for label, hardened, entitlements in WINDOW_PROFILES:
        slug = re.sub(r"[^a-z0-9]+", "-", label.lower()).strip("-")
        copy = Path(shutil.copy2(binary, directory / f"aet093-window-{slug}"))
        plist = None
        if entitlements:
            plist = directory / f"window-{slug}.entitlements"
            plist.write_bytes(plistlib.dumps({key: True for key in entitlements}))
        sign(copy, f"dev.aether.aet093.window.{slug}", hardened=hardened, entitlements=plist)
        copies.append(copy)
    print("## Investigação de segurança: janela de escrita por thread "
          f"(`jit_window.c`, {WINDOW_REPEATS} execuções por célula)\n")
    print("Não é um contrato funcional e não afeta o status de saída. Classifica cada célula")
    print("como estável (mesmo resultado em todas as execuções) ou inconclusiva. A proteção")
    print("`retorno 43`, `tratador 43` ou escrita bem-sucedida indica que a janela por thread")
    print("não conteve a alteração do código.\n")
    print("| Experimento | " + " | ".join(label for label, _, _ in WINDOW_PROFILES) + " |")
    print("| --- |" + " --- |" * len(WINDOW_PROFILES))
    inconclusive = []
    for mode, description in WINDOW_PROBES.items():
        cells = []
        for label, copy in zip((p[0] for p in WINDOW_PROFILES), copies):
            seen = [window_outcome(copy, mode) for _ in range(WINDOW_REPEATS)]
            distinct = sorted(set(seen))
            if len(distinct) == 1:
                cells.append(distinct[0])
            else:
                cells.append("inconclusivo: " + " / ".join(distinct))
                inconclusive.append(f"{mode} · {label}: {distinct}")
        print(f"| `{mode}` ({description}) | " + " | ".join(cells) + " |", flush=True)
    print()
    if inconclusive:
        print("Células inconclusivas (resultado não determinístico, investigação em aberto):")
        for item in inconclusive:
            print(f"- {item}")
    else:
        print("Todas as células foram estáveis nesta execução.")
    print("\nConclusão registrada: o W^X por thread do MAP_JIT não é uma fronteira de segurança")
    print("contra código nativo hostil. A contenção de código convidado não confiável depende")
    print("da separação de processo e do App Sandbox (AET-038), ainda a validar.\n", flush=True)
    return inconclusive


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--observe", action="store_true")
    parser.add_argument("--rounds", type=int, default=15)
    args = parser.parse_args()
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        raise SystemExit("A prova requer macOS ARM64 nativo")
    for command in (("sw_vers",), ("csrutil", "status"), ("sysctl", "-n", "machdep.cpu.brand_string"),
                    ("rustc", "--version"), ("xcrun", "clang", "--version")):
        print(run(list(command)).stdout.strip(), flush=True)
    for artifact in ARTIFACTS:
        if not (ROOT / artifact).exists():
            raise SystemExit(f"artefato ausente: {artifact}; rode tests/differential/run.sh entry_bionic")
    binaries = {variant: build(variant) for variant in VARIANTS}
    failures = []
    with tempfile.TemporaryDirectory(prefix="aether-aet093-", dir="/private/tmp") as path:
        directory = Path(path)
        root = directory / "root"
        mirror(root)
        print("\n## Casos por perfil\n", flush=True)
        prepared = {}
        for profile in PROFILES:
            prepared[profile[0]] = prepare(directory, profile, binaries, root)
            failures += check_cases(profile, prepared[profile[0]])
            print(flush=True)
        if args.rounds:
            measure(prepared, args.rounds)
            bench_calls(binaries)
        # A janela de escrita é investigação de segurança: observada e
        # classificada, nunca somada às falhas funcionais nem ao status.
        inconclusive = window(directory)
    if failures:
        print("## Contratos funcionais com observação diferente da registrada\n")
        print("\n".join(failures))
        if not args.observe:
            raise SystemExit("contrato funcional divergente")
        print("\nmodo de observação: diferenças não comparadas")
        return
    print("contratos funcionais: todos coincidem com o registro")
    if inconclusive:
        print(f"investigação de segurança: {len(inconclusive)} célula(s) inconclusiva(s), "
              "registradas acima e na tarefa; não alteram o status")


if __name__ == "__main__":
    main()
