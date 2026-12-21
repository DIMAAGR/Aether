#!/usr/bin/env python3
"""Mede CPU, memória e GC do ART de heap alto no Aether e no Android de referência.

Ambientes, com os mesmos DEX e opções de runtime:

aether       variante da APEX auditada no Mac, SemiSpace, loader padrão do runner.
android-ss   mesma variante, byte a byte, no emulador de referência, SemiSpace.
android-cmc  ART original pinado no emulador, CMC, que é o único coletor que ele aceita.

Pré-requisitos: `art-high-heap-apex.py --run` preparou o snapshot e
`art-reference.sh references|barriers|memory` publicou os DEX no emulador.
As rodadas intercalam os dois modos de trace do Aether com os perfis Android.
Amostras brutas e resumo ficam em
target/differential/art/high-heap-bench.
"""

import argparse
import atexit
import shlex
import hashlib
import json
import os
import re
import statistics
import subprocess
import tempfile
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
ART = ROOT / "target/differential/art"
SNAPSHOT = ART / "high-heap-apex/files"
OUT = ART / "high-heap-bench"
GUEST = "/data/local/tmp/aether-diff"
# Seção `unrestricted` do linkerconfig: aceita LD_LIBRARY_PATH para a variante.
VARIANT = "/data/local/tests/unrestricted/aether-hh"
APEX = "/apex/com.android.art"
CASES = {"references": "HighHeapDexProbe", "barriers": "HighHeapBarrierProbe",
         "memory": "ArtMemoryProbe", "throughput": "ArtThroughputProbe"}
VARIANTS = (("aether", True), ("android-ss", None), ("aether", False), ("android-cmc", None))
JARS = ("core-oj", "core-libart", "okhttp", "bouncycastle", "apache-xml")
COMMON = ["-Xint", "-Xusejit:false", "-Xnoimage-dex2oat", f"-Ximage:{GUEST}/no-boot.art"]
HEAP = ["-Xms16m", "-Xmx256m", "-XX:DumpGCPerformanceOnShutdown"]
LOGS = ["-Xuse-stderr-logger", "-verbose:gc,image,heap"]
UNITS = {"ns": 1e-6, "us": 1e-3, "ms": 1.0, "s": 1e3}


def fail(message):
    raise SystemExit(f"erro: {message}")


def sha(data):
    return hashlib.sha256(data).hexdigest()


def milliseconds(text):
    match = re.fullmatch(r"([0-9.]+)(ns|us|ms|s)?", text)
    if not match:
        fail(f"duração inválida: {text}")
    return float(match[1]) * UNITS[match[2] or "ms"]


class Device:
    def __init__(self, serial=None):
        self.physical = serial is not None
        if serial is None:
            serial = subprocess.check_output([HERE / "reference.sh", "serial"], text=True).strip()
        sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
        self.adb = [str(sdk / "platform-tools/adb"), "-s", serial]
        self.guest = GUEST
        self.phase_clock = None
        if self.physical:
            self.guest = self.shell("mktemp -d /data/local/tmp/aether-art.XXXXXXXX").strip()
            if not re.fullmatch(r"/data/local/tmp/aether-art\.[A-Za-z0-9]+", self.guest):
                fail("diretório temporário inválido")
            atexit.register(self.shell, f"rm -rf -- {self.guest}", check=False)
            self.shell(f"mkdir -p {self.guest}/art-root/etc")
            self.push(ROOT / "tests/fixtures/dex-probe/public.libraries.txt",
                      f"{self.guest}/art-root/etc/public.libraries.txt")

    def conditions(self):
        return self.shell(
            "date; dumpsys battery | sed -n '1,20p'; "
            "dumpsys thermalservice | grep -m 1 -i 'Thermal Status'; "
            "for p in /sys/devices/system/cpu/cpufreq/policy*; do "
            'printf "%s " "$p"; cat "$p/scaling_cur_freq"; done',
            check=False).splitlines()

    def shell(self, command, check=True):
        result = subprocess.run([*self.adb, "shell", command], capture_output=True, text=True)
        if check and result.returncode != 0:
            fail(f"adb shell: {command}: {result.stderr.strip()}")
        return result.stdout

    def push(self, source, target):
        subprocess.run([*self.adb, "push", str(source), target], check=True, capture_output=True)

    def digests(self, paths, check=True):
        """SHA-256 por caminho. Com check=False, arquivos ausentes ficam fora."""
        rows = self.shell("sha256sum " + " ".join(paths) + ("" if check else " 2>/dev/null"),
                          check=check).split()
        return dict(zip(rows[1::2], rows[0::2]))


def snapshot_files():
    files = {}
    for row in (SNAPSHOT / "manifest.txt").read_text().splitlines():
        fields = row.split()
        if fields[0] == "file" and fields[1].startswith(APEX + "/"):
            files[fields[1].removeprefix(APEX + "/")] = fields[2]
    return files


def stage_variant(device):
    """Publica a variante e confere cada arquivo pelo hash do snapshot.

    O runner executa o `dalvikvm64` original fora do snapshot. A cópia no
    emulador vem da APEX instalada e precisa ter o mesmo SHA-256.
    """
    files = {name: digest for name, digest in snapshot_files().items()
             if name.startswith(("lib64/", "javalib/"))}
    launcher = sha((ART / "upstream/dalvikvm64").read_bytes())
    device.shell(f"mkdir -p {VARIANT}/bin && cp {APEX}/bin/dalvikvm64 {VARIANT}/bin/")
    files["bin/dalvikvm64"] = launcher
    names = sorted(files)
    current = device.digests([f"{VARIANT}/{name}" for name in names], check=False)
    for name in names:
        if current.get(f"{VARIANT}/{name}") != files[name] and name != "bin/dalvikvm64":
            device.shell(f"mkdir -p {VARIANT}/{Path(name).parent}")
            device.push(SNAPSHOT / APEX[1:] / name, f"{VARIANT}/{name}")
    observed = device.digests([f"{VARIANT}/{name}" for name in names])
    if any(observed.get(f"{VARIANT}/{name}") != files[name] for name in names):
        fail("variante publicada no emulador diverge do snapshot")
    original = device.digests([f"{APEX}/bin/dalvikvm64", f"{APEX}/lib64/libart.so"])
    locked = (HERE / "art.lock").read_text()
    if any(f"{digest}  {path}" not in locked for path, digest in original.items()):
        fail("ART original do emulador fora de art.lock")
    return {"variante": {name: files[name] for name in ("bin/dalvikvm64", "lib64/libart.so")},
            "original": original}


def check_dex(device, cases):
    dex = {}
    for case in cases:
        guest = f"{device.guest}/m03-{case}.dex"
        if case == "throughput":
            build = ART / "throughput"
            build.mkdir(parents=True, exist_ok=True)
            source = ROOT / "tests/fixtures/dex-probe/art_high_heap/ArtThroughputProbe.java"
            sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
            with tempfile.TemporaryDirectory() as work:
                subprocess.run(["javac", "--release", "11", "-d", work, source], check=True)
                subprocess.run([sdk / "build-tools/36.1.0/d8", "--debug", "--min-api", "35",
                                "--output", build, *sorted(Path(work).glob("*.class"))], check=True)
            local = sha((build / "classes.dex").read_bytes())
            device.push(build / "classes.dex", guest)
        else:
            local = sha((SNAPSHOT / f"{GUEST[1:]}/m03-{case}.dex").read_bytes())
            if sha((ART / "reference" / f"{case}.dex").read_bytes()) != local:
                fail(f"DEX {case} diverge entre referência e snapshot")
            if device.physical:
                device.push(ART / "reference" / f"{case}.dex", guest)
        if device.digests([guest]).get(guest) != local:
            fail(f"DEX {case} diverge entre emulador e host")
        dex[case] = local
    return dex


def driver(*, recovery_fault=False, diagnostics=False):
    # Cargo also builds the CLI here. Without this feature, the run would leave
    # target/release/aether unable to open an installed app.
    features = ["recovery-fault" if recovery_fault else "keystore"]
    if diagnostics:
        features.append("runner-diagnostics")
    build = subprocess.check_output(
        ["cargo", "test", "--locked", "--no-default-features", "--release",
         "--features", ",".join(features), "--test", "differential",
         "--no-run", "--message-format=json"], cwd=ROOT, text=True)
    return next(row["executable"] for row in map(json.loads, build.splitlines())
                if row.get("executable") and row["target"]["name"] == "differential")


def run_aether(executable, case, trace):
    args = ["linux-launch", "dex-high-heap"]
    if not trace:
        args.append("--no-trace")
    result = subprocess.run(["/usr/bin/time", "-l", executable, *args, case],
                            cwd=ROOT, capture_output=True, text=True, timeout=120)
    stderr = result.stderr.splitlines()
    sample = {"status": result.returncode}
    times = next(line for line in reversed(stderr) if line.strip().endswith(" sys"))
    real, user, system = (float(v) for v in re.findall(r"([0-9.]+) (?:real|user|sys)", times))
    sample.update(parede_s=real, usuario_s=user, sistema_s=system)
    counters = {"maximum resident set size": "rss_max_kib", "peak memory footprint": "footprint_pico_kib",
                "instructions retired": "instrucoes", "cycles elapsed": "ciclos"}
    for line in stderr:
        for label, key in counters.items():
            if line.strip().endswith(label):
                value = int(line.split()[0])
                sample[key] = value // 1024 if key.endswith("_kib") else value
        if line.startswith("medição: execução do bootstrap ns "):
            sample["convidado_ms"] = int(line.rsplit(" ", 1)[1]) / 1e6
    sample["linhas_trace_runner"] = sum(line.startswith("linux: nr=") for line in stderr)
    if bool(sample["linhas_trace_runner"]) != trace:
        fail(f"aether {case}: trace observado diverge do perfil solicitado")
    if "convidado_ms" not in sample or "linux: exit_group=0" not in stderr:
        fail(f"aether {case}: medição ou diagnóstico de término ausente")
    return sample, result.stdout.splitlines(), stderr


def run_android(device, environment, case):
    variant = environment == "android-ss"
    base = VARIANT if variant else APEX
    bootclasspath = ":".join(f"{base}/javalib/{jar}.jar" for jar in JARS)
    bootclasspath += ":/apex/com.android.i18n/javalib/core-icu4j.jar"
    guest = device.guest
    env = f"ANDROID_ROOT={guest}/art-root"
    if variant:
        env += f" LD_LIBRARY_PATH={VARIANT}/lib64:/apex/com.android.i18n/lib64"
    collector = ["-Xgc:SS"] if variant else []
    common = [arg.replace(GUEST, guest) for arg in COMMON]
    argv = [f"{base}/bin/dalvikvm64", *collector, *common, f"-Xbootclasspath:{bootclasspath}",
            *HEAP, *LOGS, "-cp", f"{guest}/m03-{case}.dex", CASES[case]]
    if device.phase_clock:
        argv.insert(0, device.phase_clock)
    out, err = f"{guest}/bench.stdout", f"{guest}/bench.stderr"
    status = device.shell(f"cd {guest} && {env} /system/bin/time -v timeout -k 2 60 "
                          f"{shlex.join(argv)} > {out} 2> {err}; echo $?").strip()
    stdout = device.shell(f"cat {out}").splitlines()
    stderr = device.shell(f"cat {err}").splitlines()
    sample = {"status": int(status)}
    fields = {"Real time (s)": "parede_s", "User time (s)": "usuario_s",
              "System time (s)": "sistema_s", "Max RSS (KiB)": "rss_max_kib"}
    for line in stderr:
        label, _, value = line.partition(": ")
        if label in fields:
            sample[fields[label]] = float(value) if label.endswith("(s)") else int(value)
    return sample, stdout, stderr


def gc_metrics(stderr):
    """Resumo de DumpGCPerformanceOnShutdown e pausas das coletas explícitas."""
    text = "\n".join(stderr)
    metrics = {}
    for label, key in (("Total GC count", "gc_total"), ("Total blocking GC count", "gc_bloqueantes")):
        match = re.search(rf"{label}: (\d+)$", text, re.M)
        if match:
            metrics[key] = int(match[1])
    for label, key in (("Total GC time", "gc_tempo_ms"), ("Total mutator paused time", "gc_pausa_ms")):
        match = re.search(rf"{label}: ([0-9.]+[a-z]*)$", text, re.M)
        if match:
            metrics[key] = milliseconds(match[1])
    pauses = []
    for match in re.finditer(r"Explicit [a-z ]+ GC freed .* paused ([0-9.a-z,]+) total ([0-9.a-z]+)$",
                             text, re.M):
        pauses.append((sum(milliseconds(p) for p in match[1].split(",")), milliseconds(match[2])))
    if pauses:
        metrics["gc_explicitas"] = len(pauses)
        metrics["gc_explicita_pausa_ms"] = statistics.median(p for p, _ in pauses)
        metrics["gc_explicita_duracao_ms"] = statistics.median(t for _, t in pauses)
    return metrics


def memory(stdout):
    phases = {}
    for line in stdout:
        phase, _, value = line.partition("\t")
        if phase in ("before", "live", "after-gc"):
            key, amount = value.split(":", 1)
            phases.setdefault(phase, {})[key] = int(amount.split()[0])
    if phases.keys() != {"before", "live", "after-gc"}:
        fail("fases de memória incompletas")
    return {f"{phase}.{key}": value for phase, row in phases.items() for key, value in row.items()
            if key in ("VmRSS", "RssAnon", "Pss", "Private_Dirty", "JavaUsedBytes")}


THROUGHPUT_PHASES = ("arithmetic", "fields", "dispatch", "strings", "allocation", "synchronized")


def throughput(stdout, stderr):
    rows = {phase: [] for phase in THROUGHPUT_PHASES}
    (first_bytecode, start), = [list(map(int, line.split()[1:])) for line in stdout
                               if line.startswith("throughput-main ")]
    end, = [int(line.split()[1]) for line in stdout if line.startswith("throughput-end ")]
    for line in stdout:
        if line.startswith("throughput "):
            _, phase, round_, count, checksum, elapsed = line.split()
            rounds = rows[phase]
            if int(round_) != len(rounds) or int(count) != 100_000 or int(elapsed) <= 0:
                fail(f"amostra de throughput inválida: {line}")
            rounds.append({"checksum": int(checksum), "operacoes": int(count), "duracao_ns": int(elapsed)})
    if not first_bytecode <= start < end:
        fail("relógio do convidado retrocedeu entre os marcadores de fase")
    sample = {"fases": rows, "java_main_ms": (end - start) / 1e6,
              "java_class_setup_ms": (start - first_bytecode) / 1e6}
    markers = [line.split()[1:] for line in stderr if line.startswith("phase-clock ")]
    if markers:
        (launch, reaped), = [list(map(int, row)) for row in markers]
        if not launch <= first_bytecode <= start < end <= reaped:
            fail("marcadores de processo e ART fora da ordem monotônica")
        sample["startup_until_fixture_ms"] = (first_bytecode - launch) / 1e6
        sample["shutdown_after_fixture_ms"] = (reaped - end) / 1e6
    for phase, rounds in rows.items():
        if len(rounds) != 7 or len({row["checksum"] for row in rounds}) != 1:
            fail(f"fase incompleta ou não determinística: {phase}")
        sample[f"{phase}.ops_s"] = statistics.median(
            row["operacoes"] * 1e9 / row["duracao_ns"] for row in rounds)
    return sample


def measure(device, executable, environment, case, trace, raw):
    if environment == "aether":
        sample, stdout, stderr = run_aether(executable, case, trace)
    else:
        sample, stdout, stderr = run_android(device, environment, case)
    raw.with_suffix(".stdout").write_text("\n".join(stdout) + "\n")
    raw.with_suffix(".stderr").write_text("\n".join(stderr) + "\n")
    if sample["status"] != 0:
        fail(f"{environment} {case}: status {sample['status']}")
    collector = "CollectorTypeCMC" if environment == "android-cmc" else "CollectorTypeSS"
    if device.physical:
        collectors = {match[1] for line in stderr
                      if (match := re.search(r"Using (?:generational )?(CollectorType\w+) GC\.", line))}
        if len(collectors) != 1:
            fail(f"{environment} {case}: coletor ativo indeterminado")
        sample["coletor"] = collectors.pop()
    elif not any(line.endswith(f"Using {collector} GC.") for line in stderr):
        fail(f"{environment} {case}: coletor {collector} ausente")
    if case == "throughput":
        sample.update(throughput(stdout, stderr))
        if "convidado_ms" in sample:
            java_ms = sample["java_main_ms"] + sample["java_class_setup_ms"]
            sample["guest_outside_java_ms"] = sample["convidado_ms"] - java_ms
    elif case == "memory":
        sample.update(memory(stdout))
    else:
        expected = (ART / "reference" / f"{case}.stdout").read_text().splitlines()
        if [line for line in stdout if line.startswith("heap ")] != expected:
            fail(f"{environment} {case}: saída Java diverge da referência")
    sample.update(gc_metrics(stderr))
    if "gc_total" not in sample:
        fail(f"{environment} {case}: resumo de GC ausente no encerramento")
    return sample


def summarize(samples):
    rows = []
    groups = {}
    for sample in samples:
        groups.setdefault((sample["caso"], sample["ambiente"], sample["trace"]), []).append(sample)
    for (case, environment, trace), group in sorted(groups.items()):
        keys = sorted({key for sample in group for key, value in sample.items()
                       if isinstance(value, (int, float)) and key not in ("rodada", "status", "trace")})
        for key in keys:
            values = [sample[key] for sample in group if key in sample]
            rows.append({"caso": case, "ambiente": environment, "trace": trace, "metrica": key, "n": len(values),
                         "mediana": statistics.median(values), "min": min(values), "max": max(values)})
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--case", action="append", choices=sorted(CASES))
    parser.add_argument("--trace", choices=("both", "on", "off"), default="both",
                        help="modos de trace do Aether; ambos por padrão")
    parser.add_argument("--serial", help="mede exclusivamente o ART original do dispositivo ADB indicado")
    parser.add_argument("--phase-clock", type=Path, help="ELF auxiliar para datar o lançamento e a coleta do ART físico")
    parser.add_argument("--output", type=Path)
    options = parser.parse_args()
    if options.rounds < 1:
        parser.error("--rounds deve ser positivo")
    cases = options.case or [case for case in CASES if case != "throughput"]
    if not (SNAPSHOT / "manifest.txt").is_file():
        fail("snapshot ausente; execute art-high-heap-apex.py --run")
    if options.phase_clock and (not options.serial or cases != ["throughput"]):
        parser.error("--phase-clock requer --serial e --case throughput")
    device = Device(options.serial)
    if options.phase_clock:
        device.phase_clock = f"{device.guest}/phase-clock"
        device.push(options.phase_clock, device.phase_clock)
        expected = sha(options.phase_clock.read_bytes())
        if device.digests([device.phase_clock]).get(device.phase_clock) != expected:
            fail("ELF auxiliar divergiu após o envio")
        device.shell(f"chmod 700 {device.phase_clock}")
    if device.physical:
        binaries = {"original": device.digests([f"{APEX}/bin/dalvikvm64",
                                                 f"{APEX}/lib64/libart.so"])}
    else:
        binaries = stage_variant(device)
    dex = check_dex(device, cases)
    executable = None if device.physical else driver()
    output = options.output or (ART / "physical-bench" if device.physical else OUT)
    output.mkdir(parents=True, exist_ok=True)
    raw = output / "raw"
    raw.mkdir(exist_ok=True)
    host = {"macos": subprocess.check_output(["sw_vers", "-buildVersion"], text=True).strip(),
            "modelo": subprocess.check_output(["sysctl", "-n", "hw.model"], text=True).strip(),
            "android": device.shell("getprop ro.build.fingerprint").strip(),
            "vm_stat": subprocess.check_output(["vm_stat"], text=True).splitlines(),
            "rustc": subprocess.check_output(["rustc", "-V"], text=True).strip()}
    if device.physical:
        host["condicoes_inicio"] = device.conditions()
        (output / "conditions-start.txt").write_text("\n".join(host["condicoes_inicio"]) + "\n")
    samples = []
    checksums = {}
    with (output / "samples.jsonl").open("w") as stream:
        for round_ in range(options.rounds):
            for case in cases:
                # Alterna qual variante local abre a rodada; mantém o Android intercalado.
                order = VARIANTS if round_ % 2 == 0 else VARIANTS[2:] + VARIANTS[:2]
                if device.physical:
                    order = (("android-fisico", None),)
                for environment, trace in order:
                    if trace is not None and options.trace != "both" and trace != (options.trace == "on"):
                        continue
                    label = f"{round_:02d}-{case}-{environment}-trace-{trace}"
                    sample = {"rodada": round_, "caso": case, "ambiente": environment,
                              "trace": trace, **measure(device, executable, environment, case, trace, raw / label)}
                    if case == "throughput":
                        for phase, rows in sample["fases"].items():
                            checksum = rows[0]["checksum"]
                            if checksums.setdefault(phase, checksum) != checksum:
                                fail(f"checksum de {phase} diverge em {environment}")
                    samples.append(sample)
                    stream.write(json.dumps(sample) + "\n")
                    stream.flush()
            print(f"rodada {round_ + 1}/{options.rounds}", file=sys.stderr)
    if device.physical:
        host["condicoes_fim"] = device.conditions()
        (output / "conditions-end.txt").write_text("\n".join(host["condicoes_fim"]) + "\n")
    rows = summarize(samples)
    report = {"ambiente": host, "binarios": binaries, "dex": dex, "rodadas": options.rounds,
              "modo_trace": options.trace,
              "opcoes": [*COMMON, *HEAP, *LOGS], "resumo": rows}
    (output / "summary.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    with (output / "summary.tsv").open("w") as stream:
        stream.write("caso\tambiente\ttrace\tmetrica\tn\tmediana\tmin\tmax\n")
        for row in rows:
            stream.write("\t".join(str(row[k]) for k in ("caso", "ambiente", "trace", "metrica", "n",
                                                          "mediana", "min", "max")) + "\n")
    print(output / "summary.tsv")


if __name__ == "__main__":
    main()
