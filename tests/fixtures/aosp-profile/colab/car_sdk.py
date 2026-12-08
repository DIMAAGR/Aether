"""Expose the public API 35 Car SDK to the M05 unbundled build."""
import argparse
import base64
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
import xml.etree.ElementTree as ET

CAR = "packages/services/Car"
CAR_REV = "eddd1b5e71510b8e4ab14f386203db2d936d856e"
MODULE = "aether_m05_car_sdk"
JAR = "android.car.jar"
SHA256 = "8413c2a04b0ba302d169660d5e32bdef62053e4f94b71a7cdf5d5117290b1c71"
REVISION = "f40140c79226b1a491c5c76c12c532a3e688418e"
SDK_PATH = f"android-35/optional/{JAR}"
SOURCE = f"https://android.googlesource.com/platform/prebuilts/fullsdk/platforms/+/{REVISION}/{SDK_PATH}"
BLUEPRINT = Path(__file__).with_name("car_sdk.bp")
MARKER = b"Aether M05: use the pinned public Car SDK for compilation.\n"
UI_AAR = "prebuilts/sdk/current/aaos-libs/car-ui-lib.aar"


def provenance():
    return dict(source=SOURCE, sha256=SHA256, blueprint_sha256=hashlib.sha256(BLUEPRINT.read_bytes()).hexdigest())


def verify_jar(data):
    if hashlib.sha256(data).hexdigest() != SHA256:
        raise ValueError("unexpected public API 35 android.car.jar")


def sdk_bytes():
    for key in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        if os.environ.get(key):
            candidate = Path(os.environ[key]) / "platforms" / SDK_PATH
            if candidate.is_file():
                data = candidate.read_bytes()
                if hashlib.sha256(data).hexdigest() == SHA256:
                    return data
    encoded = subprocess.check_output(["curl", "-fsSL", "--retry", "3", "--max-time", "60", SOURCE + "?format=TEXT"])
    return base64.b64decode(encoded.strip(), validate=True)


def prepare(tree, resolved, get_jar=sdk_bytes):
    # The parent build.sh holds the workspace flock throughout preparation and Soong.
    projects = {p.get("path", p.get("name")): p for p in ET.parse(resolved).getroot().findall("project")}
    car = tree / CAR
    if CAR in projects:
        if projects[CAR].get("revision") != CAR_REV or not car.is_dir() or car.is_symlink():
            raise ValueError("unexpected synchronized Car checkout")
        marker = car / ".find-ignore"
        if marker.is_symlink() or (marker.exists() and marker.read_bytes() != MARKER):
            raise ValueError("foreign Car finder marker")
    elif car.exists() or car.is_symlink():
        raise ValueError("untracked Car checkout outside resolved manifest")
    dest = tree / MODULE
    if dest.exists() or dest.is_symlink():
        if dest.is_symlink() or {p.name for p in dest.iterdir()} != {"Android.bp", JAR}:
            raise ValueError("unexpected Car SDK module directory")
        for p in dest.iterdir():
            if p.is_symlink() or not p.is_file():
                raise ValueError("unexpected Car SDK module input")
        if (dest / "Android.bp").read_bytes() != BLUEPRINT.read_bytes():
            raise ValueError("modified Car SDK blueprint")
        verify_jar((dest / JAR).read_bytes())
    else:
        data = get_jar()
        verify_jar(data)
        # Stage outside the scanned source tree. Publish both inputs together.
        with tempfile.TemporaryDirectory(dir=tree.parent) as tmp:
            staged = Path(tmp) / MODULE
            staged.mkdir()
            (staged / JAR).write_bytes(data)
            (staged / "Android.bp").write_bytes(BLUEPRINT.read_bytes())
            staged.rename(dest)
    if CAR in projects and not marker.exists():
        # Atomic with respect to interruption, including between module and marker publication.
        with tempfile.TemporaryDirectory(dir=tree.parent) as tmp:
            staged_marker = Path(tmp) / "marker"
            staged_marker.write_bytes(MARKER)
            os.link(staged_marker, marker)
    print(f"Car SDK {SHA256}; synchronized Car checkout retained={CAR in projects}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tree", type=Path)
    parser.add_argument("resolved", type=Path)
    args = parser.parse_args()
    prepare(args.tree, args.resolved)
