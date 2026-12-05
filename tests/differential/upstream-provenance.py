#!/usr/bin/env python3
"""Verify reference packages, published notices and the locked Cargo archives."""

import gzip
import hashlib
import json
import os
from pathlib import Path
import shlex
import subprocess
import tarfile
import tomllib


ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
OUT = ROOT / "target/differential/provenance"


def run(args):
    return subprocess.check_output(args, cwd=ROOT)


def require(expected, observed, label):
    if expected != observed:
        raise SystemExit(f"SHA-256 mismatch for {label}: expected {expected}, got {observed}")


def verify_reference():
    run([HERE / "reference.sh", "check"])
    serial = run([HERE / "reference.sh", "serial"]).decode().strip()
    sdk = Path(os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
               or Path.home() / "Library/Android/sdk")
    adb = [sdk / "platform-tools/adb", "-s", serial]
    for line in (HERE / "upstream-notices.lock").read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        expected, path, member = line.split()
        if member.endswith("NOTICE.html.gz") or path.endswith("NOTICE.xml.gz"):
            command = ["cat", path] if member == "-" else ["unzip", "-p", path, member]
            compressed = run(adb + ["exec-out", shlex.join(command)])
            require(expected, hashlib.sha256(compressed).hexdigest(), f"{path} {member}")
            gzip.decompress(compressed)
            name = "system.NOTICE.xml.gz" if member == "-" else f"{Path(path).name}.NOTICE.html.gz"
            (OUT / name).write_bytes(compressed)
        else:
            command = shlex.join(["sha256sum", path]) if member == "-" else (
                "set -o pipefail; " + shlex.join(["unzip", "-p", path, member]) + " | sha256sum"
            )
            digest = run(adb + ["shell", command]).decode().split()[0]
            require(expected, digest, f"{path} {member}")
        print(f"reference\t{expected}\t{path}\t{member}")


def verify_cargo():
    lock = tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
    checksums = {(p["name"], p["version"], p["source"]): p["checksum"]
                 for p in lock if "checksum" in p}
    metadata = json.loads(run(["cargo", "metadata", "--offline", "--locked", "--format-version", "1"]))
    for package in sorted(metadata["packages"], key=lambda p: p["name"]):
        if package["source"] is None:
            continue
        name, version, source = (package[key] for key in ("name", "version", "source"))
        checkout = Path(package["manifest_path"]).parent
        registry = checkout.parents[2]
        archive = registry / "cache" / checkout.parent.name / f"{name}-{version}.crate"
        with archive.open("rb") as content:
            digest = hashlib.file_digest(content, "sha256").hexdigest()
        require(checksums.pop((name, version, source)), digest, archive.name)
        with tarfile.open(archive, "r:gz") as crate:
            manifest = crate.extractfile(f"{checkout.name}/Cargo.toml")
            license_id = tomllib.loads(manifest.read().decode())["package"].get("license")
            notices = sorted(Path(entry.name).name for entry in crate if entry.isfile()
                             and Path(entry.name).parent.name == checkout.name
                             and Path(entry.name).name.startswith(("LICENSE", "NOTICE", "COPYING")))
        if not (license_id and notices) or license_id != package["license"]:
            raise SystemExit(f"inconsistent license metadata or notices for {archive.name}")
        print(f"cargo\t{digest}\t{name}@{version}\t{license_id}\t{','.join(notices)}")
    if checksums:
        raise SystemExit(f"unverified Cargo.lock entries: {sorted(checksums)}")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    verify_reference()
    verify_cargo()
