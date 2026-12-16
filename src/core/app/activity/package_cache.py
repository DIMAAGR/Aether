"""Preserve source directory metadata for verified, unchanged platform APKs."""
from contextlib import ExitStack
import hashlib
import os
from pathlib import Path
import stat

PROFILE = "1ce6380c7efeecfc6ae7c22be1634b994e7c54c814e341646bae3dcfe21dd662"
VERSION = "63ba151acd04f3de1b4002feb8c2ef0bbbcbf66f"
PINS = Path(__file__).with_suffix(".lock")


def private_cache(stack, volume):
    parent = None
    for component in (volume, "system", "package_cache", VERSION):
        parent = os.open(component, os.O_RDONLY | os.O_NOFOLLOW | os.O_DIRECTORY, dir_fd=parent)
        stack.callback(os.close, parent)
        info = os.fstat(parent)
        if info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode) != 0o700:
            raise PermissionError("unexpected package cache owner or mode")
    return parent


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
