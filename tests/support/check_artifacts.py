#!/usr/bin/env python3
"""Tests of the shared artifact store (tests/support/artifacts.py) on the host volume."""
import contextlib
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import artifacts as A  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]


@contextlib.contextmanager
def rejects(text):
    try:
        yield
    except (A.ArtifactError, OSError) as error:
        assert text in str(error), error
    else:
        raise AssertionError(f"accepted: {text}")


@contextlib.contextmanager
def no_clone():
    os.environ["AETHER_ARTIFACTS_NO_CLONE"] = "1"
    A._fallback_reported = True
    try:
        yield
    finally:
        del os.environ["AETHER_ARTIFACTS_NO_CLONE"]


def write(path, data, mode=0o644, mtime=None):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    os.chmod(path, mode)
    if mtime:
        os.utime(path, (mtime, mtime))
    return path


def check_clone(work):
    data = os.urandom(3 * 65536 + 17)
    src = write(work / "src/a.bin", data, 0o640, 1_000_000)
    os.symlink("a.bin", work / "src/link")
    (work / "src/d").mkdir()
    assert A.clone(src, work / "b.bin") == "clone"
    b = work / "b.bin"
    assert b.read_bytes() == data and os.stat(b).st_ino != os.stat(src).st_ino and os.stat(b).st_nlink == 1
    assert stat.S_IMODE(os.stat(b).st_mode) == 0o640 and int(os.stat(b).st_mtime) == 1_000_000
    assert A.shares_blocks(src, b, len(data))
    with open(b, "r+b") as f:
        f.seek(65536)
        f.write(b"X" * 4096)
    assert src.read_bytes() == data, "a write to the clone reached the source"
    with rejects("destino já existe"):
        A.clone(src, b)
    assert A.clone(work / "src", work / "tree") == "clone"
    assert os.readlink(work / "tree/link") == "a.bin" and (work / "tree/d").is_dir()
    with no_clone():
        assert A.clone(src, work / "copy.bin") == "copy"
        assert A.clone(work / "src", work / "tree-copy") == "copy"
    copy = work / "copy.bin"
    assert copy.read_bytes() == data and not A.shares_blocks(src, copy, len(data))
    assert stat.S_IMODE(os.stat(copy).st_mode) == 0o640 and int(os.stat(copy).st_mtime) == 1_000_000
    assert os.readlink(work / "tree-copy/link") == "a.bin"
    dst = write(work / "dst.bin", b"old", 0o600)
    assert A.replace_file(src, dst) == "clone"
    assert dst.read_bytes() == data and stat.S_IMODE(os.stat(dst).st_mode) == 0o600
    assert abs(os.stat(dst).st_mtime - os.path.getmtime(work)) < 120


def check_store(work):
    store = A.Store(work / "store")
    data = os.urandom(50000)
    digest = A.sha256_file(write(work / "in.bin", data))
    assert store.put(work / "in.bin") == digest == store.put(work / "in.bin", digest)
    obj = store.object_path(digest)
    assert stat.S_IMODE(os.stat(obj).st_mode) == 0o444
    with rejects("SHA-256 divergente"):
        store.put(work / "in.bin", "0" * 64)
    assert store.materialize(digest, work / "out/x.bin", mode=0o600) == "clone"
    out = work / "out/x.bin"
    assert out.read_bytes() == data and stat.S_IMODE(os.stat(out).st_mode) == 0o600
    assert os.stat(out).st_nlink == 1 and os.stat(obj).st_nlink == 1
    with rejects("File exists"):
        store.materialize(digest, out)
    store.materialize(digest, out, replace=True)
    os.chmod(obj, 0o644)
    with open(obj, "r+b") as f:
        f.write(b"tamper")
    with rejects("adulterado"):
        store.materialize(digest, work / "out/y.bin")
    assert not (work / "out/y.bin").exists()
    assert not [p for p in (work / "out").iterdir() if p.name.startswith(A.TEMP_PREFIX)]


def check_dedup(work):
    store = A.Store(work / "store")
    data = os.urandom(70000)
    tree = work / "tree"
    a = write(tree / "keep/a.bin", data)
    b = write(tree / "runs/b.bin", data, 0o755, 2_000_000)
    c = write(tree / "runs/sub/c.bin", data, 0o600, 3_000_000)
    d = write(tree / "runs/d.bin", data)
    os.link(d, tree / "runs/d-link.bin")
    u = write(tree / "runs/u.bin", os.urandom(70000))
    stale = write(tree / "runs/" / (A.TEMP_PREFIX + "1-left"), data)
    before = A.measure([tree])
    with rejects("outra deduplicação"):
        with A._Lock(store.root / ".maintenance.lock"):
            A.dedup([tree], [tree / "runs"], store=store, settle=0)
    report = A.dedup([tree], [tree / "runs"], store=store, settle=3600, dry_run=True)
    assert report["replaced"] == 0 and report["skipped"] == {"links": 1, "recent": 2}, report
    snapshot = {p: (os.stat(p).st_ino, os.stat(p).st_mtime_ns) for p in (b, c, d)}
    report = A.dedup([tree], [tree / "runs"], store=store, settle=0, dry_run=True)
    assert report["replaced"] == 2 and report["objects_added"] == 1, report
    assert snapshot == {p: (os.stat(p).st_ino, os.stat(p).st_mtime_ns) for p in (b, c, d)}
    journal = work / "journal.tsv"
    report = A.dedup([tree], [tree / "runs"], store=store, settle=0, journal=journal)
    assert report["replaced"] == 2 and report["skipped"] == {"links": 1}, report
    assert report["temps_removed"] == 1 and not stale.exists()
    obj = store.object_path(A.sha256_file(a))
    for p, mode, mtime in ((b, 0o755, 2_000_000), (c, 0o600, 3_000_000)):
        st = os.stat(p)
        assert p.read_bytes() == data and st.st_nlink == 1 and stat.S_IMODE(st.st_mode) == mode
        assert int(st.st_mtime) == mtime and A.shares_blocks(obj, p, len(data))
    assert os.stat(d).st_nlink == 2 and u.read_bytes() != data and A.sha256_file(a) == A.sha256_file(obj)
    assert len(journal.read_text().splitlines()) == 2
    after = A.measure([tree, store.objects])
    assert after["physical"] < before["physical"] + len(data), (before, after)
    again = A.dedup([tree], [tree / "runs"], store=store, settle=0)
    assert again["replaced"] == 0 and again["already_shared"] == 2, again
    # A file changed after the scan keeps its bytes and is not replaced.
    e = write(tree / "runs/e.bin", data)
    st = os.lstat(e)
    e.write_bytes(data)
    with rejects("alterado"):
        A._replace_with_clone(obj, e, st)
    assert e.read_bytes() == data and not [p for p in e.parent.iterdir() if p.name.startswith(A.TEMP_PREFIX)]
    with open(b, "r+b") as f:
        f.write(b"Z")
    assert A.sha256_file(obj) == A.sha256_file(a), "a write to a deduplicated copy reached the store"


def check_compress(work):
    logs = work / "logs/run-1"
    text = b"".join(b"line %d of a verbose differential log\n" % i for i in range(20000))
    log = write(logs / "stdout.log", text, 0o600, 4_000_000)
    noise = write(logs / "random.bin", os.urandom(40000))
    before = os.stat(log).st_blocks
    report = A.compress(work / "logs", older_than=0, store=A.Store(work / "store"))
    st = os.stat(log)
    assert report["compressed"] == 1 and report["skipped"] == {"incompressible": 1}, report
    assert log.read_bytes() == text and st.st_flags & A.UF_COMPRESSED and st.st_blocks < before
    assert stat.S_IMODE(st.st_mode) == 0o600 and int(st.st_mtime) == 4_000_000
    assert noise.exists() and not st.st_nlink - 1
    again = A.compress(work / "logs", older_than=0, store=A.Store(work / "store"))
    assert again["compressed"] == 0 and again["skipped"]["already"] == 1


def check_checkout(work):
    upstream = work / "upstream"
    upstream.mkdir()
    git = ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid"]
    subprocess.run(git + ["init", "-q", upstream], check=True)
    write(upstream / "f.txt", b"one\n")
    subprocess.run(git + ["-C", upstream, "add", "f.txt"], check=True)
    subprocess.run(git + ["-C", upstream, "commit", "-q", "-m", "one"], check=True)
    subprocess.run(["git", "-C", upstream, "tag", "r1"], check=True)
    rev = subprocess.run(["git", "-C", upstream, "rev-parse", "HEAD"], check=True,
                         capture_output=True, text=True).stdout.strip()
    url = upstream.as_uri()
    store = A.Store(work / "store")
    assert A.checkout(url, rev, work / "co1", branch="r1", store=store) == "clone"
    assert A.checkout(url, rev, work / "co2", branch="r1", store=store) == "clone"
    assert (work / "co2/f.txt").read_bytes() == b"one\n"
    (work / "co1/f.txt").write_bytes(b"changed\n")
    assert (work / "co2/f.txt").read_bytes() == b"one\n"
    with rejects("checkout alterado"):
        A.adopt(work / "co1", url, rev, store=A.Store(work / "store2"))
    with rejects("revisão divergente"):
        A.checkout(url, "0" * 40, work / "co3", branch="r1", store=A.Store(work / "store3"))
    assert A.adopt(work / "co2", url, rev, store=A.Store(work / "store4")).is_dir()


def main():
    # The test tree lives in target/, on the volume the store uses.
    (ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=ROOT / "target", prefix="check-artifacts.") as tmp:
        for check in (check_clone, check_store, check_dedup, check_compress, check_checkout):
            work = Path(tmp) / check.__name__
            work.mkdir()
            check(work)
            print(f"ok    {check.__name__}")


if __name__ == "__main__":
    main()
