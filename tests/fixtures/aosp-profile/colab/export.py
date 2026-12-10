#!/usr/bin/env python3
"""Persist or inspect unsigned fixture candidates. No signing capability."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import tempfile
import subprocess
import xml.etree.ElementTree as ET
import zipfile

from inputs import APEXES, APPS, BASE_MANIFEST, EXPERIMENTAL, apk_variant_dir, checked
from car_sdk import provenance
from workspace import PRODUCT, R8_RULES, SYSTEM_SDK, load_baselines, load_pruned, load_r8


def revisions(base, resolved, additions):
    checked(base, BASE_MANIFEST)

    def mapping(path):
        items = ET.parse(path).getroot().findall("project")
        result = {p.get("path", p.get("name")): (p.get("name"), p.get("revision")) for p in items}
        if len(items) != len(result):
            raise ValueError("duplicate checkout path")
        return result

    old, current, extra = map(mapping, (base, resolved, additions))
    if (not extra or old.keys() & extra.keys() or current.keys() != old.keys() | extra.keys()
            or any(current[k] != v for k, v in old.items())
            or any(current[k][0] != v[0] for k, v in extra.items())
            or any(not re.fullmatch(r"[0-9a-f]{40}", rev or "") for _, rev in current.values())):
        raise ValueError("source revision drift from ART checkpoint or additions")
    print(f"preserved={len(old)} added={len(extra)} resolved={len(current)}")


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


PACKAGES = {"PermissionController": "com.android.permissioncontroller", "ExtServices-sminus": "android.ext.services",
            "ExtServices-tplus": "android.ext.services", "AdServicesApk": "com.android.adservices.api",
            "SdkSandbox": "com.android.sdksandbox", "SafetyCenterResources": "com.android.safetycenter.resources"}
# Host tools of the r1 APEX rule. Their digests travel with each APEX export so the
# Mac rebuild of the payload can name the Linux tools it is compared against.
APEX_TOOLS = ("apexer", "avbtool", "mke2fs", "e2fsdroid", "resize2fs", "sefcontext_compile", "conv_apex_manifest",
              "aapt2", "soong_zip", "zipalign", "merge_zips", "deapexer", "debugfs_static")
# apexer inputs that Soong leaves next to the signed APEX (apex/builder.go r1).
APEX_FILES = ("file_contexts", "canned_fs_config", "apex_manifest.pb", "NOTICE.html.gz")


def inspect(directory, aapt=None):
    record = json.loads((directory / "candidate.json").read_text())
    app = record["module"]
    # Older exports predate this SDK input and retain their original metadata.
    if "car_compile_sdk" in record and record["car_compile_sdk"] != provenance():
        raise ValueError("unexpected Car compile SDK provenance")
    # Exports from module_arm64 predate the prebuilt-SDK product and its pruning record.
    if "soong_product" in record and (record["soong_product"] != PRODUCT
                                      or record["release"] != "ap3a"
                                      or not isinstance(record.get("find_ignore"), list)
                                      or len(record.get("system_sdk_sha256", "")) != 64):
        raise ValueError("unexpected Soong product provenance")
    # Exports before the lint baseline step carry no such record.
    if "lint_baselines" in record and (not isinstance(record["lint_baselines"], dict) or any(
            not re.fullmatch(r"[0-9a-f]{64}", v) or not k.endswith("-lint-baseline.txt")
            for k, v in record["lint_baselines"].items())):
        raise ValueError("unexpected lint baseline provenance")
    # Exports before the R8 library step carry no such record.
    if "r8_library" in record and not valid_r8(record["r8_library"]):
        raise ValueError("unexpected R8 library provenance")
    source, apex = {**APPS, **EXPERIMENTAL}[app]
    edge = record["edge"]
    path = Path(edge)
    if (path.is_absolute() or ".." in path.parts or len(path.parts) < 6
            or not edge.startswith(f"out/soong/.intermediates/{source}/")
            or apk_variant_dir(path).parent.name != app or path.name != f"{app}-unsigned.apk"
            or record["apex"] != apex or record["release"] != "ap3a"):
        raise ValueError("invalid upstream packaging edge")
    for file, value in record["sha256"].items():
        if file not in {"candidate.apk", "resolved.xml", "additions.xml"}:
            raise ValueError("unexpected file in candidate")
        checked(directory / file, value)
    if set(record["sha256"]) != {"candidate.apk", "resolved.xml", "additions.xml"}:
        raise ValueError("incomplete candidate")
    with zipfile.ZipFile(directory / "candidate.apk") as archive:
        names = archive.namelist()
        if ("AndroidManifest.xml" not in names or len(set(names)) != len(names)
                or (app != "SafetyCenterResources" and "classes.dex" not in names)
                or archive.testzip() is not None):
            raise ValueError("invalid packaged Android fixture")
    if aapt:
        package = subprocess.check_output([aapt, "dump", "packagename", directory / "candidate.apk"], text=True).strip()
        if package != PACKAGES[app]:
            raise ValueError(f"manifest package {package!r} differs from {app}")
    return record


def selected(state, name):
    lines = [line.split("\t") for line in (state / "edges.tsv").read_text().splitlines()]
    if any(len(line) != 3 for line in lines):
        raise ValueError("edges.tsv predates the APEX lots")
    return {n: e for _, n, e in lines}.get(name)


def r8_provenance(state):
    record = load_r8(state)
    if record is None:
        raise ValueError("R8 library rules were not applied")
    rules, upstream, final, jars = record.rstrip("\n").split("\t")
    return dict(rules=rules, upstream_sha256=upstream, sha256=final,
                jars=dict(j.split("=", 1) for j in jars.split(",")))


def valid_r8(r8):
    return (isinstance(r8, dict) and r8.get("rules") == R8_RULES and isinstance(r8.get("jars"), dict)
            and len(r8["jars"]) == 3
            and all(re.fullmatch(r"[0-9a-f]{64}", v) for v in [r8.get("upstream_sha256", ""), r8.get("sha256", ""),
                                                               *r8["jars"].values()])
            and all(k.startswith("prebuilts/sdk/current/") and k.endswith(".jar") for k in r8["jars"]))


def provenance_record(tree, state):
    return dict(release="ap3a", car_compile_sdk=provenance(), soong_product=PRODUCT,
                system_sdk_sha256=digest(tree / SYSTEM_SDK), find_ignore=sorted(load_pruned(state)),
                lint_baselines={k: v[1] for k, v in sorted(load_baselines(state).items())},
                r8_library=r8_provenance(state))


def save(tree, state, drive, app, edge):
    if selected(state, app) != edge:
        raise ValueError("edge differs from selected APEX graph")
    with tempfile.TemporaryDirectory(dir=drive) as tmp:
        staged = Path(tmp) / "candidate"
        staged.mkdir()
        shutil.copyfile(tree / edge, staged / "candidate.apk")
        for name in ("resolved.xml", "additions.xml"):
            shutil.copyfile(state / name, staged / name)
        hashes = {p.name: digest(p) for p in staged.iterdir()}
        record = dict(module=app, edge=edge, apex=APPS[app][1], sha256=hashes, **provenance_record(tree, state))
        (staged / "candidate.json").write_text(json.dumps(record, indent=2) + "\n")
        inspect(staged)
        final = drive / hashes["resolved.xml"] / app / hashes["candidate.apk"]
        final.parent.mkdir(parents=True, exist_ok=True)
        if final.exists():
            if inspect(final) != record:
                raise ValueError("previous export differs")
        else:
            staged.rename(final)
        print(f"candidate={app} sha256={hashes['candidate.apk']}")


def pack_tree(directory, dest):
    """Zip the APEX image tree with modes, refusing anything but files and directories."""
    with zipfile.ZipFile(dest, "w", zipfile.ZIP_DEFLATED) as archive:
        for root, dirs, files in os.walk(directory):
            dirs.sort()
            for name in sorted(dirs) + sorted(files):
                path = Path(root) / name
                info = path.lstat()
                if not (stat.S_ISDIR(info.st_mode) or stat.S_ISREG(info.st_mode)):
                    raise ValueError(f"unexpected entry in APEX image: {path.relative_to(directory)}")
                rel = path.relative_to(directory).as_posix() + ("/" if stat.S_ISDIR(info.st_mode) else "")
                entry = zipfile.ZipInfo(rel, (1980, 1, 1, 0, 0, 0))
                entry.external_attr = info.st_mode << 16
                entry.compress_type = zipfile.ZIP_DEFLATED
                archive.writestr(entry, b"" if rel.endswith("/") else path.read_bytes())


APEX_EXPORT = {"reference-devkey.apex", "image.zip", "copy_commands", "resolved.xml", "additions.xml", *APEX_FILES}


def inspect_apex(directory):
    record = json.loads((directory / "candidate.json").read_text())
    apex = record["module"]
    path = Path(record["edge"])
    if (record.get("kind") != "apex" or apex not in APEXES or path.is_absolute() or ".." in path.parts
            or not record["edge"].startswith(f"out/soong/.intermediates/{APEXES[apex]}/{apex}/")
            or path.name != f"{apex}.apex" or apk_variant_dir(path).parent.name != apex
            or not apk_variant_dir(path).name.startswith("android_common")
            or record["soong_product"] != PRODUCT or record["release"] != "ap3a"):
        raise ValueError("invalid upstream APEX edge")
    if set(record["sha256"]) != APEX_EXPORT:
        raise ValueError("incomplete APEX export")
    for file, value in record["sha256"].items():
        checked(directory / file, value)
    if set(record["tools"]) != set(APEX_TOOLS) or any(not re.fullmatch(r"[0-9a-f]{64}", v) for v in record["tools"].values()):
        raise ValueError("incomplete host tool provenance")
    if not valid_r8(record.get("r8_library")):
        raise ValueError("unexpected R8 library provenance")
    with zipfile.ZipFile(directory / "reference-devkey.apex") as archive:
        if not {"apex_payload.img", "apex_pubkey", "apex_manifest.pb", "AndroidManifest.xml"} <= set(archive.namelist()):
            raise ValueError("reference is not an image APEX")
    with zipfile.ZipFile(directory / "image.zip") as archive:
        names = archive.namelist()
        if (archive.testzip() is not None or len(set(names)) != len(names)
                or any(n.startswith("/") or ".." in n.split("/") for n in names)):
            raise ValueError("invalid APEX image tree")
    return record


def save_apex(tree, state, drive, apex, edge):
    if selected(state, apex) != edge or apex not in APEXES:
        raise ValueError("edge differs from selected APEX graph")
    variant = tree / edge
    variant = variant.parent
    with tempfile.TemporaryDirectory(dir=drive) as tmp:
        staged = Path(tmp) / "apex"
        staged.mkdir()
        # The r1 test keys sign this APEX. It is a structural reference for the
        # Mac rebuild and never enters a session.
        shutil.copyfile(tree / edge, staged / "reference-devkey.apex")
        pack_tree(variant / "image.apex", staged / "image.zip")
        shutil.copyfile(variant / f"{apex}.apex.unsigned.copy_commands", staged / "copy_commands")
        for name in APEX_FILES:
            shutil.copyfile(variant / name, staged / name)
        for name in ("resolved.xml", "additions.xml"):
            shutil.copyfile(state / name, staged / name)
        hashes = {p.name: digest(p) for p in staged.iterdir()}
        tools = {t: digest(tree / "out/host/linux-x86/bin" / t) for t in APEX_TOOLS}
        record = dict(kind="apex", module=apex, edge=edge, sha256=hashes, tools=tools, **provenance_record(tree, state))
        (staged / "candidate.json").write_text(json.dumps(record, indent=2) + "\n")
        inspect_apex(staged)
        final = drive / hashes["resolved.xml"] / apex / hashes["reference-devkey.apex"]
        final.parent.mkdir(parents=True, exist_ok=True)
        if final.exists():
            if inspect_apex(final) != record:
                raise ValueError("previous export differs")
        else:
            staged.rename(final)
        print(f"apex={apex} sha256={hashes['reference-devkey.apex']}")


def index(drive, resolved, lots):
    """Lot 4: one index of every export of this source manifest, checked again from Drive."""
    root = drive / digest(resolved)
    entries = []
    for directory in sorted(p for p in root.glob("*/*") if (p / "candidate.json").is_file()):
        record = inspect_apex(directory) if directory.parent.name in APEXES else inspect(directory)
        entries.append(dict(module=record["module"], path=str(directory.relative_to(drive)),
                            sha256=record["sha256"]))
    names = {e["module"] for e in entries}
    if names != set(lots) or len(entries) != len(names):
        raise ValueError(f"exports differ from the selected lots: {sorted(names ^ set(lots))}")
    out = root / "index.json"
    out.write_text(json.dumps(entries, indent=2) + "\n")
    print(f"index={out} sha256={digest(out)} exports={len(entries)}")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="command", required=True)
    r = sub.add_parser("revisions")
    for name in ("base", "resolved", "additions"):
        r.add_argument(name, type=Path)
    a = sub.add_parser("save")
    for name in ("tree", "state", "drive"):
        a.add_argument(name, type=Path)
    a.add_argument("module", choices=APPS)
    a.add_argument("edge")
    a = sub.add_parser("save-apex")
    for name in ("tree", "state", "drive"):
        a.add_argument(name, type=Path)
    a.add_argument("apex", choices=APEXES)
    a.add_argument("edge")
    v = sub.add_parser("inspect")
    v.add_argument("directory", type=Path)
    v.add_argument("--aapt2", type=Path, required=True)
    v = sub.add_parser("inspect-apex")
    v.add_argument("directory", type=Path)
    i = sub.add_parser("index")
    i.add_argument("drive", type=Path)
    i.add_argument("resolved", type=Path)
    i.add_argument("lots", nargs="+")
    args = p.parse_args()
    if args.command == "save":
        save(args.tree, args.state, args.drive, args.module, args.edge)
    elif args.command == "save-apex":
        save_apex(args.tree, args.state, args.drive, args.apex, args.edge)
    elif args.command == "inspect":
        print(json.dumps(inspect(args.directory, args.aapt2), indent=2))
    elif args.command == "inspect-apex":
        print(json.dumps(inspect_apex(args.directory), indent=2))
    elif args.command == "index":
        index(args.drive, args.resolved, args.lots)
    else:
        revisions(args.base, args.resolved, args.additions)
