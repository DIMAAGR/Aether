#!/usr/bin/env python3
"""Audita o export AET-023 e prepara um snapshot separado para o loader padrão."""

import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
ART = ROOT / "target/differential/art"
OUT = ART / "high-heap-apex"
PREFIX = "/apex/com.android.art/"
PAGE = 16 * 1024
# Exports admitidos, pelo SHA-256 da APEX. O sítio x18 de libart.so é o
# único do payload e acompanha o binário auditado.
EXPORTS = {
    # Patches 0001 a 0003, receita colab_export.
    "b86ebeae634d9c193df828a30371a4c41d1b86f815bc12f829c5c80aabc18943": {
        "arquivos": {
            "com.android.art.apex": "b86ebeae634d9c193df828a30371a4c41d1b86f815bc12f829c5c80aabc18943",
            "manifest.resolved.xml": "b56284d6527c9091d4489e932f8d2cbfe91954baf56caa0d0754ff07e9246fa6",
            "selection.xml": "abfe5aeed2d09776b76b3ddff3034c99cd66a23de0212c35e75ea59e8bb42a44",
            "elf-audit.tar.gz": "83b1b9dfdf195ef6a9d3f6aae26b43dd7227edd1a71a2ae9d89f92b4a91e2042",
        },
        "x18_libart": [["7f2684", "a9094c12"]],
    },
    # Patches 0001 a 0004, receita colab/ com perfil export, identidade 04bbade5….
    "d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d": {
        "arquivos": {
            "com.android.art.apex": "d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d",
            "manifest.resolved.xml": "b56284d6527c9091d4489e932f8d2cbfe91954baf56caa0d0754ff07e9246fa6",
            "selection.xml": "abfe5aeed2d09776b76b3ddff3034c99cd66a23de0212c35e75ea59e8bb42a44",
            "elf-audit.tar.gz": "679035e34491e9e3c848ac9b4c12a93f8c8ffda4b2dee3ce178f0b5ed3a9675b",
        },
        "x18_libart": [["7f2784", "a9094c12"]],
    },
}
NAMES = ["com.android.art.apex", "manifest.resolved.xml", "selection.xml", "elf-audit.tar.gz"]
HEAP_CASES = ("references", "barriers", "memory")
MIB = 1 << 20
PINS = {
    "art": "bebbc3cc49f2d9d5420197df0a336fbc3fcbea40",
    "libcore": "a996d969fdd17c6707b84544e5d1c35e0c25b5cb",
    "bionic": "361ba86734fb2821a6adcfdf775db8abd04e0de0",
    "prebuilts/runtime": "8aeb37cca394ce39c1311744c60960cbd466aa77",
}
RECIPE = ROOT / "tests/fixtures/dex-probe/art_high_heap"
PROFILE = b"High heap requires the image-free C++ interpreter profile"
RX_TABLE = ROOT / "src/subsystems/linux/arch/aarch64_darwin/art-images.tsv"


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def checksums(data):
    return {path: digest for digest, path in
            (row.split(maxsplit=1) for row in data.decode().splitlines())}


def read_export(path):
    with zipfile.ZipFile(path) as z:
        require(sorted(z.namelist()) == sorted([*NAMES, "sha256.txt"]), "export inesperado")
        data = {name: z.read(name) for name in NAMES}
        listed = checksums(z.read("sha256.txt"))
    export = EXPORTS.get(listed.get("com.android.art.apex"))
    require(export is not None, "APEX fora dos exports admitidos")
    require(listed == export["arquivos"], "manifesto de hashes divergente")
    for name, digest in export["arquivos"].items():
        require(sha(data[name]) == digest, f"SHA-256 divergente: {name}")
    projects = {p.get("path"): p.get("revision")
                for p in ET.fromstring(data["manifest.resolved.xml"]).findall("project")}
    require(all(projects.get(p) == r for p, r in PINS.items()), "revisões AOSP divergentes")
    for row in (RECIPE / "sources.lock").read_text().splitlines():
        if row.startswith("#"):
            continue
        _, project, revision, _ = row.split()
        require(projects.get(project) == revision, f"pin de fonte divergente: {project}")
    return export, data, len(projects)


def inspect_elf(readelf, objdump, binary, local_path, colab):
    result = subprocess.check_output([readelf, "-hlWdVr", "-n", "-S", "--dyn-syms", binary], text=True)
    key_lines = r"^\s*(?:Class:|Machine:|LOAD\s|GNU_RELRO\s|INTERP\s|TLS\s|.*\(NEEDED\))"
    def headers(value):
        return [line.split() for line in value.splitlines() if re.match(key_lines, line)]
    require(headers(result) == headers(colab), f"ELF divergente do relatório Colab: {local_path}")
    if "AArch64" not in result:
        return {"classe": "ARM32"}
    require(re.search(r"Class:\s+ELF64", result), f"classe ARM64 inesperada: {local_path}")
    segments = [line.split() for line in result.splitlines() if line.lstrip().startswith("LOAD ")]
    require(segments, f"PT_LOAD ausente: {local_path}")
    for _, offset, address, _, _, _, *flags, align in segments:
        require(int(align, 16) >= PAGE and not (int(offset, 16) - int(address, 16)) % PAGE,
                f"PT_LOAD incompatível com 16 KiB: {local_path}")
        require(not ("W" in flags and "E" in flags), f"PT_LOAD W+X: {local_path}")
    rx = [line for line in segments if "E" in line[6:-1]]
    relro = next((line.split() for line in result.splitlines()
                  if line.lstrip().startswith("GNU_RELRO ")), None)
    data = {
        "classe": "ARM64",
        "alinhamentos": sorted({s[-1] for s in segments}),
        "pt_tls": any(line.lstrip().startswith("TLS ") for line in result.splitlines()),
        "relocacoes": sorted(set(re.findall(r"\bR_AARCH64_[A-Z0-9_]+\b", result))),
        "needed": re.findall(r"\(NEEDED\).*?\[(.*?)\]", result),
        "versoes": {provider: re.findall(r"Name: (\S+)", records)
                    for provider, records in re.findall(
                        r"File: (\S+)\s+Cnt: \d+\n((?:[^\n]*Name: [^\n]*\n)*)", result)},
    }
    if len(rx) == 1 and relro:
        start, size = int(relro[1], 16), int(relro[5], 16)
        data["janela"] = [int(rx[0][1], 16), int(rx[0][4], 16),
                          start // PAGE * PAGE, (start + size + PAGE - 1) // PAGE * PAGE]
    if local_path.startswith("lib64/"):
        # Conta somente a parte de instruções, depois do endereço e da palavra hexadecimal.
        code = subprocess.check_output([objdump, "-d", binary], text=True)
        sites = [(addr, word, insn) for addr, word, insn in
                 re.findall(r"(?m)^\s*([0-9a-f]+):\s+([0-9a-f]{8})\s+([^\n]+)", code)
                 if re.search(r"\b(?:[xw]18|svc|tpidr(?:ro)?_el0)\b", insn, re.I)]
        data["x18"] = [[addr, word] for addr, word, insn in sites
                       if re.search(r"\b[xw]18\b", insn, re.I)]
        data["svc"] = sum(bool(re.search(r"\bsvc\b", insn, re.I)) for _, _, insn in sites)
        data["tls"] = sum(bool(re.search(r"\btpidr(?:ro)?_el0\b", insn, re.I))
                          for _, _, insn in sites)
    return data


def prepare(payload, hashes, elf, libart_x18):
    layouts = {row.split()[0]: [int(x, 16) for x in row.split()[1:5]]
               for row in RX_TABLE.read_text().splitlines() if not row.startswith("#")}
    changes = {}
    with tempfile.TemporaryDirectory(dir=OUT) as work:
        snapshot = Path(work) / "files"
        shutil.copytree(ART / "files", snapshot)
        manifest = snapshot / "manifest.txt"
        rows = []
        for row in manifest.read_text().splitlines():
            fields = row.split()
            if fields[0] == "file" and fields[1].startswith(PREFIX):
                name = fields[1].removeprefix(PREFIX)
                variant = hashes[f"./{name}"]
                if variant != fields[2]:
                    if name.startswith("lib64/"):
                        evidence = elf[name]
                        require(evidence["janela"] == layouts.get(variant), f"janela RX/RELRO: {name}")
                        expected_x18 = libart_x18 if name == "lib64/libart.so" else []
                        require(evidence["x18"] == expected_x18 and not evidence["svc"],
                                f"sítios ARM64 inesperados: {name}")
                    changes[name] = {"referencia": fields[2], "variante": variant}
                    fields[2] = variant
                    shutil.copyfile(payload / name, snapshot / fields[1][1:])
            rows.append(" ".join(fields))
        for case in HEAP_CASES:
            source = ART / "reference" / f"{case}.dex"
            dex = f"/data/local/tmp/aether-diff/m03-{case}.dex"
            digest = sha(source.read_bytes())
            report = checksums((ART / "reference" / f"{case}.sha256").read_bytes())
            require(report.get(dex) == digest, f"DEX divergente do executado no Android: {case}")
            shutil.copyfile(source, snapshot / dex[1:])
            rows.append(f"file {dex} {digest}")
        paths = {row.split()[1] for row in rows if row.startswith(("file ", "alias "))}
        providers = {Path(path).name for path in paths}
        for name, details in elf.items():
            if name == "bin/dalvikvm64" or PREFIX + name in paths:
                missing = set(details["needed"]) - providers
                require(not missing, f"DT_NEEDED sem candidato no snapshot: {name}: {sorted(missing)}")
        manifest.write_text("\n".join(rows) + "\n")
        destination = OUT / "files"
        if destination.exists():
            shutil.rmtree(destination)
        snapshot.rename(destination)
    return changes


def attempt():
    build = subprocess.check_output(
        ["cargo", "test", "--locked", "--no-default-features", "--release",
         "--test", "differential", "--no-run", "--message-format=json"], cwd=ROOT, text=True)
    driver = next(row["executable"] for row in map(json.loads, build.splitlines())
                  if row.get("executable") and row["target"]["name"] == "differential")
    cases = {}
    for case in ("return", "throw", *HEAP_CASES, *(f"{c}-verify" for c in HEAP_CASES)):
        cmd = [driver, "linux-launch", "dex-high-heap"]
        if case != "return":
            cmd.extend(case.split("-"))
        result = subprocess.run(cmd, cwd=ROOT, capture_output=True, timeout=90)
        for stream in ("stdout", "stderr"):
            (OUT / f"aether-{case}.{stream}").write_bytes(getattr(result, stream))
        (OUT / f"aether-{case}.status").write_text(f"{result.returncode}\n")
        cases[case] = result.returncode
    (OUT / "status.json").write_text(json.dumps(cases, indent=2) + "\n")
    print(json.dumps(cases))


def compare_dex_probe():
    reference = ART / "reference"
    return_lines = {"dex: 42", "exception: NumberFormatException"}
    fault = "java.lang.IllegalStateException: aether-dex-probe"
    for case in ("return", "throw"):
        expected = (reference / f"{case}.status").read_text().strip()
        status = (OUT / f"aether-{case}.status").read_text().strip()
        stdout = (OUT / f"aether-{case}.stdout").read_text().splitlines()
        stderr = (OUT / f"aether-{case}.stderr").read_text().splitlines()
        require(status == expected and f"linux: exit_group={status}" in stderr,
                f"{case}: saída do convidado diverge do Android: {status} / {expected}")
        observed_stdout = [line for line in stdout if line.startswith(("dex:", "exception:"))]
        require(observed_stdout == (reference / f"{case}.stdout").read_text().splitlines(),
                f"{case}: saída Java diverge do Android")
        if case == "return":
            require(set(observed_stdout) == return_lines, "retorno DEX ausente")
        else:
            android_stderr = (reference / "throw.stderr").read_text().splitlines()
            frame = "at DexProbe.main(DexProbe.java:15)"
            require(any(line.endswith(fault) for line in android_stderr)
                    and any(line.endswith(fault) for line in stderr)
                    and any(line.strip() == frame for line in android_stderr)
                    and any(line.strip() == frame for line in stderr),
                    "throw: exceção ou frame DEX diverge do Android")
        print(f"DexProbe {case}: equivalente ao Android, exit_group={status}")


def explicit_gcs(stderr, collector):
    return [line for line in stderr if f"Explicit {collector} GC freed" in line]


def memory_phases(lines):
    observed = {}
    for line in lines:
        phase, _, value = line.partition("\t")
        if phase in ("before", "live", "after-gc"):
            key, amount = value.split(":", 1)
            observed.setdefault(phase, {})[key] = int(amount.split()[0])
    return observed


def compare_heap():
    """Mesma saída gerenciada, coletas explícitas e recuperação que o Android."""
    reference = ART / "reference"
    for case in HEAP_CASES:
        status = (OUT / f"aether-{case}.status").read_text().strip()
        stdout = (OUT / f"aether-{case}.stdout").read_text().splitlines()
        stderr = (OUT / f"aether-{case}.stderr").read_text().splitlines()
        android_stdout = (reference / f"{case}.stdout").read_text().splitlines()
        android_gcs = explicit_gcs((reference / f"{case}.stderr").read_text().splitlines(),
                                   "concurrent mark compact")
        gcs = explicit_gcs(stderr, "semispace")
        require(status == "0" and "linux: exit_group=0" in stderr, f"{case}: término {status}")
        # Com preverify e postverify, cada coleta registra as duas pausas de verificação.
        verified = (OUT / f"aether-{case}-verify.stdout").read_text().splitlines()
        verified_gcs = explicit_gcs((OUT / f"aether-{case}-verify.stderr").read_text().splitlines(),
                                    "semispace")
        require((OUT / f"aether-{case}-verify.status").read_text().strip() == "0"
                and [line for line in verified if line.startswith("heap ")]
                == [line for line in stdout if line.startswith("heap ")]
                and len(verified_gcs) == len(gcs)
                and all(re.search(r"paused [0-9.]+[mun]?s,[0-9.]+[mun]?s total", line)
                        for line in verified_gcs),
                f"{case}: verificação do heap antes e depois das coletas")
        require(any(line.endswith("Using CollectorTypeSS GC.") for line in stderr),
                f"{case}: coletor SemiSpace ausente")
        require(len(gcs) == len(android_gcs) > 0,
                f"{case}: {len(gcs)} coletas explícitas, Android {len(android_gcs)}")
        if case != "memory":
            guest = [line for line in stdout if line.startswith("heap ")]
            require(guest == android_stdout, f"{case}: saída Java diverge do Android")
            print(f"{case}: {guest[0]} · {len(gcs)} coletas SemiSpace móveis, heap verificado")
            continue
        phases = {"Android": memory_phases(android_stdout), "Aether": memory_phases(stdout)}
        for side, observed in phases.items():
            require(observed.keys() == {"before", "live", "after-gc"}, f"memory: fases {side}")
            used = {phase: row["JavaUsedBytes"] for phase, row in observed.items()}
            anon = {phase: row["RssAnon"] for phase, row in observed.items()}
            require(used["live"] - used["before"] >= 63 * MIB
                    and used["live"] - used["after-gc"] >= 63 * MIB, f"memory: heap Java {side}")
            require(anon["live"] - anon["after-gc"] >= 63 * 1024, f"memory: RssAnon {side}")
        # Pss só é omitido no Aether quando a amostra tem backing externo.
        android_keys = set(phases["Android"]["live"])
        require(all(set(row) == android_keys - {"Pss"} for row in phases["Aether"].values()),
                "memory: campos de ProcFS divergentes")
        require(all(" 3(64MB) LOS objects" in line for line in gcs + android_gcs),
                "memory: objeto grande não recuperado pela coleta explícita")
        print("memory: 64 MiB no LOS, recuperado pela coleta explícita nos dois ambientes, "
              "heap verificado")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("export", type=Path)
    parser.add_argument("--debugfs", default="debugfs")
    parser.add_argument("--run", action="store_true", help="executa as fixtures, também com o heap verificado, e grava os status")
    parser.add_argument("--compare", action="store_true",
                        help="compara as fixtures com art-reference.sh")
    args = parser.parse_args()
    if args.compare and not args.run:
        parser.error("--compare requer --run")
    debugfs = shutil.which(args.debugfs)
    require(debugfs, "debugfs (e2fsprogs) indisponível")
    sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
    llvm = sdk / "ndk/28.2.13676358/toolchains/llvm/prebuilt/darwin-x86_64/bin"
    export, data, project_count = read_export(args.export)
    OUT.mkdir(parents=True, exist_ok=True)
    elf = {}
    with tempfile.TemporaryDirectory(dir=OUT) as temp, \
            tarfile.open(fileobj=io.BytesIO(data["elf-audit.tar.gz"]), mode="r:gz") as audit, \
            zipfile.ZipFile(io.BytesIO(data["com.android.art.apex"])) as apex:
        work = Path(temp)
        payload = work / "payload"
        payload.mkdir()
        (work / "apex_payload.img").write_bytes(apex.read("apex_payload.img"))
        subprocess.run([debugfs, "-R", "rdump / payload", "apex_payload.img"],
                       cwd=work, check=True, capture_output=True)
        def reported(name):
            return audit.extractfile(f"./{name}").read()

        hashes = checksums(reported("payload.sha256"))
        extracted = {f"./{f.relative_to(payload)}": sha(f.read_bytes()) for f in payload.rglob("*")
                     if f.is_file() and not f.is_symlink()}
        require(hashes == extracted, "conteúdo extraído diverge do inventário do Colab")
        symlinks = sorted(f"./{f.relative_to(payload)} -> {f.readlink()}" for f in payload.rglob("*")
                          if f.is_symlink())
        require(symlinks == sorted(reported("symlinks.txt").decode().splitlines()), "aliases divergentes")
        recipe = checksums(reported("inputs.sha256"))
        # Scripts retirados da raiz continuam verificáveis pelas cópias congeladas.
        differences = [name for name, digest in recipe.items()
                       if not (RECIPE / name).is_file() or sha((RECIPE / name).read_bytes()) != digest]
        recovered = {}
        for name in differences:
            original = RECIPE / "colab_export" / name
            require(original.is_file() and sha(original.read_bytes()) == recipe[name],
                    f"insumo do Colab divergente ou ausente: {name}")
            recovered[name] = recipe[name]
        runtime = (payload / "lib64/libart.so").read_bytes()
        arena_exports = subprocess.check_output(
            [llvm / "llvm-nm", "-D", "--defined-only", payload / "lib64/libartbase.so"], text=True
        ).split()
        require(PROFILE + b"\0" in runtime
                and all(symbol in arena_exports for symbol in
                        ("_ZN3art15gAetherHeapBaseE", "_ZN3art17ReserveAetherHeapEv",
                         "_ZN3art13MapAetherHeapEPvmiiil", "_ZN3art17ReclaimAetherHeapEPvm")),
                "perfil ou símbolos do heap alto ausentes")
        for name in extracted:
            path = name.removeprefix("./")
            f = payload / path
            with f.open("rb") as stream:
                if stream.read(4) != b"\x7fELF":
                    continue
            elf[path] = inspect_elf(llvm / "llvm-readelf", llvm / "llvm-objdump", f, path,
                                    reported(f"elf/{path}.txt").decode())
        changes = prepare(payload, hashes, elf, export["x18_libart"])
    report = {
        "export": export["arquivos"], "projetos": project_count, "pins": PINS,
        "insumos_com_hash_diferente": differences, "scripts_colab_verificados": recovered,
        "arquivos_payload": len(hashes),
        "aliases": symlinks, "elf": elf, "substituicoes": changes,
    }
    path = OUT / "auditoria-local.json"
    path.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    print(path)
    if args.run:
        attempt()
        if args.compare:
            compare_dex_probe()
            compare_heap()


if __name__ == "__main__":
    main()
