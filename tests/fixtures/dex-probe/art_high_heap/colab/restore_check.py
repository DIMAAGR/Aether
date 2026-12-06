#!/usr/bin/env python3
"""Confere uma extração de checkpoint contra o fluxo tar e conclui o status adiado.

manifest    lê o tar descompactado na entrada e grava um membro por linha (JSON).
compare     compara os membros com o disco e classifica as diferenças.
apply-dirs  aplica modo e mtime de diretórios, o passo adiado do GNU tar.

No OverlayFS, o GNU tar pode recusar o status adiado de um diretório cujo
inode mudou ("Directory renamed before its status could be extracted").
O conteúdo dos arquivos já foi escrito. Ficam sem aplicar só modo e mtime
desses diretórios. compare confirma os demais membros, e apply-dirs aplica
o status registrado no próprio checkpoint.
"""
import argparse
import json
import os
import stat
import sys
import tarfile
from decimal import Decimal
from pathlib import Path

TYPES = {tarfile.REGTYPE: "f", tarfile.AREGTYPE: "f", tarfile.CONTTYPE: "f", tarfile.DIRTYPE: "d",
         tarfile.SYMTYPE: "l", tarfile.LNKTYPE: "h"}
# Diferenças aceitas, mas relatadas: status de diretório que o tar não aplicou e
# metadados de repositórios Git alterados por leituras como `git status`.
REPAIRABLE = {"diretorio_status"}
TOLERATED = {"metadados_git"}
SAMPLES = 20


def mtime_ns(member):
    text = member.pax_headers.get("mtime")
    value = Decimal(text) if text is not None else Decimal(member.mtime)
    return int(value * 1_000_000_000)


def manifest(options):
    out = sys.stdout
    with tarfile.open(fileobj=sys.stdin.buffer, mode="r|") as archive:
        for member in archive:
            out.write(json.dumps({"n": member.name, "t": TYPES.get(member.type, "o"),
                                  "m": member.mode & 0o7777, "ns": mtime_ns(member),
                                  "s": member.size, "k": member.linkname},
                                 ensure_ascii=False) + "\n")


def records(path, skip):
    prefixes = tuple(p.rstrip("/") for p in skip)
    with open(path, encoding="utf-8") as stream:
        for line in stream:
            record = json.loads(line)
            name = record["n"]
            if any(name == p or name.startswith(p + "/") for p in prefixes):
                continue
            yield record


def classify(root, record):
    """Categoria da diferença, ou None quando o disco coincide."""
    path = os.path.join(root, record["n"])
    try:
        info = os.lstat(path)
    except FileNotFoundError:
        return "ausente"
    kind = record["t"]
    if kind == "d":
        if not stat.S_ISDIR(info.st_mode):
            return "tipo"
        if stat.S_IMODE(info.st_mode) != record["m"] or info.st_mtime_ns != record["ns"]:
            return "diretorio_status"
        return None
    if kind == "l":
        if not stat.S_ISLNK(info.st_mode):
            return "tipo"
        return None if os.readlink(path) == record["k"] else "symlink_destino"
    if kind == "h":
        target = os.path.join(root, record["k"])
        return None if os.path.exists(target) and os.path.samefile(path, target) else "hardlink"
    if kind == "o":
        return None
    if not stat.S_ISREG(info.st_mode):
        return "tipo"
    git = {".git", ".repo"} & set(Path(record["n"]).parts)
    if info.st_size != record["s"]:
        return "metadados_git" if git else "tamanho"
    if info.st_mtime_ns != record["ns"]:
        return "metadados_git" if git else "mtime_arquivo"
    if stat.S_IMODE(info.st_mode) != record["m"]:
        return "modo_arquivo"
    return None


def compare(options):
    counts, samples, total = {}, {}, 0
    for record in records(options.manifest, options.skip):
        total += 1
        category = classify(options.root, record)
        if category:
            counts[category] = counts.get(category, 0) + 1
            group = samples.setdefault(category, [])
            if len(group) < SAMPLES:
                group.append(record["n"])
    fatal = sorted(set(counts) - REPAIRABLE - TOLERATED)
    report = {"manifesto": str(options.manifest), "raiz": str(options.root),
              "ignorados": options.skip, "membros": total, "diferencas": counts,
              "amostras": samples, "fatais": fatal,
              "reparaveis": sorted(set(counts) & REPAIRABLE),
              "tolerados": sorted(set(counts) & TOLERATED)}
    text = json.dumps(report, ensure_ascii=False, indent=2) + "\n"
    if options.report:
        Path(options.report).write_text(text)
    sys.stdout.write(text)
    return 1 if fatal else 0


def apply_dirs(options):
    applied = unchanged = 0
    for record in records(options.manifest, options.skip):
        if record["t"] != "d":
            continue
        path = os.path.join(options.root, record["n"])
        info = os.lstat(path)
        if not stat.S_ISDIR(info.st_mode):
            raise SystemExit(f"não é diretório: {path}")
        if stat.S_IMODE(info.st_mode) == record["m"] and info.st_mtime_ns == record["ns"]:
            unchanged += 1
            continue
        os.chmod(path, record["m"])
        os.utime(path, ns=(info.st_atime_ns, record["ns"]), follow_symlinks=False)
        applied += 1
    print(json.dumps({"manifesto": str(options.manifest), "diretorios_aplicados": applied,
                      "diretorios_ja_corretos": unchanged}, ensure_ascii=False))
    return 0


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    p = commands.add_parser("manifest")
    p.set_defaults(handler=manifest)
    for name, handler in (("compare", compare), ("apply-dirs", apply_dirs)):
        p = commands.add_parser(name)
        p.add_argument("--root", required=True)
        p.add_argument("--manifest", required=True)
        p.add_argument("--skip", action="append", default=[],
                       help="prefixo cujo conteúdo veio de um checkpoint extraído depois")
        if name == "compare":
            p.add_argument("--report")
        p.set_defaults(handler=handler)
    options = parser.parse_args(argv)
    return options.handler(options) or 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
