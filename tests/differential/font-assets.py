"""Read the pinned API 35 system partition directly. Never copy the full image."""
from pathlib import Path
import os
import re
import runpy
import subprocess
import tempfile

here = Path(__file__).resolve().parent
root = here.parents[1]
artifacts = runpy.run_path(str(root / "tests/support/artifacts.py"))
store = artifacts["Store"]()
sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
image = sdk / "system-images/android-35/google_apis_ps16k/arm64-v8a/system.img"
debugfs = os.environ.get("AETHER_DEBUGFS", "/opt/homebrew/opt/e2fsprogs/sbin/debugfs")
lock = here / "font-assets.lock"
expected = dict(line.split("=", 1) for line in (here / "reference.lock").read_text().splitlines()
                if line.startswith("sha256_"))
if artifacts["sha256_file"](image) != expected["sha256_system.img"]:
    raise ValueError("reference system image changed")


def read(command, cwd=root):
    # GPT and super offsets pinned by fixtures/aosp-profile/audit/run.sh.
    return subprocess.check_output([debugfs, "-R", command, str(image) + "?offset=3145728"],
                                   cwd=cwd, text=True)


rows = {}
for base in ("/system/fonts", "/system/etc"):
    for entry in read("ls -p " + base).splitlines():
        if not entry:
            continue
        _, inode, mode, uid, gid, name, size, _ = entry.split("/")
        if base.endswith("etc") and name not in ("fonts.xml", "font_fallback.xml"):
            continue
        if name in (".", ".."):
            continue
        # Legacy aliases are not regular font data. Do not follow links.
        if mode == "120644" and name in ("DroidSans.ttf", "DroidSans-Bold.ttf"):
            continue
        if (mode, uid, gid) != ("100644", "0", "0") or not re.fullmatch(r"[\w+.@-]+", name):
            raise ValueError(entry)
        rows[base + "/" + name] = int(size)
if len(rows) != 208:
    raise ValueError("unexpected number of system fonts or configs")
pinned = {}
for line in lock.read_text().splitlines():
    digest, size, path = line.split()
    if rows.get(path) != int(size) or path in pinned:
        raise ValueError(path)
    pinned[path] = digest
if pinned.keys() != rows.keys():
    raise ValueError("font inventory changed")
manifest = []
with tempfile.TemporaryDirectory(dir=root / "target") as tmp:
    for path, size in sorted(rows.items()):
        digest = pinned[path]
        if not store.object_path(digest).exists():
            source = Path(tmp) / "asset"
            read("dump " + path + " asset", tmp)
            if source.stat().st_size != size:
                raise ValueError(path)
            digest = store.put(source, expected=digest, allow_copy=False)
            source.unlink()
        if artifacts["sha256_file"](store.object_path(digest)) != digest:
            raise ValueError(path)
        manifest.append(f"{digest} {size} {path}\n")
if lock.read_text() != "".join(manifest):
    raise ValueError("font asset mismatch")
print(f"{len(rows)} inputs, {sum(rows.values())} logical bytes")
