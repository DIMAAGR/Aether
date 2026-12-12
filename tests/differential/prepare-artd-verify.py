#!/usr/bin/env python3
"""Provision a read-only verification control once, outside session startup."""
import argparse
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
SUPPORT = runpy.run_path(str(HERE.parent / "support/artifacts.py"))
APK = "system/app/ExtShared/ExtShared.apk"
PINS = {
    "ExtShared.odex": "aff3c76db8bf5511ab17237d48e6228576bc0b37f06e081f8bbcab3771d5abd2",
    "ExtShared.vdex": "132153382aa716c1c31657e2cf345b85abd85108145dccc97344142776365313",
}


ART_APEX = "d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d"
DAEMON = {
    "bin/artd": "0e9f6a527df464cf19fe713634f65e24084b9d746168adc22daf282e549e0c95",
    "lib64/libartservice.so": "a223b9977d3db4a8a046f5d1032a3fa9faea252e10e52d210c65bb6cd2be8a35",
    "lib64/libarttools.so": "be63fb838b37cd14395ff6808410486f4861d23e6a233ece06ce1d934fb718ca",
}


def absent(store, pins):
    missing = []
    for name, digest in pins.items():
        path = store.object_path(digest)
        if not path.exists():
            missing.append(name)
        elif SUPPORT["sha256_file"](path) != digest:
            raise RuntimeError(f"corrupt CAS object for {name}")
        else:
            print(f"reuse {name} {digest}")
    return missing


def prepare_daemon(store, apex):
    missing = absent(store, DAEMON)
    if not missing:
        return
    if SUPPORT["sha256_file"](apex) != ART_APEX:
        raise RuntimeError("expected signed ART APEX 0004")
    debugfs = shutil.which("debugfs") or "/opt/homebrew/opt/e2fsprogs/sbin/debugfs"
    with tempfile.TemporaryDirectory() as scratch, zipfile.ZipFile(apex) as archive:
        image = Path(scratch) / "payload.img"
        with archive.open("apex_payload.img") as payload, image.open("xb") as output:
            shutil.copyfileobj(payload, output)
        for name in missing:
            dest = Path(name).name
            subprocess.run([debugfs, "-R", f"dump /{name} {dest}", image], cwd=scratch, check=True)
            store.put(Path(scratch) / dest, expected=DAEMON[name])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("profile", type=Path)
    parser.add_argument("--apex", type=Path)
    args = parser.parse_args()
    apk = args.profile / APK
    expected = runpy.run_path(str(HERE / "binder-domain.py"))["AOSP_PROFILE"][APK]
    if SUPPORT["sha256_file"](apk) != expected:
        raise RuntimeError("ExtShared differs from the signed profile")
    store = SUPPORT["Store"]()
    prepare_daemon(store, args.apex or store.object_path(ART_APEX))
    missing = absent(store, PINS)
    if not missing:
        return
    reference = HERE / "reference.sh"
    subprocess.run([reference, "check", "--hashes"], check=True)
    serial = subprocess.check_output([reference, "serial"], text=True).strip()
    sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
    adb = [sdk / "platform-tools/adb", "-s", serial]
    remote = subprocess.check_output(
        [*adb, "shell", "mktemp -d /data/local/tmp/aether-verify.XXXXXXXX"], text=True).strip()
    if not re.fullmatch(r"/data/local/tmp/aether-verify\.[a-zA-Z0-9]{8}", remote):
        raise RuntimeError("invalid fixture directory")
    try:
        subprocess.run([*adb, "push", apk, remote + "/ExtShared.apk"], check=True)
        subprocess.run([*adb, "shell", f"cd {remote} && /apex/com.android.art/bin/dex2oat64 "
                        f"--dex-file=ExtShared.apk --dex-location=/{APK} --oat-file=ExtShared.odex "
                        "--compiler-filter=verify --compilation-reason=first-boot "
                        "--class-loader-context='PCL[]' --instruction-set=arm64 && sha256sum ExtShared.*"],
                       check=True)
        with tempfile.TemporaryDirectory(dir=store.root) as scratch:
            for name in missing:
                path = Path(scratch) / name
                subprocess.run([*adb, "pull", f"{remote}/{name}", path], check=True)
                store.put(path, expected=PINS[name])
    finally:
        subprocess.run([*adb, "shell", "rm", "-rf", remote], check=True)


if __name__ == "__main__":
    main()
