"""Prepare the six original UI sounds for the managed reference (AET-153).

Read only the selected product partition files. Store verified bytes locally;
the recipe grants no guest path, decoder, player, or output device.
"""
from pathlib import Path
import os
import re
import runpy
import stat
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PROFILE = "5f2e4511fb96a7293c3745e8af633388fa78a381e6a4b6eeb6f049e9bed6be17"
FRAMEWORK_SHA256 = "3e20b77d0299136c6a02f6877f32ff57c4483bc7954abcccf2c1dea006c19a5d"
GUEST_DIRECTORY = "/product/media/audio/ui/"
# The reference.lock image has one linear product extent at sector 2185216
# relative to the GPT super partition (sector 4096, 512-byte sectors).
PRODUCT_OFFSET = (4096 + 2185216) * 512
MAX_COMPRESSED_BYTES = 38850
ARTIFACTS = runpy.run_path(str(ROOT / "tests/support/artifacts.py"))
sha256_file = ARTIFACTS["sha256_file"]


def read_manifest(path, names):
    rows = {}
    for row in path.read_text().splitlines():
        digest, size, guest = row.split()
        name = guest.removeprefix(GUEST_DIRECTORY)
        if (guest != GUEST_DIRECTORY + name or name not in names or guest in rows
                or not re.fullmatch(r"[0-9a-f]{64}", digest)
                or not 0 < int(size) <= MAX_COMPRESSED_BYTES):
            raise ValueError(f"invalid sound asset: {guest}")
        rows[guest] = (digest, int(size))
    if {GUEST_DIRECTORY + name for name in names} != rows.keys():
        raise ValueError("sound asset inventory differs from framework XML")
    if sum(size for _, size in rows.values()) != MAX_COMPRESSED_BYTES:
        raise ValueError("sound asset byte count changed")
    return rows


def verify_object(path, digest, size):
    metadata = path.lstat()
    if (not stat.S_ISREG(metadata.st_mode) or stat.S_IMODE(metadata.st_mode) != 0o444
            or metadata.st_size != size or sha256_file(path) != digest):
        raise ValueError(f"invalid stored sound asset: {digest}")


def framework_assets(sdk):
    archive = ROOT / "essentials/android/aosp-profile" / PROFILE / "system/framework/framework-res.apk"
    if sha256_file(archive) != FRAMEWORK_SHA256:
        raise ValueError("reference framework resources changed")
    xml = subprocess.check_output([
        sdk / "build-tools/35.0.0/aapt2", "dump", "xmltree", "--file",
        "res/xml/audio_assets.xml", archive,
    ], text=True)
    names = {"Effect_Tick.ogg"}
    names.update(re.findall(r'^\s*A: file="([a-zA-Z_]+\.ogg)"', xml, re.MULTILINE))
    if len(names) != 6:
        raise ValueError("unexpected number of reference sounds")
    return names


def main():
    sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
    image = sdk / "system-images/android-35/google_apis_ps16k/arm64-v8a/system.img"
    expected = dict(line.split("=", 1) for line in (HERE / "reference.lock").read_text().splitlines()
                    if line.startswith("sha256_"))
    if sha256_file(image) != expected["sha256_system.img"]:
        raise ValueError("reference system image changed")
    rows = read_manifest(HERE / "soundpool-assets.lock", framework_assets(sdk))
    debugfs = os.environ.get("AETHER_DEBUGFS", "/opt/homebrew/opt/e2fsprogs/sbin/debugfs")
    store = ARTIFACTS["Store"]()

    def read(command, cwd=ROOT):
        return subprocess.check_output([debugfs, "-R", command, str(image) + f"?offset={PRODUCT_OFFSET}"],
                                       cwd=cwd, text=True)

    def check_node(path, kind, mode, size=None):
        metadata = read("stat " + path)
        if (f"Type: {kind}" not in metadata or f"Mode:  {mode}" not in metadata
                or not re.search(r"User:\s+0\s+Group:\s+0\s", metadata)
                or 'security.selinux (26) = "u:object_r:system_file:s0\\000"' not in metadata
                or (size is not None and not re.search(rf"\bSize:\s+{size}\b", metadata))):
            raise ValueError(f"sound asset metadata changed: {path}")

    for directory in ("/media", "/media/audio", "/media/audio/ui"):
        check_node(directory, "directory", "0755")
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
        staging = Path(tmp)
        for guest, (digest, size) in rows.items():
            path = guest.removeprefix("/product")
            check_node(path, "regular", "0644", size)
            name = Path(path).name
            source = staging / name
            read(f"dump {path} {name}", staging)
            if not source.is_file() or source.stat().st_size != size or sha256_file(source) != digest:
                raise ValueError(f"sound asset bytes changed: {guest}")
        # Check the complete inventory before introducing any object. Existing
        # objects must agree with the authenticated source even on repeated runs.
        for digest, size in rows.values():
            destination = store.object_path(digest)
            if os.path.lexists(destination):
                verify_object(destination, digest, size)
        for guest, (digest, size) in rows.items():
            destination = store.object_path(digest)
            if not os.path.lexists(destination):
                store.put(staging / Path(guest).name, expected=digest, allow_copy=False)
            verify_object(destination, digest, size)
            print(f"{digest} {size} {guest}")
    print(f"{len(rows)} inputs, {sum(size for _, size in rows.values())} logical bytes")


if __name__ == "__main__":
    main()
