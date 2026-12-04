#!/usr/bin/env python3
"""Mede o registrador nos dois kernels e compara cada estratégia do TLS adaptado
com o oráculo Android (AET-014, AET-090).

Uso: thread_pointer.py [--variantes] [--rodadas N]

--variantes compila o driver com a feature `tls-variants` e inclui as variantes
experimentais A, B e C e a medição isolada dos componentes da ponte. O relatório
fica em target/differential/thread-pointer[-variantes].json.
"""
import argparse
import hashlib
import json
import os
import re
from statistics import median, quantiles
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[3]
reference = root / "tests/differential/reference.sh"
fixture = root / "tests/fixtures/thread-pointer"
# Medianas por acesso da AET-014 (ponte de 688 bytes), em ns.
BASELINE_AET014 = {"independente": 14.27, "leitura_escrita": 28.14}


def run(*args, timeout=45):
    return subprocess.check_output(args, cwd=root, text=True, timeout=timeout).strip()


def read_window(output):
    window, *rows = output.splitlines()
    if not window.startswith("window=") or len(rows) != 2:
        raise ValueError("formato inesperado nas observações das threads")
    code = bytes.fromhex(window.removeprefix("window="))
    if not code or len(code) % 4:
        raise ValueError("janela ARM64 inválida")
    values = [dict((k, int(v)) for k, v in (s.split("=") for s in row.split())) for row in rows]
    for idx, row in enumerate(values):
        expected = (41, 73)[idx]
        if (row["thread"], row["value"], row["initial_value"], row["immediate"],
            row["callback"], row["destructor"]) != (idx, expected, expected, 1, 1, 1):
            raise ValueError(f"falha na leitura, callback ou ciclo de vida: {row}")
        if row["resumed"] not in (0, 1) or row["resumed_value"] != expected * row["resumed"]:
            raise ValueError(f"leitura após retomada inconsistente: {row}")
    return hashlib.sha256(code).hexdigest(), values


def summary(values):
    q1, _, q3 = quantiles(values, n=4) if len(values) > 1 else (values[0],) * 3
    return {"mediana": median(values), "min": min(values), "max": max(values),
            "iqr": q3 - q1, "n": len(values)}


def parse_trace(trace):
    """Separa a fase de correção por estratégia e as amostras brutas."""
    windows, samples, current = {}, [], None
    for line in trace.splitlines():
        if line.startswith("estrategia="):
            fields = dict(s.split("=") for s in line.split())
            current = fields["estrategia"]
            windows[current] = []
        elif line.startswith(("window=", "thread=")):
            windows[current].append(line)
        elif line.startswith("amostra "):
            samples.append({k: (int(v) if v.isdigit() else v)
                            for k, v in (s.split("=") for s in line.split()[1:])})
    return {k: "\n".join(v) for k, v in windows.items()}, samples


def analyse(samples):
    """Ns por acesso por estratégia e cenário, sem a rodada de aquecimento."""
    per = {}
    for s in samples:
        if s["rodada"] == 0:
            continue
        key = (s["estrategia"], s["cenario"])
        n = s["iteracoes"]
        row = per.setdefault(key, {"original": [], "adaptado": [], "extra": {}})
        row["adaptado"].append(s["adaptado_ns"] / n)
        if "original_ns" in s:
            row["original"].append(s["original_ns"] / n)
        for k in ("sitios", "bytes_auxiliares"):
            if k in s:
                row["extra"][k] = s[k]
        for k in ("divergencias_original", "divergencias_adaptado"):
            if k in s:
                row["extra"][k] = row["extra"].get(k, 0) + s[k]
    report = {}
    for (strategy, scenario), row in sorted(per.items()):
        entry = {"adaptado": summary(row["adaptado"]), **row["extra"]}
        if row["original"]:
            entry["original"] = summary(row["original"])
            entry["sobrecusto"] = summary([a - o for a, o in zip(row["adaptado"], row["original"])])
        report.setdefault(strategy, {})[scenario] = entry
    bridge = report.get("ponte", {})
    for strategy, scenarios in report.items():
        for scenario, entry in scenarios.items():
            reference_ns = bridge.get(scenario, {}).get("adaptado", {}).get("mediana")
            if reference_ns and strategy != "ponte":
                entry["ganho_sobre_ponte_pct"] = 100 * (1 - entry["adaptado"]["mediana"] / reference_ns)
            if scenario in BASELINE_AET014:
                entry["ganho_sobre_aet014_pct"] = 100 * (
                    1 - entry["adaptado"]["mediana"] / BASELINE_AET014[scenario])
    return report


def real_load(driver):
    """Carga do linker no caminho real de processo (estratégia de produção)."""
    load = []
    for i in range(8):
        pair = {}
        for mode in (("original-prefix", "process") if i % 2 == 0 else ("process", "original-prefix")):
            obs = subprocess.run([driver, mode, root / "tests/fixtures/process-entry/build/bionic-entry",
                                  "1", "AETHER_PROBE=5"], cwd=root, capture_output=True, text=True,
                                 timeout=10)
            if obs.returncode != 3:
                raise ValueError(f"carga do linker falhou: {obs.stderr}")
            pair[mode] = int(re.search(r"medição: carga do intérprete ns (\d+)", obs.stdout)[1])
        if i:
            load.append([pair["original-prefix"], pair["process"]])
    return load


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--variantes", action="store_true")
    parser.add_argument("--rodadas", type=int, default=8)
    args = parser.parse_args()

    run(reference, "check")
    serial = run(reference, "serial")
    sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
    adb = [sdk / "platform-tools/adb", "-s", serial]
    run(fixture / "build.sh")
    guest = fixture / "build/android"
    remote = "/data/local/tmp/aether-diff/tls-reference"
    run(*adb, "shell", "mkdir -p /data/local/tmp/aether-diff")
    run(*adb, "push", guest, remote)
    digest = hashlib.sha256(guest.read_bytes()).hexdigest()
    if run(*adb, "shell", "sha256sum", remote).split()[0] != digest:
        raise ValueError("identidade do runner Android diferente")
    run(*adb, "shell", "chmod", "755", remote)
    left_hash, mac = read_window(run(fixture / "build/mac"))
    right_hash, android = read_window(run(*adb, "shell", "timeout", "20", remote))
    if left_hash != right_hash:
        raise ValueError("código ARM64 das duas janelas difere")
    result = {"macos_build": run("sw_vers", "-buildVersion"), "android_fingerprint":
              run(*adb, "shell", "getprop", "ro.build.fingerprint"), "window_sha256": left_hash,
              "android_elf_sha256": digest, "macos": mac, "android": android,
              "tls_equivalente": mac == android}

    features = ["--features", "tls-variants"] if args.variantes else []
    built = run("cargo", "test", "--release", "--locked", *features, "--test", "differential",
                "--no-run", "--message-format=json", timeout=600)
    driver = next(v["executable"] for v in map(json.loads, built.splitlines())
                  if v.get("executable") and v["target"]["name"] == "differential")
    trace = run(driver, "tls-window", "--rodadas", str(args.rodadas), timeout=900)
    windows, samples = parse_trace(trace)
    expected = {"ponte", "tlv"} | ({"pthread-completa", "pthread-verificada", "tsd-direto"}
                                   if args.variantes else set())
    if set(windows) != expected:
        raise ValueError(f"estratégias medidas: {sorted(windows)}")
    result["aether"] = {}
    for strategy, observed in windows.items():
        identity, adapted = read_window(observed)
        if identity != left_hash or adapted != android:
            raise ValueError(f"{strategy}: resultado do TLS adaptado diferente do Android")
        result["aether"][strategy] = adapted
    result["tls_adaptado_equivalente"] = True
    scenarios = {"janela", "controle", "independente", "leitura_escrita", "dependente",
                 "concorrente", "carga"}
    rounds = {(s["estrategia"], s["cenario"]) for s in samples if s["estrategia"] != "componente"}
    if rounds != {(e, c) for e in expected for c in scenarios}:
        raise ValueError("amostras incompletas")
    if any(s.get("divergencias_adaptado", 0) for s in samples):
        raise ValueError("divergência na janela adaptada")
    load = real_load(driver)
    result["bench"] = {
        "perfil": "release", "rodadas": args.rodadas, "unidade": "ns por acesso",
        "estrategia_producao": "tlv", "amostras": samples, "resumo": analyse(samples),
        "carga_linker_processo": {"colunas": ["original", "adaptado"], "amostras": load,
                                  "medianas": list(map(median, zip(*load)))},
    }
    name = "thread-pointer-variantes.json" if args.variantes else "thread-pointer.json"
    dest = root / "target/differential" / name
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(json.dumps(result, indent=2) + "\n")
    for strategy, scenarios in result["bench"]["resumo"].items():
        print(strategy, {k: round(v["adaptado"]["mediana"], 3) for k, v in scenarios.items()})
    print(f"relatório: {dest}")
    if [r["resumed"] for r in android] != [1, 1] or [r["resumed"] for r in mac] != [0, 0]:
        raise SystemExit("o comportamento mudou; revisar a classificação do contrato")


if __name__ == "__main__":
    main()
