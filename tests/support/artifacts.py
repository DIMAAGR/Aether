#!/usr/bin/env python3
"""Shared artifact store of the Aether fixtures and differential harnesses.

Immutable objects live in target/store/sha256/<aa>/<sha256>, mode 0444, named
by their content. Consumers receive them as APFS clones (clonefile(2)): each
clone is an independent inode with st_nlink 1, and a write to it diverges
copy-on-write without reaching the object or another session. Where cloning is
unavailable (another volume or filesystem, or AETHER_ARTIFACTS_NO_CLONE=1) the
same operations fall back to a physical copy with the same bytes and metadata;
only the space differs, and the fallback is reported on stderr. Deduplication
and compression never fall back: they only proceed when they need no extra
space for data.

Commands:
  clone SRC DST                  clone a file or directory tree; DST must not exist
  put FILE [--expect SHA]        store FILE and print its digest
  materialize SHA DST [--mode M] clone a stored object to DST
  checkout --url U --rev R [--branch B] [--sparse P ...] DST
                                 clone a verified Git checkout from the store
  adopt --url U --rev R SRC      register an existing verified checkout
  measure PATH...                logical, allocated and physical bytes
  dedup --scan ROOT --apply DIR... [--dry-run] [--settle S] [--journal F]
                                 replace identical copies with clones of store objects
  compress DIR [--older-than D] [--dry-run] [--journal F]
                                 apply APFS transparent compression in place
"""
import argparse
import ctypes
import ctypes.util
import errno
import fcntl
import fnmatch
import hashlib
import json
import os
from pathlib import Path
import secrets
import shutil
import stat
import struct
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
STORE = Path(os.environ.get("AETHER_STORE", ROOT / "target/store"))
TEMP_PREFIX = ".aether-artifact-"
CLONE_NOFOLLOW = 0x1
F_LOG2PHYS_EXT = 65
UF_COMPRESSED = 0x20
IMMUTABLE_FLAGS = stat.UF_IMMUTABLE | stat.UF_APPEND | stat.SF_IMMUTABLE | stat.SF_APPEND
XATTR_NOFOLLOW = 0x1
FALLBACK_ERRNOS = {errno.ENOTSUP, errno.EOPNOTSUPP, errno.EXDEV, errno.ENOSYS}
CHUNK = 1 << 20

_libc = ctypes.CDLL(ctypes.util.find_library("c"), use_errno=True) if sys.platform == "darwin" else None
if _libc is not None:
    _cp, _vp, _sz = ctypes.c_char_p, ctypes.c_void_p, ctypes.c_size_t
    for _name, _args, _ret in (
        ("clonefile", [_cp, _cp, ctypes.c_uint32], ctypes.c_int),
        ("listxattr", [_cp, _vp, _sz, ctypes.c_int], ctypes.c_ssize_t),
        ("getxattr", [_cp, _cp, _vp, _sz, ctypes.c_uint32, ctypes.c_int], ctypes.c_ssize_t),
        ("setxattr", [_cp, _cp, _vp, _sz, ctypes.c_uint32, ctypes.c_int], ctypes.c_int),
        ("removexattr", [_cp, _cp, ctypes.c_int], ctypes.c_int),
    ):
        getattr(_libc, _name).argtypes = _args
        getattr(_libc, _name).restype = _ret
_fallback_reported = False


class ArtifactError(Exception):
    pass


def require(condition, message):
    if not condition:
        raise ArtifactError(message)


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(CHUNK), b""):
            digest.update(block)
    return digest.hexdigest()


def _temp(directory):
    return Path(directory) / f"{TEMP_PREFIX}{os.getpid()}-{secrets.token_hex(6)}"


def _clonefile(src, dst):
    """clonefile(2) without following a final symlink. Returns 0 or an errno."""
    if _libc is None or os.environ.get("AETHER_ARTIFACTS_NO_CLONE") == "1":
        return errno.ENOTSUP
    if _libc.clonefile(os.fsencode(src), os.fsencode(dst), CLONE_NOFOLLOW) == 0:
        return 0
    return ctypes.get_errno()


def _report_fallback(code, src):
    global _fallback_reported
    if not _fallback_reported:
        print(f"artifacts: clonefile indisponível ({errno.errorcode.get(code, code)}) para {src}; "
              "cópia física", file=sys.stderr)
        _fallback_reported = True


def clone(src, dst, *, allow_copy=True):
    """Clone SRC (file, symlink or tree) to DST, which must not exist.

    Returns "clone" or "copy". The copy keeps the bytes, modes, timestamps and
    symlinks of a clone.
    """
    src, dst = Path(src), Path(dst)
    require(not os.path.lexists(dst), f"destino já existe: {dst}")
    dst.parent.mkdir(parents=True, exist_ok=True)
    code = _clonefile(src, dst)
    if code == 0:
        return "clone"
    if code not in FALLBACK_ERRNOS or not allow_copy:
        raise OSError(code, os.strerror(code), str(src))
    _report_fallback(code, src)
    if src.is_dir() and not src.is_symlink():
        shutil.copytree(src, dst, symlinks=True)
    else:
        shutil.copy2(src, dst, follow_symlinks=False)
    return "copy"


def replace_file(src, dst):
    """shutil.copyfile semantics through a clone: DST gets the bytes of SRC.

    An existing DST keeps its mode; a new one gets 0666 minus the umask. The
    modification time is the current time, as with copyfile. The replacement is
    an atomic rename, so readers see the old or the new content.
    """
    src, dst = Path(src), Path(dst)
    if dst.exists():
        mode = stat.S_IMODE(dst.stat().st_mode)
    else:
        umask = os.umask(0)
        os.umask(umask)
        mode = 0o666 & ~umask
    tmp = _temp(dst.parent)
    method = clone(src, tmp)
    try:
        os.chmod(tmp, mode)
        os.utime(tmp, None)
        os.replace(tmp, dst)
    except BaseException:
        tmp.unlink(missing_ok=True)
        raise
    return method


def _link_excl(tmp, dst):
    """Publish TMP at DST only if DST does not exist, leaving st_nlink 1."""
    try:
        os.link(tmp, dst)
    finally:
        os.unlink(tmp)


def physical_address(path, offset=0):
    """Device offset of the extent holding OFFSET, or None."""
    if sys.platform != "darwin":
        return None
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
    except OSError:
        return None
    try:
        out = fcntl.fcntl(fd, F_LOG2PHYS_EXT, struct.pack("=Iqq", 0, CHUNK, offset))
        return struct.unpack("=Iqq", out)[2]
    except OSError:
        return None
    finally:
        os.close(fd)


def shares_blocks(a, b, size):
    """True when A and B start and end on the same physical blocks (clones)."""
    first = physical_address(a)
    if first is None or first != physical_address(b):
        return False
    last = max(0, size - 1) & ~4095
    return physical_address(a, last) == physical_address(b, last)


# Extended attributes (macOS has no os.*xattr).
def _xattr_names(path):
    if _libc is None:
        return []
    p = os.fsencode(path)
    size = _libc.listxattr(p, None, 0, XATTR_NOFOLLOW)
    if size <= 0:
        return []
    buf = ctypes.create_string_buffer(size)
    size = _libc.listxattr(p, buf, size, XATTR_NOFOLLOW)
    return [n for n in buf.raw[:size].split(b"\0") if n]


def xattrs(path):
    result = {}
    p = os.fsencode(path)
    for name in _xattr_names(path):
        size = _libc.getxattr(p, name, None, 0, 0, XATTR_NOFOLLOW)
        buf = ctypes.create_string_buffer(max(size, 1))
        size = _libc.getxattr(p, name, buf, max(size, 0), 0, XATTR_NOFOLLOW)
        result[name] = buf.raw[:max(size, 0)]
    return result


def _set_xattrs(path, wanted):
    p = os.fsencode(path)
    for name in _xattr_names(path):
        if name not in wanted:
            _libc.removexattr(p, name, XATTR_NOFOLLOW)
    for name, value in wanted.items():
        _libc.setxattr(p, name, value, len(value), 0, XATTR_NOFOLLOW)
    return xattrs(path) == wanted


class Store:
    def __init__(self, root=STORE):
        self.root = Path(root)
        self.objects = self.root / "sha256"
        self.trees = self.root / "git"
        self.tmp = self.root / "tmp"

    def object_path(self, digest):
        require(len(digest) == 64 and all(c in "0123456789abcdef" for c in digest), f"digest inválido: {digest}")
        return self.objects / digest[:2] / digest

    def put(self, path, expected=None, *, allow_copy=True):
        """Store the bytes of PATH. The digest is taken from the stored clone."""
        self.tmp.mkdir(parents=True, exist_ok=True)
        tmp = _temp(self.tmp)
        clone(path, tmp, allow_copy=allow_copy)
        try:
            require(tmp.is_file() and not tmp.is_symlink(), f"só arquivos regulares entram no armazém: {path}")
            digest = sha256_file(tmp)
            require(expected is None or digest == expected, f"SHA-256 divergente: {path}: {digest}")
            _set_xattrs(tmp, {})
            os.chmod(tmp, 0o444)
            final = self.object_path(digest)
            final.parent.mkdir(parents=True, exist_ok=True)
            if final.exists():
                require(final.stat().st_size == tmp.stat().st_size, f"objeto corrompido: {final}")
                tmp.unlink()
            else:
                os.rename(tmp, final)
            return digest
        except BaseException:
            tmp.unlink(missing_ok=True)
            raise

    def materialize(self, digest, dst, *, mode=0o644, verify=True, replace=False):
        """Clone a stored object to DST and verify the bytes actually published."""
        dst = Path(dst)
        dst.parent.mkdir(parents=True, exist_ok=True)
        tmp = _temp(dst.parent)
        method = clone(self.object_path(digest), tmp)
        try:
            if verify:
                require(sha256_file(tmp) == digest, f"objeto do armazém adulterado: {digest}")
            os.chmod(tmp, mode)
            if replace:
                os.replace(tmp, dst)
            else:
                _link_excl(tmp, dst)
        except BaseException:
            tmp.unlink(missing_ok=True)
            raise
        return method


# Git checkouts.
def _git(*args, cwd=None):
    result = subprocess.run(["git", *map(str, args)], cwd=cwd, capture_output=True, text=True)
    require(result.returncode == 0, f"git {' '.join(map(str, args[:3]))} falhou: {result.stderr.strip()}")
    return result.stdout.strip()


def _verify_checkout(path, url, rev):
    require(_git("-C", path, "rev-parse", "HEAD") == rev, f"revisão divergente em {path}")
    require(_git("-C", path, "config", "--get", "remote.origin.url") == url, f"origem divergente em {path}")
    require(_git("-C", path, "status", "--porcelain", "--untracked-files=all") == "", f"checkout alterado: {path}")


def _tree_key(url, rev, sparse):
    name = url.rstrip("/").rsplit("/", 1)[-1]
    salt = hashlib.sha256("\n".join([url, rev, *sparse]).encode()).hexdigest()[:16]
    return f"{name}@{rev}-{salt}"


def checkout(url, rev, dst, *, branch=None, sparse=(), store=None):
    """Materialize a verified checkout of URL at REV as a clone of the store tree."""
    store = store or Store()
    tree = store.trees / _tree_key(url, rev, sparse)
    if not tree.exists():
        store.trees.mkdir(parents=True, exist_ok=True)
        staging = _temp(store.trees)
        try:
            args = ["clone", "-q", "--depth=1"]
            if sparse:
                args += ["--filter=blob:none", "--sparse"]
            if branch:
                args += ["--branch", branch]
            _git(*args, url, str(staging))
            if sparse:
                _git("-C", staging, "sparse-checkout", "set", *sparse)
            if _git("-C", staging, "rev-parse", "HEAD") != rev:
                try:
                    _git("-C", staging, "fetch", "-q", "--depth=1", "origin", rev)
                except ArtifactError as error:
                    raise ArtifactError(f"revisão divergente: {rev} ausente em {url}") from error
                _git("-C", staging, "checkout", "-q", "--detach", rev)
            _verify_checkout(staging, url, rev)
            try:
                os.rename(staging, tree)
            except OSError as error:
                if error.errno not in (errno.ENOTEMPTY, errno.EEXIST):
                    raise
                shutil.rmtree(staging)
        except BaseException:
            shutil.rmtree(staging, ignore_errors=True)
            raise
    _verify_checkout(tree, url, rev)
    method = clone(tree, dst)
    _verify_checkout(dst, url, rev)
    return method


def adopt(src, url, rev, *, sparse=(), store=None):
    """Register an existing verified checkout in the store (a clone, no extra data)."""
    store = store or Store()
    _verify_checkout(src, url, rev)
    tree = store.trees / _tree_key(url, rev, sparse)
    if tree.exists():
        _verify_checkout(tree, url, rev)
        return tree
    staging = _temp(store.trees)
    clone(src, staging)
    try:
        _verify_checkout(staging, url, rev)
        os.rename(staging, tree)
    except BaseException:
        shutil.rmtree(staging, ignore_errors=True)
        raise
    return tree


# Measurement.
def volume_free(path):
    os.sync()
    st = os.statvfs(path)
    return st.f_bavail * st.f_frsize


def measure(paths):
    """Logical size, allocated size (as du) and physical size: clones sharing
    their first and last extent are counted once."""
    seen, physical = set(), {}
    logical = allocated = files = 0
    for root in paths:
        for directory, _, names in os.walk(root):
            for name in names:
                p = os.path.join(directory, name)
                try:
                    st = os.lstat(p)
                except OSError:
                    continue
                if not stat.S_ISREG(st.st_mode) or (st.st_dev, st.st_ino) in seen:
                    continue
                seen.add((st.st_dev, st.st_ino))
                files += 1
                blocks = st.st_blocks * 512
                logical += st.st_size
                allocated += blocks
                first = physical_address(p) if st.st_size and not st.st_flags & UF_COMPRESSED else None
                last = physical_address(p, max(0, st.st_size - 1) & ~4095) if first is not None else None
                key = (first, last, st.st_size) if first is not None else ("inode", st.st_dev, st.st_ino)
                physical[key] = max(physical.get(key, 0), blocks)
    return {"files": files, "logical": logical, "allocated": allocated, "physical": sum(physical.values())}


# Deduplication.
def _eligible(st, settle, now, uid):
    return (stat.S_ISREG(st.st_mode) and st.st_nlink == 1 and st.st_uid == uid
            and not st.st_flags & (IMMUTABLE_FLAGS | UF_COMPRESSED)
            and now - max(st.st_mtime, st.st_ctime) >= settle)


def _same_state(a, b):
    return (a.st_ino, a.st_size, a.st_mtime_ns, a.st_ctime_ns, a.st_nlink) == \
           (b.st_ino, b.st_size, b.st_mtime_ns, b.st_ctime_ns, b.st_nlink)


def _scan(roots, skip, min_size):
    entries = []
    for root in roots:
        for directory, dirs, names in os.walk(root):
            dirs[:] = [d for d in dirs if Path(directory, d) not in skip]
            for name in names:
                p = Path(directory, name)
                if name.startswith(TEMP_PREFIX):
                    continue
                try:
                    st = os.lstat(p)
                except OSError:
                    continue
                if stat.S_ISREG(st.st_mode) and st.st_size >= min_size:
                    entries.append((p, st))
    return entries


def _cleanup_temps(roots):
    removed = 0
    for root in roots:
        for directory, _, names in os.walk(root):
            for name in names:
                if name.startswith(TEMP_PREFIX):
                    p = Path(directory, name)
                    if os.lstat(p).st_nlink == 1:
                        p.unlink()
                        removed += 1
    return removed


def _replace_with_clone(obj, path, st0):
    """Replace PATH by a clone of OBJ with PATH's metadata. Atomic per file."""
    wanted = xattrs(path)
    tmp = _temp(path.parent)
    clone(obj, tmp, allow_copy=False)
    try:
        os.chmod(tmp, stat.S_IMODE(st0.st_mode))
        if not _set_xattrs(tmp, wanted):
            raise ArtifactError("xattrs")
        if st0.st_flags:
            os.chflags(tmp, st0.st_flags)
        os.utime(tmp, ns=(st0.st_atime_ns, st0.st_mtime_ns))
        if not _same_state(st0, os.lstat(path)):
            raise ArtifactError("alterado")
        os.rename(tmp, path)
    except BaseException:
        tmp.unlink(missing_ok=True)
        raise
    st1 = os.lstat(path)
    require((stat.S_IMODE(st1.st_mode), st1.st_size, st1.st_mtime_ns, st1.st_uid, st1.st_gid) ==
            (stat.S_IMODE(st0.st_mode), st0.st_size, st0.st_mtime_ns, st0.st_uid, st0.st_gid)
            and xattrs(path) == wanted, f"metadados divergentes após a troca: {path}")


class _Lock:
    def __init__(self, path):
        path.parent.mkdir(parents=True, exist_ok=True)
        self.fd = os.open(path, os.O_RDWR | os.O_CREAT, 0o600)

    def __enter__(self):
        try:
            fcntl.flock(self.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise ArtifactError("outra deduplicação ou compressão está em andamento")
        return self

    def __exit__(self, *_):
        fcntl.flock(self.fd, fcntl.LOCK_UN)
        os.close(self.fd)


def dedup(scan, apply, *, store=None, dry_run=False, settle=900, min_size=4096, journal=None, cache=None):
    """Replace identical copies under APPLY with clones of one store object.

    The scan covers SCAN (duplicates are found across all of it) and the store;
    only files under APPLY are replaced. Each replacement is a clone of a
    verified object, renamed atomically over the original after its metadata
    is copied and its state rechecked; it needs no extra space for data.
    Files with hard links, flags, foreign owners or recent changes are kept.
    """
    store = store or Store()
    scan = [Path(p).resolve() for p in scan]
    apply = [Path(p).resolve() for p in apply]
    report = {"replaced": 0, "replaced_bytes": 0, "already_shared": 0, "skipped": {}, "objects_added": 0}

    def skip(reason):
        report["skipped"][reason] = report["skipped"].get(reason, 0) + 1

    with _Lock(store.root / ".maintenance.lock"):
        if not dry_run:
            report["temps_removed"] = _cleanup_temps(apply)
        entries = _scan(scan, {store.root.resolve()}, min_size)
        if store.objects.exists():
            entries += _scan([store.objects], set(), min_size)
        by_size = {}
        for p, st in entries:
            by_size.setdefault(st.st_size, {}).setdefault((st.st_dev, st.st_ino), (p, st))
        cached = json.loads(Path(cache).read_text()) if cache and Path(cache).exists() else {}
        fresh = {}
        groups = {}
        for size, inodes in by_size.items():
            if len(inodes) < 2:
                continue
            for p, st in inodes.values():
                key = f"{p}\0{st.st_ino}\0{st.st_size}\0{st.st_mtime_ns}\0{st.st_ctime_ns}"
                digest = cached.get(key)
                if digest is None:
                    try:
                        digest = sha256_file(p)
                    except OSError:
                        continue
                fresh[key] = digest
                groups.setdefault(digest, []).append((p, st))
        if cache and not dry_run:
            Path(cache).write_text(json.dumps(fresh))
        now = time.time()
        uid = os.getuid()
        log = open(journal, "a") if journal and not dry_run else None
        try:
            for digest, members in groups.items():
                if len(members) < 2:
                    continue
                store_root = store.root.resolve()
                targets = [(p, st) for p, st in members
                           if any(p == a or a in p.parents for a in apply)
                           and store_root not in p.parents]
                if not targets:
                    continue
                obj = store.object_path(digest)
                if not obj.exists():
                    if dry_run:
                        report["objects_added"] += 1
                    else:
                        source = next((p for p, st in members if st.st_nlink == 1), members[0][0])
                        store.put(source, digest, allow_copy=False)
                        report["objects_added"] += 1
                for p, st in targets:
                    if not _eligible(st, settle, now, uid):
                        skip("links" if st.st_nlink != 1 else "flags" if st.st_flags else
                             "owner" if st.st_uid != uid else "recent")
                        continue
                    if obj.exists() and shares_blocks(obj, p, st.st_size):
                        report["already_shared"] += 1
                        continue
                    if dry_run:
                        report["replaced"] += 1
                        report["replaced_bytes"] += st.st_size
                        continue
                    try:
                        _replace_with_clone(obj, p, st)
                    except ArtifactError as error:
                        skip(str(error))
                        continue
                    except OSError as error:
                        skip(errno.errorcode.get(error.errno, "oserror"))
                        continue
                    report["replaced"] += 1
                    report["replaced_bytes"] += st.st_size
                    if log:
                        log.write(f"replace\t{digest}\t{st.st_size}\t{p}\n")
                        log.flush()
        finally:
            if log:
                log.close()
    return report


# Native compression.
def compress(directory, *, older_than=7 * 86400, dry_run=False, journal=None, min_size=4096, store=None,
             include="*"):
    """Apply APFS transparent compression (decmpfs, via ditto) in place.

    Paths and bytes stay the same for every reader. Each file is rewritten to a
    sibling by ditto --noclone --hfsCompression, checked by SHA-256 and the
    compressed flag, and renamed over the original; ditto keeps mode, times
    and xattrs. Only one compressed file exists at a time as extra space.
    """
    store = store or Store()
    report = {"compressed": 0, "before": 0, "after": 0, "skipped": {}}
    now = time.time()

    def skip(reason):
        report["skipped"][reason] = report["skipped"].get(reason, 0) + 1

    with _Lock(store.root / ".maintenance.lock"):
        log = open(journal, "a") if journal and not dry_run else None
        try:
            tops = [Path(directory, n) for n in sorted(os.listdir(directory)) if fnmatch.fnmatch(n, include)]
            for root, _, names in (w for top in tops for w in (os.walk(top) if top.is_dir() else
                                                               [(str(top.parent), [], [top.name])])):
                for name in names:
                    p = Path(root, name)
                    if name.startswith(TEMP_PREFIX):
                        if not dry_run:
                            p.unlink()
                        continue
                    st = os.lstat(p)
                    if not stat.S_ISREG(st.st_mode) or st.st_size < min_size:
                        continue
                    if st.st_flags & UF_COMPRESSED:
                        skip("already")
                        continue
                    if st.st_nlink != 1 or st.st_flags & IMMUTABLE_FLAGS or now - max(st.st_mtime, st.st_ctime) < older_than:
                        skip("recent-or-linked")
                        continue
                    if dry_run:
                        report["compressed"] += 1
                        report["before"] += st.st_blocks * 512
                        continue
                    digest = sha256_file(p)
                    tmp = _temp(p.parent)
                    try:
                        subprocess.run(["ditto", "--noclone", "--hfsCompression", p, tmp], check=True)
                        st1 = os.lstat(tmp)
                        if not st1.st_flags & UF_COMPRESSED or st1.st_blocks >= st.st_blocks:
                            tmp.unlink()
                            skip("incompressible")
                            continue
                        require(sha256_file(tmp) == digest, f"compressão alterou o conteúdo: {p}")
                        require(_same_state(st, os.lstat(p)), f"alterado durante a compressão: {p}")
                        os.rename(tmp, p)
                    except BaseException:
                        tmp.unlink(missing_ok=True)
                        raise
                    report["compressed"] += 1
                    report["before"] += st.st_blocks * 512
                    report["after"] += st1.st_blocks * 512
                    if log:
                        log.write(f"compress\t{digest}\t{st.st_size}\t{p}\n")
                        log.flush()
        finally:
            if log:
                log.close()
    return report


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    c = sub.add_parser("clone"); c.add_argument("src", type=Path); c.add_argument("dst", type=Path)
    c = sub.add_parser("put"); c.add_argument("path", type=Path); c.add_argument("--expect")
    c = sub.add_parser("materialize"); c.add_argument("digest"); c.add_argument("dst", type=Path)
    c.add_argument("--mode", default="644")
    for name in ("checkout", "adopt"):
        c = sub.add_parser(name)
        c.add_argument("--url", required=True); c.add_argument("--rev", required=True)
        c.add_argument("--sparse", nargs="*", default=[])
        if name == "checkout":
            c.add_argument("--branch")
        c.add_argument("path", type=Path)
    c = sub.add_parser("measure"); c.add_argument("paths", type=Path, nargs="+")
    c = sub.add_parser("dedup")
    c.add_argument("--scan", type=Path, action="append", required=True)
    c.add_argument("--apply", type=Path, nargs="+", required=True)
    c.add_argument("--dry-run", action="store_true"); c.add_argument("--settle", type=int, default=900)
    c.add_argument("--journal", type=Path); c.add_argument("--cache", type=Path)
    c = sub.add_parser("compress"); c.add_argument("directory", type=Path)
    c.add_argument("--older-than", type=float, default=7.0, help="days")
    c.add_argument("--dry-run", action="store_true"); c.add_argument("--journal", type=Path)
    c.add_argument("--include", default="*", help="glob of the top-level entries to compress")
    opts = parser.parse_args(argv)
    try:
        if opts.command == "clone":
            print(clone(opts.src, opts.dst))
        elif opts.command == "put":
            print(Store().put(opts.path, opts.expect))
        elif opts.command == "materialize":
            print(Store().materialize(opts.digest, opts.dst, mode=int(opts.mode, 8)))
        elif opts.command == "checkout":
            print(checkout(opts.url, opts.rev, opts.path, branch=opts.branch, sparse=tuple(opts.sparse)))
        elif opts.command == "adopt":
            print(adopt(opts.path, opts.url, opts.rev, sparse=tuple(opts.sparse)))
        elif opts.command == "measure":
            print(json.dumps({**measure(opts.paths), "volume_free": volume_free(opts.paths[0])}))
        elif opts.command == "dedup":
            print(json.dumps(dedup(opts.scan, opts.apply, dry_run=opts.dry_run, settle=opts.settle,
                                   journal=opts.journal, cache=opts.cache)))
        elif opts.command == "compress":
            print(json.dumps(compress(opts.directory, older_than=opts.older_than * 86400,
                                      dry_run=opts.dry_run, journal=opts.journal, include=opts.include)))
    except ArtifactError as error:
        print(f"artifacts: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
