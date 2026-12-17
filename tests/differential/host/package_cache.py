"""Preserve source directory metadata for verified, unchanged platform APKs."""
from contextlib import ExitStack
import hashlib
import runpy
import os
from pathlib import Path
import stat

PROFILE = "1ce6380c7efeecfc6ae7c22be1634b994e7c54c814e341646bae3dcfe21dd662"
VERSION = "63ba151acd04f3de1b4002feb8c2ef0bbbcbf66f"
FRAMEWORK_CACHE = ("framework-res.apk-16-1571809725", "b57495e1b1b14fa2ed1d2635119bf0a8e04aaca42bc732356e5971c17ea3f47a")
PINS = Path(__file__).resolve().parents[3] / "src/core/app/activity/package_cache.lock"


def private_cache(stack, volume):
    parent = None
    for component in (volume, "system", "package_cache", VERSION):
        parent = os.open(component, os.O_RDONLY | os.O_NOFOLLOW | os.O_DIRECTORY, dir_fd=parent)
        stack.callback(os.close, parent)
        info = os.fstat(parent)
        if info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode) != 0o700:
            raise PermissionError("unexpected package cache owner or mode")
    return parent


def matches(cache, name, expected, modified):
    fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=cache)
    try:
        info = os.fstat(fd)
        if (not stat.S_ISREG(info.st_mode) or info.st_nlink != 1 or info.st_uid != os.getuid()
                or stat.S_IMODE(info.st_mode) != 0o600 or not 0 < info.st_size <= 1024*1024
                or info.st_mtime_ns // 10**9 <= modified // 10**9):
            return False
        if hashlib.sha256(os.read(fd, info.st_size + 1)).hexdigest() != expected:
            return False
    finally:
        os.close(fd)
    return True


def framework_cached(volume, profile):
    if profile.name != "5f2e4511fb96a7293c3745e8af633388fa78a381e6a4b6eeb6f049e9bed6be17":
        return False
    with ExitStack() as stack:
        try:
            cache = private_cache(stack, volume)
            apk = profile / "system/framework/framework-res.apk"
            return matches(cache, *FRAMEWORK_CACHE, apk.stat().st_mtime_ns)
        except FileNotFoundError:
            return False


def eligible(cache, name, expected, source, projected, digest):
    # Only a one-file, fixed system package is eligible. Never use the parent
    # timestamp alone. The file can finish writing after its parent changed.
    for apk in (source, projected):
        if (apk.parent.is_symlink() or list(apk.parent.iterdir()) != [apk]
                or not stat.S_ISREG(apk.lstat().st_mode)):
            return False
    modified = max(source.parent.stat().st_mtime_ns, source.stat().st_mtime_ns)
    if hashlib.sha256(projected.read_bytes()).hexdigest() != digest:
        raise ValueError("changed platform package projection")
    if not matches(cache, name, expected, modified):
        return False
    # The supervisor holds the environment lock. Only the private snapshot
    # changes. PackageCacher still checks freshness, parser flags and path.
    os.utime(projected.parent, ns=(projected.parent.stat().st_atime_ns, modified),
             follow_symlinks=False)
    return True


def preserve(volume, snapshot, profile, packages):
    if profile.name != PROFILE:
        return 0
    count = 0
    with ExitStack() as stack:
        try:
            cache = private_cache(stack, volume)
        except FileNotFoundError:
            return 0
        for row in PINS.read_text().splitlines():
            relative, digest, name, expected = row.split()
            if packages.get(relative) != digest or Path(name).name != name:
                continue
            try:
                count += eligible(cache, name, expected, profile / relative, snapshot / relative, digest)
            except FileNotFoundError:
                continue
    return count


def settings_measurement(data):
    # Mirror the descriptor recorded by IntegrityEnvironment. The guest's
    # independent Rust verification still gates every protected read.
    descriptor = bytearray(256)
    descriptor[:3] = bytes((1, 1, 12))
    descriptor[8:16] = len(data).to_bytes(8, "little")
    level = data
    while level:
        level = b"".join(hashlib.sha256(level[i:i+4096].ljust(4096, b"\0")).digest()
                         for i in range(0, len(level), 4096))
        if len(level) == 32:
            descriptor[16:48] = level
            break
    return hashlib.sha256(descriptor).hexdigest()


def framework_unchanged(store, record, profile):
    """Predict certificate collection from the previous sealed settings, before launch."""
    digest, inode, _ = record
    fd = os.open(store / "objects" / ("b-" + digest), os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as stream:
        info = os.fstat(fd)
        if not stat.S_ISREG(info.st_mode) or info.st_ino != inode or info.st_size > 1024*1024:
            raise ValueError("unexpected package settings type")
        data = stream.read(info.st_size + 1)
    if len(data) != info.st_size or settings_measurement(data) != digest:
        raise ValueError("package settings digest mismatch")
    reader = runpy.run_path(str(Path(__file__).with_name("binary_xml.py")))["named_records"]
    fields = reader(data, b"package", b"packages")[b"android"]
    path = "system/framework/framework-res.apk"
    if fields[b"codePath"] != (2, ("/" + path).encode()):
        raise ValueError("unexpected platform package path")
    millis = (profile / path).stat().st_mtime_ns // 1_000_000
    return fields[b"ft"] == (9, millis.to_bytes(8, "big"))
