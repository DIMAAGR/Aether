#!/usr/bin/env python3
"""Mede CPU, memória e GC do ART de heap alto no Aether e no Android de referência.

Ambientes, com os mesmos DEX e opções de runtime:

aether       variante da APEX auditada no Mac, SemiSpace, loader padrão do runner.
android-ss   mesma variante, byte a byte, no emulador de referência, SemiSpace.
android-cmc  ART original pinado no emulador, CMC, que é o único coletor que ele aceita.

Pré-requisitos: `art-high-heap-apex.py --run` preparou o snapshot e
`art-reference.sh references|barriers|memory` publicou os DEX no emulador.
As rodadas alternam ambientes e casos. Amostras brutas e resumo ficam em
target/differential/art/high-heap-bench.
"""

import argparse
import hashlib
import json
import os
import re
import statistics
import subprocess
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
         "memory": "ArtMemoryProbe"}
ENVIRONMENTS = ("aether", "android-ss", "android-cmc")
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
    def __init__(self):
        serial = subprocess.check_output([HERE / "reference.sh", "serial"], text=True).strip()
        sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
        self.adb = [str(sdk / "platform-tools/adb"), "-s", serial]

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


def check_dex(device):
    paths = [f"{GUEST}/m03-{case}.dex" for case in CASES]
    observed = device.digests(paths)
    for case in CASES:
        digest = sha((ART / "reference" / f"{case}.dex").read_bytes())
        local = sha((SNAPSHOT / f"{GUEST[1:]}/m03-{case}.dex").read_bytes())
        if not observed.get(f"{GUEST}/m03-{case}.dex") == digest == local:
            fail(f"DEX {case} diverge entre emulador, referência e snapshot")
    return {case: observed[f"{GUEST}/m03-{case}.dex"] for case in CASES}


def driver():
    build = subprocess.check_output(
        ["cargo", "test", "--locked", "--no-default-features", "--release",
         "--test", "differential", "--no-run", "--message-format=json"], cwd=ROOT, text=True)
    return next(row["executable"] for row in map(json.loads, build.splitlines())
                if row.get("executable") and row["target"]["name"] == "differential")


def run_aether(executable, case):
    result = subprocess.run(["/usr/bin/time", "-l", executable, "linux-launch", "dex-high-heap", case],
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
    sample["linhas_trace_runner"] = sum(line.startswith("linux: ") for line in stderr)
    return sample, result.stdout.splitlines(), stderr


def run_android(device, environment, case):
    variant = environment == "android-ss"
    base = VARIANT if variant else APEX
    bootclasspath = ":".join(f"{base}/javalib/{jar}.jar" for jar in JARS)
    bootclasspath += ":/apex/com.android.i18n/javalib/core-icu4j.jar"
    env = f"ANDROID_ROOT={GUEST}/art-root"
    if variant:
        env += f" LD_LIBRARY_PATH={VARIANT}/lib64:/apex/com.android.i18n/lib64"
    collector = ["-Xgc:SS"] if variant else []
    argv = [f"{base}/bin/dalvikvm64", *collector, *COMMON, f"-Xbootclasspath:{bootclasspath}",
            *HEAP, *LOGS, "-cp", f"{GUEST}/m03-{case}.dex", CASES[case]]
    out, err = f"{GUEST}/bench.stdout", f"{GUEST}/bench.stderr"
    status = device.shell(f"cd {GUEST} && {env} /system/bin/time -v timeout -k 2 60 "
                          f"{' '.join(argv)} > {out} 2> {err}; echo $?").strip()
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


def measure(device, executable, environment, case):
    if environment == "aether":
        sample, stdout, stderr = run_aether(executable, case)
    else:
        sample, stdout, stderr = run_android(device, environment, case)
    if sample["status"] != 0:
        fail(f"{environment} {case}: status {sample['status']}")
    collector = "CollectorTypeCMC" if environment == "android-cmc" else "CollectorTypeSS"
    if not any(line.endswith(f"Using {collector} GC.") for line in stderr):
        fail(f"{environment} {case}: coletor {collector} ausente")
    if case == "memory":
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
        groups.setdefault((sample["caso"], sample["ambiente"]), []).append(sample)
    for (case, environment), group in sorted(groups.items()):
        keys = sorted({key for sample in group for key, value in sample.items()
                       if isinstance(value, (int, float)) and key not in ("rodada", "status")})
        for key in keys:
            values = [sample[key] for sample in group if key in sample]
            rows.append({"caso": case, "ambiente": environment, "metrica": key, "n": len(values),
                         "mediana": statistics.median(values), "min": min(values), "max": max(values)})
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--case", action="append", choices=sorted(CASES))
    options = parser.parse_args()
    cases = options.case or list(CASES)
    if not (SNAPSHOT / "manifest.txt").is_file():
        fail("snapshot ausente; execute art-high-heap-apex.py --run")
    device = Device()
    binaries = stage_variant(device)
    dex = check_dex(device)
    executable = driver()
    OUT.mkdir(parents=True, exist_ok=True)
    host = {"macos": subprocess.check_output(["sw_vers", "-buildVersion"], text=True).strip(),
            "modelo": subprocess.check_output(["sysctl", "-n", "hw.model"], text=True).strip(),
            "android": device.shell("getprop ro.build.fingerprint").strip()}
    samples = []
    with (OUT / "samples.jsonl").open("w") as stream:
        for round_ in range(options.rounds):
            for case in cases:
                for environment in ENVIRONMENTS:
                    sample = {"rodada": round_, "caso": case, "ambiente": environment,
                              **measure(device, executable, environment, case)}
                    samples.append(sample)
                    stream.write(json.dumps(sample) + "\n")
                    stream.flush()
            print(f"rodada {round_ + 1}/{options.rounds}", file=sys.stderr)
    rows = summarize(samples)
    report = {"ambiente": host, "binarios": binaries, "dex": dex, "rodadas": options.rounds,
              "opcoes": [*COMMON, *HEAP, *LOGS], "resumo": rows}
    (OUT / "summary.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    with (OUT / "summary.tsv").open("w") as stream:
        stream.write("caso\tambiente\tmetrica\tn\tmediana\tmin\tmax\n")
        for row in rows:
            stream.write("\t".join(str(row[k]) for k in ("caso", "ambiente", "metrica", "n",
                                                          "mediana", "min", "max")) + "\n")
    print(OUT / "summary.tsv")


if __name__ == "__main__":
    main()
