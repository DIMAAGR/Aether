#!/usr/bin/env python3
"""Compare the isolated AOSP fixture to the unmodified Google API 35 reference."""
import argparse
from collections import defaultdict
import hashlib
from pathlib import Path
import re
import runpy
import shutil
import struct
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "tests/fixtures/aosp-profile"
BUILD = runpy.run_path(str(FIXTURE / "build.py"))
output, run, require = (BUILD[k] for k in ("output", "run", "require"))
TOOLS, SDK = BUILD["TOOLS"], BUILD["SDK"]
REFERENCE = ROOT / "tests/differential/reference.sh"
ORACLE = "301aa36a99e84c1c9e18f3c4bb460a4d45a275472796d3746a8f2778db9dd746"


def certificate(apk):
    data = output(*BUILD["APKSIGNER"], "verify", "--min-sdk-version", "35", "--print-certs", apk)
    certs = re.findall(rb"^Signer #\d+ certificate SHA-256 digest: ([a-f0-9]+)$", data, re.M)
    require(len(certs) == 1, "expected exactly one APK signer")
    return certs[0].decode()


def ids(apk):
    table = defaultdict(set)
    for line in output(TOOLS / "aapt2", "dump", "resources", "--no-values", apk).decode().splitlines():
        match = re.match(r"\s*resource (0x[0-9a-f]{8}) (\S+)", line)
        if match:
            table[match[2]].add(match[1])
    require("string/config_servicesExtensionPackage" in table, "incomplete resource dump")
    return table


def damage_dex(src, dest):
    shutil.copyfile(src, dest)
    with zipfile.ZipFile(src) as archive, dest.open("r+b") as f:
        entry = archive.getinfo("classes.dex")
        f.seek(entry.header_offset + 26)
        name, extra = struct.unpack("<HH", f.read(4))
        f.seek(name + extra + 32, 1)
        byte = f.read(1)
        f.seek(-1, 1)
        f.write(bytes([byte[0] ^ 1]))


def compare(product, oracle, work):
    platform = product / "system/framework/framework-res.apk"
    shared = product / "system/app/ExtShared/ExtShared.apk"
    require(hashlib.sha256(oracle.read_bytes()).hexdigest() == ORACLE, "wrong reference platform APK")
    cert = certificate(platform)
    oracle_cert = certificate(oracle)
    require(certificate(shared) == cert and oracle_cert != cert, "unexpected APK signers")
    mac = ET.parse(product / "system/etc/selinux/plat_mac_permissions.xml").getroot()
    contexts = {hashlib.sha256(bytes.fromhex(n.attrib["signature"])).hexdigest():
                n.find("seinfo").attrib["value"] for n in mac.findall("signer")}
    require(len(contexts) == 6 and contexts.get(cert) == "platform" and oracle_cert not in contexts,
            "unexpected MAC assignment")
    aosp, google = ids(platform), ids(oracle)
    common = aosp.keys() & google.keys()
    changed = sorted(key for key in common if aosp[key] != google[key])
    print(f"resources AOSP={len(aosp)} Google={len(google)} common={len(common)} different_ids={len(changed)}")
    for key in ["string/config_servicesExtensionPackage", *changed[:3]]:
        print(f"{key} AOSP={sorted(aosp[key])} Google={sorted(google[key])}")
    bad = work / "damaged.apk"
    damage_dex(shared, bad)
    status = subprocess.run([*BUILD["APKSIGNER"], "verify", "--min-sdk-version", "35", bad])
    require(status.returncode == 1, "damaged APK must fail cryptographic verification")
    files = [platform, shared, bad]
    installer = product / "system/priv-app/PackageInstaller/PackageInstaller.apk"
    if installer.exists():
        require(certificate(installer) == cert, "wrong installer signer")
        allowlist = product / "system/etc/permissions/privapp-permissions-platform.xml"
        expected = BUILD["SOURCES"]["privapp-platform.xml"][2]
        require(hashlib.sha256(allowlist.read_bytes()).hexdigest() == expected, "modified privapp allowlist")
        files.append(installer)
    return files


def android(files, work):
    run(REFERENCE, "check")
    serial = output(REFERENCE, "serial").decode().strip()
    require(bool(serial), "missing reference AVD")
    adb = [SDK / "platform-tools/adb", "-s", serial]
    run("javac", "--release", "11", "-cp", SDK / "platforms/android-35/android.jar", "-d", work, FIXTURE / "ProfileSignatures.java")
    probe = work / "probe.jar"
    run("java", "-cp", BUILD["D8"], "com.android.tools.r8.D8", "--min-api", "35",
        "--lib", SDK / "platforms/android-35/android.jar", "--output", probe, work / "ProfileSignatures.class")
    remote = output(*adb, "shell", "mktemp -d /data/local/tmp/aether-signatures.XXXXXXXX").decode().strip()
    require(re.fullmatch(r"/data/local/tmp/aether-signatures\.[A-Za-z0-9]+", remote), "unexpected remote path")
    try:
        paths = []
        for src in [probe, *files]:
            dest = f"{remote}/{src.name}"
            run(*adb, "push", src, dest)
            paths.append(dest)
        require(output(*adb, "shell", "sha256sum /system/framework/framework-res.apk").decode().split()[0]
                == ORACLE, "AVD reference platform APK changed")
        run(*adb, "shell", f"chmod 0444 {paths[0]} && CLASSPATH={paths[0]} app_process /system/bin "
            + "ProfileSignatures " + " ".join(paths[1:]))
    finally:
        run(*adb, "shell", "rm", "-r", remote)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("product", type=Path)
    p.add_argument("google_platform_apk", type=Path)
    p.add_argument("--android", action="store_true")
    args = p.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        files = compare(args.product, args.google_platform_apk, work)
        if args.android:
            android(files, work)


if __name__ == "__main__":
    main()
