#!/usr/bin/env python3
"""Materialize the verified WindowManager profile from its pinned inputs."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
FILES = HERE / "window-manager-files.lock"
JNI = HERE / "window-manager-jni.lock"


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def check(path, digest):
    if sha256(path) != digest:
        raise ValueError(f"digest divergente: {path}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--jni", type=Path, required=True)
    args = parser.parse_args()
    jni_digest, jni_name = JNI.read_text().split()
    check(args.jni, jni_digest)
    manifest = FILES.read_bytes()
    assets = []
    for line in manifest.decode().splitlines():
        if line.startswith("file "):
            _, guest, digest = line.split()
            assets.append((guest, digest))
    destination = args.destination.resolve()
    if destination.exists():
        if (destination / "manifest.txt").read_bytes() != manifest:
            raise ValueError("manifesto divergente no perfil existente")
        check(destination / jni_name, jni_digest)
        for guest, digest in assets:
            check(destination / guest.lstrip("/"), digest)
        print(destination)
        return

    subprocess.run([HERE / "reference.sh", "check"], check=True)
    serial = subprocess.check_output([HERE / "reference.sh", "serial"], text=True).strip()
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".window-manager-", dir=destination.parent) as temporary:
        stage = Path(temporary)
        for guest, digest in assets:
            path = stage / guest.lstrip("/")
            path.parent.mkdir(parents=True, exist_ok=True)
            subprocess.run(["adb", "-s", serial, "pull", guest, path], check=True)
            check(path, digest)
        shutil.copyfile(args.jni, stage / jni_name)
        check(stage / jni_name, jni_digest)
        (stage / "manifest.txt").write_bytes(manifest)
        stage.rename(destination)
    print(destination)


if __name__ == "__main__":
    main()
