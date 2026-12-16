"""Render a complete static inventory from one immutable batch, no APK redistribution."""
import gzip
import json
import subprocess
import sys
import xml.etree.ElementTree as ET
from functools import lru_cache
from pathlib import Path

from compat_sources import APPS, FOSS, ROOT, checked, system


@lru_cache(maxsize=3)
def notices(offset):
    prefix = "/system" if offset == 3145728 else ""
    payload = subprocess.check_output(["/opt/homebrew/opt/e2fsprogs/sbin/debugfs",
                                       "-R", "cat " + prefix + "/etc/NOTICE.xml.gz",
                                       f"{verified()}?offset={offset}"], timeout=20)
    return ET.fromstring(gzip.decompress(payload))


verified = lru_cache(maxsize=1)(system)


def report(directory):
    rows = {r["name"]: r for r in map(json.loads, (directory / "results.jsonl").read_text().splitlines())}
    results = []
    for name in APPS + FOSS:
        if rows[name]["status"] == "BLOCKED":
            results.append(dict(name=name, inspected=False, reason=rows[name]["reason"]))
            continue
        checked(rows[name]["status"] == "APPROVED" and rows[name + "-admission"]["status"] == "BLOCKED",
                "unknown verdict, review required")
        data = json.loads((directory / name / "fixture.json").read_text())
        if name in APPS:
            tree = notices(data["offset"])
            data["notices"] = [item.attrib for item in tree.findall("file-name")
                               if item.text.endswith(data["source"])]
            ids = {item["contentId"] for item in data["notices"] if item.get("lib") == "Android"}
            if any("Apache License" in item.text and "Version 2.0" in item.text for item in
                   tree.findall("file-content") if item.get("contentId") in ids):
                data["license"] = "Apache-2.0 (Android), additional notices in partition etc/NOTICE.xml.gz"
        results.append(data)
    out = ROOT / "tasks/evidencias/118"
    out.mkdir(exist_ok=True)
    (out / "inventory.json").write_text(json.dumps(dict(batch=directory.name, packages=results),
                                                   ensure_ascii=False, indent=2) + "\n")
    with (out / "matrix.md").open("w") as stream:
        print("# Corpus Android 15 · AET-062, AET-070 e AET-118\n", file=stream)
        print(f"Lote `{directory.name}`. [Inventário, certificados, permissões e dependências](inventory.json). "
              "A coluna Activity conta entradas launchable-activity de aapt2. Zero exige verificar aliases ou intents. "
              "O PackageManager hospedado ainda não resolveu essas Activities. O perfil indica a partição de origem, sem conceder privilégios.\n", file=stream)
        print("| Aplicativo | Origem | Versão | SDK mín./alvo | DEX | Activity | Bloqueio |", file=stream)
        print("|---|---|---|---|---|---|---|", file=stream)
        for data in results:
            name = data["name"]
            if not data["inspected"]:
                print(f"| {name} | AOSP | — | — | — | — | ausente da imagem |", file=stream)
                continue
            source = "F-Droid" if name in FOSS else "AOSP priv-app" if data["privileged"] else "AOSP app"
            cause = "limite de 16 MiB" if "16 MiB" in data["reason"] else "fora do perfil próprio"
            print(f'| {name} | {source} | {data["version"]} | {"/".join(data["minSdk"]+data["targetSdk"])} | '
                  f'{len(data["dex"])} | {len(data["activity"])} | {cause} |', file=stream)
        print("\nCada linha ficou bloqueada antes da instalação. Abertura, quadro, entrada, resposta funcional, "
              "persistência, fechamento e reabertura não foram exercitados. Nenhuma conclusão de compatibilidade parcial ou integral. "
              "A assinatura verificada pelo SDK não substitui a autorização do Aether.", file=stream)


if __name__ == "__main__":
    report(Path(sys.argv[1]))
