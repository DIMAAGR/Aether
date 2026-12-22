#!/usr/bin/env python3
"""Static inventory of the milestone applications. Nothing is executed.

usage: inventory.py INDEX_V2_JSON APK...

Compares every APK with the F-Droid index by SHA-256 and writes
inventory.json and inventory.md next to this file.
"""
import hashlib
import json
import os
import re
import struct
import subprocess
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
SDK = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
TOOLS = SDK / "build-tools/35.0.0"
PAGE = 16384


def aapt2(apk, *what):
    return subprocess.run([TOOLS / "aapt2", "dump", *what, apk],
                          capture_output=True, text=True, check=True).stdout


def types(dex):
    """The type descriptors a DEX file names."""
    size, table = struct.unpack_from("<II", dex, 0x38)
    type_size, type_table = struct.unpack_from("<II", dex, 0x40)
    for n in range(type_size):
        index, = struct.unpack_from("<I", dex, type_table + 4 * n)
        if index >= size:
            raise ValueError("string index")
        start, = struct.unpack_from("<I", dex, table + 4 * index)
        while dex[start] & 0x80:
            start += 1
        start += 1
        yield dex[start:dex.index(0, start)].decode("utf-8", "replace")


def alignment(elf):
    offset, = struct.unpack_from("<Q", elf, 32)
    size, count = struct.unpack_from("<HH", elf, 54)
    loads = [struct.unpack_from("<Q", elf, offset + n * size + 48)[0]
             for n in range(count)
             if struct.unpack_from("<I", elf, offset + n * size)[0] == 1]
    return min(loads)


def inspect(apk, index):
    data = apk.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    badging = aapt2(apk, "badging")
    name = re.search(r"package: name='([^']+)' versionCode='(\d+)' versionName='([^']*)'", badging)
    package = name[1]
    known = index["packages"].get(package, {})
    version = next((v for v in known.get("versions", {}).values()
                    if v["file"]["sha256"] == digest), None)
    signer = subprocess.run([TOOLS / "apksigner", "verify", "--print-certs", apk],
                            capture_output=True, text=True, check=True).stdout
    signers = sorted(set(re.findall(r"certificate SHA-256 digest: (\w+)", signer)))
    number = lambda key: int(re.search(rf"{key}:'(\d+)'", badging)[1])
    tree = aapt2(apk, "xmltree", "--file", "AndroidManifest.xml")
    with zipfile.ZipFile(apk) as archive:
        names = archive.namelist()
        dex = [n for n in names if re.fullmatch(r"classes\d*\.dex", n)]
        found = {t for n in dex for t in types(archive.read(n))}
        native = {n.split("/")[-1]: alignment(archive.read(n))
                  for n in names if n.startswith("lib/arm64-v8a/") and n.endswith(".so")}
        abis = sorted({n.split("/")[1] for n in names if n.startswith("lib/")})
    toolkit = [label for label, test in [
        ("Flutter", "libflutter.so" in native),
        ("Compose", any(t.startswith("Landroidx/compose/") for t in found)),
        ("Kotlin", any(t.startswith("Lkotlin/") for t in found)),
    ] if test]
    meta = known.get("metadata", {})
    trusted = {s for v in known.get("versions", {}).values()
               for s in v["manifest"].get("signer", {}).get("sha256", [])}
    # A version newer than the saved index is recognised by its signer alone.
    origin = "F-Droid" if version else (
        "F-Droid signer, version not in the index" if set(signers) & trusted else "unknown")
    return {
        "package": package, "file": apk.name,
        "version": name[3], "version_code": int(name[2]),
        "sha256": digest, "bytes": len(data), "signers": signers,
        "origin": origin,
        "signer_in_index": bool(signers) and set(signers) <= trusted,
        "license": meta.get("license") if origin != "unknown" else None,
        "source": meta.get("sourceCode") if origin != "unknown" else None,
        "min_sdk": number("(?:minSdkVersion|sdkVersion)"), "target_sdk": number("targetSdkVersion"),
        "abis": abis, "native": native,
        "pages_16k": all(a >= PAGE for a in native.values()),
        "dex": len(dex), "toolkit": toolkit,
        "components": {k: len(re.findall(rf"E: {k} ", tree))
                       for k in ("activity", "service", "receiver", "provider")},
        "permissions": sorted(set(re.findall(r"uses-permission: name='([^']+)'", badging))),
        "features": sorted(set(re.findall(r"uses-feature: name='([^']+)'", badging))),
        # What the DEX names. Naming a class does not prove that it is used.
        "managers": sorted({t[1:-1].replace("/", ".") for t in found
                            if re.fullmatch(r"Landroid/[\w/]+Manager;", t)}),
    }


def main():
    index = json.loads(Path(sys.argv[1]).read_text())
    apps = [inspect(Path(p), index) for p in sys.argv[2:]]
    (HERE / "inventory.json").write_text(json.dumps(apps, indent=1, ensure_ascii=False) + "\n")
    out = ["| App | Versão | Origem | Licença | SHA-256 | SDK mín./alvo | Código nativo | Interface | A / S / R / P | Permissões |",
           "| --- | --- | --- | --- | --- | --- | --- | --- | --- | ---: |"]
    for a in apps:
        native = "nenhum" if not a["abis"] else (
            f"{len(a['native'])} arm64, " + ("16 KiB" if a["pages_16k"] else "**4 KiB**"))
        origin = {"F-Droid": "F-Droid, hash e assinante conferem",
                  "unknown": "desconhecida"}.get(a["origin"], "Assinante da F-Droid, versão fora do índice")
        out.append("| " + " | ".join([
            a["package"], f"{a['version']} ({a['version_code']})", origin, a["license"] or "—",
            f"`{a['sha256'][:12]}…`", f"{a['min_sdk']}/{a['target_sdk']}", native,
            ", ".join(a["toolkit"]) or "Views",
            " / ".join(str(v) for v in a["components"].values()), str(len(a["permissions"]))]) + " |")
    (HERE / "inventory.md").write_text("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
