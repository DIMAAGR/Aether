#!/bin/sh
# Confere a fronteira real AET-023 com os dois controles do DEX original.
set -eu
cd "$(dirname "$0")/../.."

tests/differential/art-reference.sh
python3 tests/differential/art-assets.py
driver=$(cargo test --locked --release --test differential --no-run --message-format=json |
python3 -c 'import json, sys
rows = list(map(json.loads, sys.stdin))
if not rows[-1].get("success"):
    sys.exit("build do driver incompleto")
print(next(row["executable"] for row in rows if row.get("executable") and row["target"]["name"] == "differential"))')

python3 - "$driver" <<'PY'
import json
from pathlib import Path
import re
import subprocess
import sys

base = Path("target/differential/art")
reference = base / "reference"
lock = dict((path, digest) for digest, path in
            (line.split() for line in Path("tests/differential/art.lock").read_text().splitlines()))
launcher = "/apex/com.android.art/bin/dalvikvm64"
results = {}
for variant in ("return", "throw"):
    arguments = [] if variant == "return" else [variant]
    result = subprocess.run([sys.argv[1], "linux-launch", "dex", *arguments],
                            capture_output=True, timeout=90, text=True)
    (base / f"macos-{variant}.stdout").write_text(result.stdout)
    (base / f"macos-{variant}.stderr").write_text(result.stderr)
    observed = re.findall(
        r"^ART_LOW4G pedido=(0x[0-9a-f]+) tamanho=(0x[0-9a-f]+) "
        r"efetivo=(0x[0-9a-f]+) liberado=sim$", result.stderr, re.MULTILINE
    )
    if len(observed) != 1 or result.returncode != 3:
        sys.exit(f"{variant}: fronteira ART ausente (status {result.returncode})")
    address, size, actual = (int(value, 16) for value in observed[0])
    if not (0 < address < (1 << 32) <= actual and size == 64 * 1024 * 1024):
        sys.exit(f"{variant}: intervalo fora do oráculo")
    if (f"sha256: {lock[launcher]}" not in result.stdout.splitlines()
            or "Using CollectorTypeCC GC." not in result.stderr
            or "Attempting to fall back to imageless running." not in result.stderr
            or any(line.startswith("dex:") for line in result.stdout.splitlines())):
        sys.exit(f"{variant}: identidade do launcher ou evidência de heap inválida")
    android = {
        "status": int((reference / f"{variant}.status").read_text()),
        "stdout": (reference / f"{variant}.stdout").read_text().splitlines(),
    }
    android_stderr = (reference / f"{variant}.stderr").read_text().splitlines()
    if not any("Using CollectorTypeCMC GC." in line for line in android_stderr):
        sys.exit(f"{variant}: coletor da referência não observado")
    android["coletor"] = "CMC"
    if variant == "throw":
        android["excecao"] = next(
            line for line in android_stderr if "java.lang.IllegalStateException" in line
        )
    results[variant] = {
        "android": android,
        "macos": {
            "status": result.returncode,
            "coletor": "CC",
            "imagem_de_boot": "fallback sem imagem",
            "pedido_heap": hex(address),
            "tamanho": size,
            "endereco_efetivo": ">= 4 GiB",
            "mapeamento_alternativo_liberado": True,
            "dex_executado": False,
        },
        "classificacao": "bloqueada pelo limite de endereço do host",
    }

output = {
    "launcher_sha256": lock[launcher],
    "libart_sha256": lock["/apex/com.android.art/lib64/libart.so"],
    "dex_sha256": lock["/data/local/tmp/aether-diff/m03-probe.dex"],
    "casos": results,
}
path = base / "macos-fronteira.json"
path.write_text(json.dumps(output, ensure_ascii=False, indent=2) + "\n")
print(path)
PY
