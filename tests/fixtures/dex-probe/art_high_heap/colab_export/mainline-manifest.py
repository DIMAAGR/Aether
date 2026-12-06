#!/usr/bin/env python3
"""Generate a Repo manifest from the pinned Mainline and Android 15 r1 lists."""

import argparse
import base64
import copy
from pathlib import Path
import subprocess
import sys
import xml.etree.ElementTree as ET


UPSTREAM = "https://android.googlesource.com"
MASTER_ART = "2f6f603877466b3e564f1090d3dcd39bbaca1890"
ANDROID_R1 = "2f91a1ccd8a14ab34358ef141bfb1fc68d200bb4"
# Native dependencies of the pinned Bionic sources and the ART bootclasspath.
R1_DEPENDENCIES = {
    "external/arm-optimized-routines",
    "external/gwp_asan",
    "external/jemalloc_new",
    "external/scudo",
    "external/icu",
    "packages/modules/RuntimeI18n",
}


def load_manifest(revision):
    url = f"{UPSTREAM}/platform/manifest/+/{revision}/default.xml?format=TEXT"
    document = subprocess.check_output(
        ["curl", "-fsSL", "--retry", "3", "--max-time", "60", url]
    )
    return ET.fromstring(base64.b64decode(document))


def projects(manifest):
    return {p.get("path", p.get("name")): p for p in manifest.findall("project")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("extra", nargs="*", help="specific project paths from r1")
    args = parser.parse_args()
    mainline = projects(load_manifest(MASTER_ART))
    r1 = load_manifest(ANDROID_R1)
    platform = projects(r1)
    shared = {
        path for path in mainline.keys() & platform.keys()
        if mainline[path].get("name") == platform[path].get("name")
    }
    if len(shared) != 228 or r1.find("default").get("revision") != "refs/tags/android-15.0.0_r1":
        parser.error("unexpected upstream manifest contents")
    locked_sources = {
        line.split()[1]
        for line in Path(__file__).with_name("sources.lock").read_text().splitlines()
        if line and not line.startswith("#")
    }
    required = locked_sources | R1_DEPENDENCIES | {"libcore"} | set(args.extra)
    for path in sorted(required):
        if path not in platform:
            parser.error(f"path absent from android-15.0.0_r1: {path}")

    selected = (shared - {"prebuilts/bazel/darwin-x86_64"}) | required
    reduced = ET.Element("manifest")
    reduced.append(ET.Comment(f"ART project list {MASTER_ART}; revisions and entries {ANDROID_R1}"))
    remote = copy.deepcopy(r1.find("remote"))
    remote.set("fetch", UPSTREAM)
    reduced.append(remote)
    default = copy.deepcopy(r1.find("default"))
    default.set("sync-j", "2")
    reduced.append(default)
    for path, project in platform.items():
        if path in selected:
            reduced.append(project)
    ET.indent(reduced, space="  ")
    ET.ElementTree(reduced).write(sys.stdout.buffer, encoding="utf-8", xml_declaration=True)
    print(f"Repo manifest: {len(selected)} projects", file=sys.stderr)


if __name__ == "__main__":
    main()
