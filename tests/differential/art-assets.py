#!/usr/bin/env python3
"""Captura recursos usados pelo DEX Probe, preservando nomes virtuais e hashes."""

import argparse
import hashlib
import os
from pathlib import Path
import shlex
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
TARGET = ROOT / "target/differential/art"
REMOTE = "/data/local/tmp/aether-diff"
ADB = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk")) / "platform-tools/adb"
LOCK = HERE / "art.lock"


def run(args):
    return subprocess.check_output(args, cwd=ROOT)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def records(path):
    return [line.split() for line in path.read_text().splitlines() if line and not line.startswith("#")]


def main():
    options = argparse.ArgumentParser(description=__doc__)
    options.parse_args()
    serial = run([HERE / "reference.sh", "serial"]).decode().strip()
    if not serial:
        raise RuntimeError("referência Android indisponível")
    run([HERE / "reference.sh", "check"])
    adb = [ADB, "-s", serial]
    run([HERE / "runner/build.sh"])
    runner = HERE / "runner/build/aether-ref"
    run(adb + ["push", runner, f"{REMOTE}/aether-ref"])

    def shell(*args):
        return run(adb + ["shell", shlex.join(args)])

    shell("chmod", "755", f"{REMOTE}/aether-ref")
    if shell("sha256sum", f"{REMOTE}/aether-ref").decode().split()[0] != sha(runner.read_bytes()):
        raise RuntimeError("SHA-256 divergente no runner de metadados")

    upstream = TARGET / "upstream"
    upstream.mkdir(parents=True, exist_ok=True)
    entry = "/apex/com.android.art/bin/dalvikvm64"
    locks = {path: digest for digest, path in records(LOCK)}
    elf = run(adb + ["exec-out", "cat", entry])
    if sha(elf) != locks[entry]:
        raise RuntimeError(f"revisão inesperada: {entry}")
    (upstream / "dalvikvm64").write_bytes(elf)
    interpreter, location = records(HERE / "bionic.lock")[0]
    linker = run(adb + ["exec-out", "cat", shlex.quote(location)])
    if sha(linker) != interpreter:
        raise RuntimeError("identidade do linker64 divergente")
    (upstream / "linker64").write_bytes(linker)

    files = TARGET / "files"
    files.mkdir(parents=True, exist_ok=True)
    manifest = []
    exported = set()
    discovered = {entry: sha(elf)}
    for kind, path in records(HERE / "art-resources.txt"):
        if kind == "dir":
            shell("test", "-d", path)
            (files / path[1:]).mkdir(parents=True, exist_ok=True)
            manifest.append(f"dir {path}")
            continue
        if kind != "file":
            raise RuntimeError(f"recurso desconhecido: {kind}")
        target = shell("readlink", "-f", path).decode().strip()
        if not target.startswith("/") or any(part in {"", ".", ".."} for part in target[1:].split("/")):
            raise RuntimeError(f"caminho canônico inválido: {target}")
        if target not in exported:
            for _ in range(3):
                data = run(adb + ["exec-out", "cat", shlex.quote(target)])
                digest = sha(data)
                if shell("sha256sum", target).decode().split()[0] == digest:
                    break
            else:
                raise RuntimeError(f"snapshot mudou durante a cópia: {target}")
            if target in locks and locks[target] != digest:
                raise RuntimeError(f"revisão inesperada: {target}")
            destination = files / target[1:]
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(data)
            manifest.append(f"file {target} {digest}")
            if target.endswith(".so"):
                metadata = shell(f"{REMOTE}/aether-ref", "fs-info", target).decode().strip()
                if len(metadata) != 240 or len(bytes.fromhex(metadata)) != 120:
                    raise RuntimeError(f"statfs inválido: {target}")
                manifest.append(f"fs {target} {metadata}")
            if target.endswith((".so", ".jar", ".dat", ".dex")) or "/linkerconfig/" in target:
                discovered[target] = digest
            exported.add(target)
        if path != target:
            manifest.append(f"alias {path} {target}")
    if locks != discovered:
        raise RuntimeError("inventário de artefatos diverge de art.lock")
    (files / "manifest.txt").write_text("\n".join(manifest) + "\n")


if __name__ == "__main__":
    main()
