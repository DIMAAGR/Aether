#!/usr/bin/env python3
"""Persist or inspect unsigned fixture candidates. No signing capability."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import tempfile
import subprocess
import xml.etree.ElementTree as ET
import zipfile

from inputs import APPS, BASE_MANIFEST, apk_variant_dir, checked
from car_sdk import provenance
from workspace import PRODUCT, SYSTEM_SDK, load_baselines, load_pruned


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


PACKAGES = {"PermissionController": "com.android.permissioncontroller", "ExtServices-tplus": "android.ext.services",
            "SdkSandbox": "com.android.sdksandbox", "SafetyCenterResources": "com.android.safetycenter.resources"}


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
    source, apex = APPS[app]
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


def save(tree, state, drive, app, edge):
    if dict(line.split("\t") for line in (state / "edges.tsv").read_text().splitlines()).get(app) != edge:
        raise ValueError("edge differs from selected APEX graph")
    with tempfile.TemporaryDirectory(dir=drive) as tmp:
        staged = Path(tmp) / "candidate"
        staged.mkdir()
        shutil.copyfile(tree / edge, staged / "candidate.apk")
        for name in ("resolved.xml", "additions.xml"):
            shutil.copyfile(state / name, staged / name)
        hashes = {p.name: digest(p) for p in staged.iterdir()}
        record = dict(module=app, edge=edge, apex=APPS[app][1], release="ap3a", sha256=hashes,
                      car_compile_sdk=provenance(), soong_product=PRODUCT,
                      system_sdk_sha256=digest(tree / SYSTEM_SDK), find_ignore=sorted(load_pruned(state)),
                      lint_baselines={k: v[1] for k, v in sorted(load_baselines(state).items())})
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
    v = sub.add_parser("inspect")
    v.add_argument("directory", type=Path)
    v.add_argument("--aapt2", type=Path, required=True)
    args = p.parse_args()
    if args.command == "save":
        save(args.tree, args.state, args.drive, args.module, args.edge)
    elif args.command == "inspect":
        print(json.dumps(inspect(args.directory, args.aapt2), indent=2))
    else:
        revisions(args.base, args.resolved, args.additions)
