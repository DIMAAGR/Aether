"""Refresh the AET-154 static extension of A6. No worker, install or policy update."""
import json
from pathlib import Path
from unittest.mock import patch
import re
import subprocess
import sys
from xml.etree import ElementTree
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
A6 = HERE.parent / "169" / "contratos-a6.tsv"
sys.path[:0] = [str(A6.parent), str(ROOT / "tests/differential")]
import compat_sources as sources
from compat_sources import checked, digest
from contratos_a6 import apk_strings

FDROID = "org.fdroid.fdroid"
PACKAGES = [FDROID, "org.fossify.musicplayer", "org.fossify.notes", "com.darkempire78.opencalculator"]
ANDROID = "{http://schemas.android.com/apk/res/android}"
ANALYZER = sources.SDK / "cmdline-tools/latest/bin/apkanalyzer"


def inputs():
    # catalog() only returns names in FOSS. Keep AET-118's selection unchanged.
    with patch.object(sources, "FOSS", PACKAGES):
        packages = sources.catalog()
    for name in PACKAGES:
        apk, record = sources.fdroid(name, packages)
        if name == FDROID:
            checked(record["sha256"] == "dac55a0d17b1edf7e7286b48cfbd70c7c52fbb32a00af062c68830a437c47959",
                    "wrong F-Droid version for historical column")
        yield name, apk, record
    # Reuse the exact verified input instead of extracting another 1.5 GiB image.
    inventory = json.loads((HERE.parent / "118/inventory.json").read_text())["packages"]
    music, = [r for r in inventory if r["name"] == "Music" and r["inspected"]]
    checked(music["package"] == "com.android.music" and music["origin"] == sources.AOSP,
            "unexpected Music origin")
    yield music["package"], sources.CACHE / "Music.apk", music


def inspect(package, apk, record):
    checked(not apk.is_symlink() and digest(apk) == record["sha256"], "APK mismatch")
    result = subprocess.check_output([sources.TOOLS / "apksigner", "verify", "--print-certs",
                                      "--min-sdk-version", "35", "--max-sdk-version", "35", apk],
                                     timeout=30, text=True)
    certs = re.findall(r"^Signer #\d+ certificate SHA-256 digest: ([a-f0-9]{64})$", result, re.M)
    checked(certs and sorted(certs) == sorted(record["cert"]), "signer mismatch")
    cli = ROOT / "target/release/aether"
    seal = subprocess.check_output([cli, "inspect", "--signature", apk], timeout=45, text=True)
    checked("SHA256=" + record["sha256"] in seal
            and sorted(re.findall(r"^signer=(.*)$", seal, re.M)) == sorted(certs), "Aether signer mismatch")
    inventory = subprocess.check_output([cli, "inspect", apk], timeout=45, text=True)
    checked("sha256: " + record["sha256"] in inventory and "pacote: " + package in inventory, "Aether mismatch")
    root = ElementTree.fromstring(subprocess.check_output([ANALYZER, "manifest", "print", apk], timeout=45))
    checked(root.get("package") == package and int(root.attrib[ANDROID + "versionCode"]) == record["versionCode"],
            "package/version mismatch")
    app = root.find("application")
    sdk = root.find("uses-sdk")
    launchers = []
    for item in app:
        if item.tag not in {"activity", "activity-alias"}:
            continue
        for action in item.findall("intent-filter"):
            if (any(a.get(ANDROID + "name") == "android.intent.action.MAIN" for a in action.findall("action"))
                    and any(c.get(ANDROID + "name") == "android.intent.category.LAUNCHER"
                            for c in action.findall("category"))):
                launchers.append({key: item.get(ANDROID + key, fallback) for key, fallback in
                                  [("name", ""), ("targetActivity", ""), ("enabled", "true")]})
                break
    enabled = [item["name"] for item in launchers if item["enabled"] == "true"]
    initial = enabled[0] if enabled else "(nenhuma com MAIN e LAUNCHER)"
    checked("Activity inicial: " + initial in inventory.splitlines(), "Aether launcher mismatch")
    with zipfile.ZipFile(apk) as archive:
        native = sorted({p.split("/")[1] for p in archive.namelist() if re.fullmatch(r"lib/[^/]+/[^/]+\.so", p)})
    strings = apk_strings(apk)
    checked(strings and digest(apk) == record["sha256"], "empty DEX or APK changed")
    metadata = dict(package=package, version=root.get(ANDROID + "versionName"), versionCode=record["versionCode"],
                    license=record["license"], sha256=record["sha256"], signers=certs, abi=native,
                    minSdk=sdk.get(ANDROID + "minSdkVersion"), targetSdk=sdk.get(ANDROID + "targetSdkVersion"),
                    launchers=launchers, scheme=re.search(r"scheme=(\S+)", seal)[1],
                    dex_prefixes=[prefix for prefix in ("Lkotlin/", "Landroidx/compose/", "Landroidx/room/",
                                                        "Landroidx/media3/", "Lcom/google/android/exoplayer2/")
                                  if any(s.startswith(prefix) for s in strings)],
                    permissions=sorted({e.attrib[ANDROID + "name"] for e in root if e.tag.startswith("uses-permission")}),
                    components={tag: sorted(e.attrib[ANDROID + "name"] for e in app.findall(tag))
                                for tag in ("activity", "service", "provider", "receiver")},
                    dex_names=[s for s in ("Landroid/media/MediaPlayer;", "Landroid/media/AudioTrack;",
                                            "Landroid/media/MediaMetadataRetriever;", "Landroid/content/pm/PackageInstaller;",
                                            "Landroid/media/session/MediaSession;", "Landroid/media/AudioManager;",
                                            "Landroid/provider/MediaStore$Audio$Media;") if s in strings])
    return metadata, strings


def extend(table, uses):
    rows = [line.split("\t") for line in table.splitlines()]
    checked(len(rows) == 142, "incomplete A6 inventory")
    head = rows[0]
    checked(len(set(head)) == len(head) and head[:2] == ["contexto", "nome"]
            and len({row[0] for row in rows}) == len(rows)
            and all(len(row) == len(head) for row in rows), "invalid A6 structure")
    for name, strings in uses.items():
        marks = ["sim" if row[1] in strings else "-" for row in rows[1:]]
        if name in head:
            checked([row[head.index(name)] for row in rows[1:]] == marks, f"static evidence diverged: {name}")
        else:
            checked(name != "F-Droid.apk", "missing original F-Droid column")
            head.append(name)
            for row, mark in zip(rows[1:], marks):
                row.append(mark)
        print(name, marks.count("sim"))
    return "".join("\t".join(row) + "\n" for row in rows)


def main(out):
    out.mkdir(mode=0o700)
    uses = {}
    records = []
    for package, apk, record in inputs():
        print("Inspecting", package, flush=True)
        metadata, strings = inspect(package, apk, record)
        name = "F-Droid.apk" if package == FDROID else apk.name
        metadata["a6"] = name
        uses[name] = strings
        records.append(metadata)
    table = extend(A6.read_text(), uses)
    (out / A6.name).write_text(table)
    (out / "catalog.json").write_text(json.dumps(records, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
