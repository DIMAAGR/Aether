"""G11.8b: inspect the signed connectivity modules of the fixed reference image.

Private scratch only. No installation, service binding or execution of APK code.
"""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[3]
SDK = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
IMAGE = SDK / "system-images/android-35/google_apis_ps16k/arm64-v8a/system.img"
TOOLS = SDK / "build-tools/36.1.0"
DEBUGFS = os.environ.get("AETHER_DEBUGFS", "/opt/homebrew/opt/e2fsprogs/sbin/debugfs")
CERT = "e0d4bfd396b36c94da2a9285ad15f1dd2c40d57366b1ff5b9c9497baa4dc9253"


def verify(path, digest):
    with path.open("rb") as stream:
        actual = hashlib.file_digest(stream, "sha256").hexdigest()
    if actual != digest:
        raise ValueError(f"reference digest changed: {path.name}")
    print(path.name, path.stat().st_size, actual, flush=True)
    return path


def dump(image, guest, dest, digest):
    with dest.open("xb") as out:
        subprocess.run([DEBUGFS, "-R", "cat " + guest, str(image)], stdout=out, check=True)
    return verify(dest, digest)


def unpack(archive, name, dest, digest):
    with zipfile.ZipFile(archive) as source:
        if source.namelist().count(name) != 1 or source.getinfo(name).file_size > 64 * 1024**2:
            raise ValueError("ambiguous or oversized APEX member")
        dest.write_bytes(source.read(name))
    return verify(dest, digest)


def inspect(apk, readelf=None):
    output = subprocess.check_output(
        [TOOLS / "apksigner", "verify", "--min-sdk-version", "35",
         "--max-sdk-version", "35", "--print-certs", apk], text=True)
    print(output, end="", flush=True)
    digests = [line.partition(" digest: ")[2] for line in output.splitlines()
               if "certificate SHA-256 digest:" in line]
    if digests != [CERT]:
        raise ValueError("unexpected connectivity signer")
    subprocess.run([TOOLS / "aapt2", "dump", "xmltree", apk, "--file", "AndroidManifest.xml"],
                   check=True)
    with zipfile.ZipFile(apk) as archive:
        libraries = [entry.filename for entry in archive.infolist()
                     if entry.filename.startswith("lib/") and entry.filename.endswith(".so")]
        if len(libraries) != len(set(libraries)):
            raise ValueError("ambiguous native APK member")
        print(apk.name, "native members", sorted(libraries), flush=True)
        if readelf:
            for index, name in enumerate(sorted(libraries)):
                entry = archive.getinfo(name)
                if not name.startswith("lib/arm64-v8a/") or not 0 < entry.file_size <= 16 * 1024**2:
                    raise ValueError("unexpected native APK member")
                # Use a generated local filename, never a path from the ZIP.
                with tempfile.TemporaryDirectory(prefix="elf-", dir=apk.parent) as tmp:
                    member = Path(tmp) / f"member-{index}.so"
                    member.write_bytes(archive.read(entry))
                    digest = hashlib.sha256(member.read_bytes()).hexdigest()
                    print(apk.name, name, member.stat().st_size, digest, flush=True)
                    subprocess.run([readelf, "--file-header", "--program-headers",
                                    "--dynamic", "--notes", member], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--include-cellbroadcast", action="store_true")
    parser.add_argument("--elf", action="store_true", help="inspect native ELF metadata")
    args = parser.parse_args()
    readelf = None
    if args.elf:
        readelf = SDK / "ndk/29.0.14033849/toolchains/llvm/prebuilt/darwin-x86_64/bin/llvm-readelf"
        subprocess.run([readelf, "--version"], check=True)
    lock = ROOT / "tests/differential/reference.lock"
    pin, = [line.partition("=")[2] for line in lock.read_text().splitlines()
            if line.startswith("sha256_system.img=")]
    verify(IMAGE, pin)
    with tempfile.TemporaryDirectory(prefix="g11-network-", dir=ROOT / "target") as tmp:
        work = Path(tmp)
        device = f"{IMAGE}?offset=3145728"
        stack = dump(device, "/system/priv-app/NetworkStackGoogle/NetworkStackGoogle.apk",
                     work / "NetworkStackGoogle.apk",
                     "40cca452da6901cafca3aefc1b2b32a219867eea75b40ed686973abdc1d2a01a")
        capex = dump(device, "/system/apex/com.google.android.tethering.capex",
                     work / "tethering.capex",
                     "45b3a2f265a134a3d142ca0f83af197860ece2beaea73e592db200fd323bfa75")
        apex = unpack(capex, "original_apex", work / "tethering.apex",
                      "1e52a8aa8beb40008f7a78989f0cf4811772d493ace1922cc4b42561a5db4a1f")
        image = unpack(apex, "apex_payload.img", work / "tethering.ext4",
                       "fcc4df2a36c52627215b7b1520e77138bcf4682787d4c48199b840cba599e58e")
        tether = dump(image, "/priv-app/TetheringGoogle@AE3A.240806.043/TetheringGoogle.apk",
                      work / "TetheringGoogle.apk",
                      "7e1477bcb46eb4ca4c664890f4c67f3881f4c5f81e7cd715087da39a77654221")
        inspect(stack, readelf)
        inspect(tether, readelf)
        if args.include_cellbroadcast:
            cell = dump(device, "/system/apex/com.google.android.cellbroadcast.capex",
                        work / "cellbroadcast.capex",
                        "f1905954f95ab6b312cc256c875563df5e7904787bfbcbccde8e3815b1f2fe49")
            cell_apex = unpack(cell, "original_apex", work / "cellbroadcast.apex",
                               "e00b7c6fd14e8290d9152dbd7ec0314a1315da18b5f4f7da0294bd8aacab0ffa")
            cell_image = unpack(cell_apex, "apex_payload.img", work / "cellbroadcast.ext4",
                                "7a691ad095c5c5260c50cb3043597a1d15964cf1cf00521f9f464671ee44dee6")
            cell_service = dump(cell_image,
                                "/priv-app/GoogleCellBroadcastServiceModule@AE3A.240806.043/GoogleCellBroadcastServiceModule.apk",
                                work / "GoogleCellBroadcastServiceModule.apk",
                                "138d04697c89dc213a32773496e5d3a6236809bfb17aee697fe7168f7fda3a33")
            inspect(cell_service, readelf)


if __name__ == "__main__":
    main()
