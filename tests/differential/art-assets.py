#!/usr/bin/env python3
"""Captura recursos usados pelo DEX Probe, preservando nomes virtuais e hashes."""

import argparse
import hashlib
import os
from pathlib import Path
import runpy
import shlex
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
ARTIFACTS = runpy.run_path(str(ROOT / "tests/support/artifacts.py"))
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


def project_properties(adb, output):
    """Stage observed ownership with the sampled read-only Android property areas."""
    prefix = "/dev/__properties__/"
    original = TARGET / "high-heap-apex/files"
    output = output.resolve()
    if output.exists():
        raise FileExistsError(output)
    output.parent.mkdir(parents=True, exist_ok=True)

    def shell(*args):
        return run(adb + ["shell", shlex.join(args)]).decode().split()

    with tempfile.TemporaryDirectory(dir=output.parent) as temporary:
        staged = Path(temporary) / "files"
        ARTIFACTS["clone"](original, staged)
        manifest = staged / "manifest.txt"
        rows = []
        paths = {path for kind, path in records(HERE / "art-resources.txt")
                 if kind == "file" and path.startswith(prefix)}
        for row in manifest.read_text().splitlines():
            kind, path, *_ = row.split()
            if kind != "file" or path not in paths:
                rows.append(row)
                continue
            for _ in range(3):
                before = shell("stat", "-c", "%u %g %s %i", path)
                data = run(adb + ["exec-out", "cat", shlex.quote(path)])
                digest = sha(data)
                after_hash = shell("sha256sum", path)
                after = shell("stat", "-c", "%u %g %s %i", path)
                if before == after and len(before) == 4 and after_hash[0] == digest:
                    uid, gid, length, _ = map(int, before)
                    if len(data) == length and all(0 <= n <= 0xffffffff for n in (uid, gid)):
                        break
            else:
                raise RuntimeError(f"propriedade Android mudou durante a captura: {path}")
            (staged / path[1:]).write_bytes(data)
            rows.append(f"file {path} {digest} {uid} {gid}")
            paths.remove(path)
        if paths:
            raise RuntimeError(f"áreas de propriedades ausentes no snapshot: {sorted(paths)}")
        manifest.write_text("\n".join(rows) + "\n")
        staged.rename(output)


def main():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--project-properties", type=Path, metavar="NEW_DIRECTORY",
                         help="stage Android property bytes and ownership beside the existing APEX 0004")
    args = options.parse_args()
    serial = run([HERE / "reference.sh", "serial"]).decode().strip()
    if not serial:
        raise RuntimeError("referência Android indisponível")
    run([HERE / "reference.sh", "check"])
    adb = [ADB, "-s", serial]
    if args.project_properties:
        project_properties(adb, args.project_properties)
        return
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
