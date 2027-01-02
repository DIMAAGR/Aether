"""Build and unpack a content-addressed, offline QuickCore base for Aether."""
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import sys
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[2]
PIN = Path(__file__).with_name("runtime.sha256")
PREFIXES = (
    "essentials/android/", "essentials/art/", "essentials/assets/", "essentials/bionic/",
    "essentials/framework/", "essentials/graphics/", "essentials/properties/",
    "target/android-runtime/", "target/m05-aosp-profile/", "target/m05-media/", "target/m05-ndk/",
    "target/m05-window-manager/", "target/m07-modules/", "target/store/apex/",
    "target/store/sha256/", "host/angle/", "host/java/", "notices/",
)
# Paths in previously pinned bases. Only complete directory components move.
LEGACY_ROOTS = {
    "target/m05-aosp-profile": "essentials/android/aosp-profile",
    "target/m05-window-manager/layer-profile": "essentials/android/window-manager/layer-profile",
    "target/m05-media": "essentials/android/media",
    "target/m05-ndk": "essentials/android/ndk",
    "target/m07-modules": "essentials/android/modules",
    "target/android-runtime": "essentials/android/runtime",
    "target/store/apex": "essentials/android/store/apex",
    "target/store/sha256": "essentials/android/store/sha256",
}
REQUIRED = (
    "host/java/bin/java", "host/java/lib/modules", "host/apksigner.jar",
    "host/angle/libEGL.dylib", "host/angle/libGLESv2.dylib",
    "essentials/graphics/angle_display", "essentials/android/uapi/source/check-policy",
    "essentials/android/property-snapshot/manifest.txt", "essentials/assets/assets-clock/framework.jar",
    "essentials/android/window-manager/layer-profile/manifest.txt",
    # Read only while an app opens (AET-184). Without one, no app gets a frame.
    "essentials/art/upstream/linker64", "essentials/framework/aether-framework-launch",
    "essentials/framework/visual-worker-v11/classes.dex", "essentials/android/media/android.hardware.tv.tuner-V2-ndk.so",
    "essentials/android/media/libasyncio.so", "essentials/android/media/libmedia_jni.so",
    "essentials/android/media/libmediadrmmetrics_consumer.so", "essentials/android/media/libmediadrmmetrics_full.so",
    "essentials/android/media/libmtp.so", "essentials/android/media/libprotobuf-cpp-full.so",
    "essentials/android/media/libsonivox.so", "essentials/android/media/libsoundpool.so",
    "notices/build-tools.txt", "notices/emulator.txt", "notices/system-image.txt", "notices/SOURCES.txt",
)


def valid(name):
    p = PurePosixPath(name)
    if (str(p) != name or p.is_absolute() or ".." in p.parts or "\\" in name
            or not (name.startswith(PREFIXES) or name == "host/apksigner.jar")
            or set(p.parts) & {"tests", "probes", "apps", "volumes", "references", ".git"}
            or p.name.startswith((".", "m03-")) or "probe" in p.name.lower()
            or p.suffix.lower() in {".key", ".p8", ".p12", ".jks", ".log", ".py", ".rs", ".sh"}):
        raise ValueError(f"unexpected runtime entry: {name}")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def checksum(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def freeze(source, output):
    # The source must already be an isolated export, never the whole checkout.
    if not all((source / path).is_file() for path in REQUIRED):
        raise ValueError("incomplete runtime")
    entries = {}
    written = set()
    with ZipFile(output, "x", ZIP_DEFLATED, compresslevel=6) as archive:
        for f in sorted(source.rglob("*")):
            name = f.relative_to(source).as_posix()
            if f.is_symlink():
                raise ValueError(name)
            if f.is_dir():
                if not any(f.iterdir()):
                    valid(name)
                    entries[name] = None
                continue
            valid(name)
            if not f.is_file():
                raise ValueError(name)
            data = f.read_bytes()
            sha = digest(data)
            if name.startswith(("target/store/sha256/", "essentials/android/store/sha256/")) and f.name != sha:
                raise ValueError(name)
            entries[name] = [sha, bool(f.stat().st_mode & 0o111)]
            if sha not in written:
                archive.writestr(sha, data)
                written.add(sha)
        archive.writestr("index.json", json.dumps(entries, sort_keys=True))
    print(len(entries), "paths,", len(written), "objects,", checksum(output))


def restored_entries(pairs):
    """Reject duplicate keys and mixed roots before writing any archive entry."""
    entries = {}
    sources = {}
    for name, item in pairs:
        valid(name)
        for old, current in LEGACY_ROOTS.items():
            if name == old or name.startswith(old + "/"):
                source = old
                name = current + name[len(old):]
            elif name == current or name.startswith(current + "/"):
                source = current
            else:
                continue
            if sources.setdefault(current, source) != source:
                raise ValueError(f"runtime directory collision: {current}")
            if name == current and item is not None:
                raise ValueError(f"expected runtime directory: {current}")
            break
        if name in entries:
            raise ValueError(f"runtime entry collision: {name}")
        entries[name] = item
    return entries


def unpack(archive, dest):
    if checksum(archive) != PIN.read_text().strip():
        raise ValueError("runtime archive digest mismatch")
    dest.mkdir()
    with ZipFile(archive) as z:
        entries = json.loads(z.read("index.json"), object_pairs_hook=restored_entries)
        for name, item in entries.items():
            path = dest / name
            if item is None:
                path.mkdir(parents=True, exist_ok=True)
                continue
            sha, executable = item
            data = z.read(sha)
            if digest(data) != sha or (name.startswith("essentials/android/store/sha256/") and path.name != sha):
                raise ValueError(name)
            path.parent.mkdir(parents=True, exist_ok=True)
            # Independent inodes. The runtime rejects hard links to private files.
            with path.open("xb") as f:
                f.write(data)
            # The runtime refuses a stored asset that anyone may write. It clones
            # the other files into a session and completes them there.
            mode = 0o755 if executable else 0o644
            path.chmod(mode & 0o555 if name.startswith("essentials/android/store/") else mode)


def extend(archive, work, output, *names):
    """A new base: the pinned one and these files of the checkout."""
    unpack(archive, work)
    for name in map(str, names):
        valid(name)
        (work / name).parent.mkdir(parents=True, exist_ok=True)
        (work / name).write_bytes((ROOT / name).read_bytes())
        (work / name).chmod((ROOT / name).stat().st_mode & 0o777)
    freeze(work, output)


def restore(archive, dest, window):
    unpack(archive, dest)
    for name in REQUIRED:
        if not (dest / name).is_file():
            raise ValueError(name)
    config = dest / "config"
    config.mkdir()
    for name in ("installd/plat_seapp_contexts", "aosp-profile/apex-tools/identities.tsv"):
        (config / Path(name).name).write_bytes((ROOT / "tests/fixtures" / name).read_bytes())
    view = dest / "host/aether-window"
    view.write_bytes(window.read_bytes())
    view.chmod(0o755)
    # Next to the window in the same build, and opened by it.
    (dest / "host/aether-web.dylib").write_bytes((window.parent / "aether-web.dylib").read_bytes())


if __name__ == "__main__":
    action, *args = sys.argv[1:]
    {"freeze": freeze, "extend": extend, "restore": restore}[action](*map(Path, args))
