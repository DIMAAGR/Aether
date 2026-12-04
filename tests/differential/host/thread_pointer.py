#!/usr/bin/env python3
"""Mede o registrador nos dois kernels. Compara também o backend Aether com o oráculo Android."""
import hashlib
import json
import os
import re
from statistics import median
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[3]
reference = root / "tests/differential/reference.sh"
fixture = root / "tests/fixtures/thread-pointer"


def run(*args):
    return subprocess.check_output(args, cwd=root, text=True, timeout=45).strip()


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


def main():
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
    built = run("cargo", "test", "--release", "--locked", "--test", "differential",
                "--no-run", "--message-format=json")
    driver = next(v["executable"] for v in map(json.loads, built.splitlines())
                  if v.get("executable") and v["target"]["name"] == "differential")
    trace = run(driver, "tls-window").splitlines()
    identity, adapted = read_window("\n".join(l for l in trace if l.startswith(("window=", "thread="))))
    if identity != left_hash or adapted != android:
        raise ValueError("resultado do TLS adaptado diferente do Android")
    result["aether"] = adapted
    result["tls_adaptado_equivalente"] = True
    samples = {}
    for line in trace:
        if line.startswith(("batch=", "hot=")):
            fields = dict(s.split("=") for s in line.split())
            key = "janela" if "batch" in fields else ["controle","leitura","leitura_escrita"][int(fields["mode"])]
            size = int(fields.get("batch", fields.get("hot")))
            samples.setdefault(key, []).append([int(fields[k])/size for k in ("original_ns","adapted_ns")])
    if len(samples) != 4 or any(len(v) != 7 for v in samples.values()):
        raise ValueError("amostras incompletas")
    load = []
    for i in range(8):
        pair = {}
        for mode in (("original-prefix","process") if i%2==0 else ("process","original-prefix")):
            obs = subprocess.run([driver,mode,root / "tests/fixtures/process-entry/build/bionic-entry",
                                  "1","AETHER_PROBE=5"], cwd=root, capture_output=True,text=True,timeout=10)
            if obs.returncode != 3:
                raise ValueError(f"carga do linker falhou: {obs.stderr}")
            pair[mode] = int(re.search(r"medição: carga do intérprete ns (\d+)",obs.stdout)[1])
        if i:
            load.append([pair["original-prefix"],pair["process"]])
    result["bench_ns"] = {"colunas":["original","adaptado"],"perfil":"release",
                          "carga_linker":load,"por_iteracao":samples,
                          "medianas":{k:list(map(median,zip(*v))) for k,v in {**samples,"carga_linker":load}.items()}}
    dest = root / "target/differential/thread-pointer.json"
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(json.dumps(result, indent=2) + "\n")
    print(result)
    if [r["resumed"] for r in android] != [1, 1] or [r["resumed"] for r in mac] != [0, 0]:
        raise SystemExit("o comportamento mudou; revisar a classificação do contrato")


if __name__ == "__main__":
    main()
