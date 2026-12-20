"""Provision the reference AppSearch native namespace outside managed startup."""
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
SUPPORT = runpy.run_path(str(HERE.parent / "support/artifacts.py"))
SDK = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
IMAGE = SDK / "system-images/android-35/google_apis_ps16k/arm64-v8a/system.img"
DEBUGFS = os.environ.get("AETHER_DEBUGFS", "/opt/homebrew/opt/e2fsprogs/sbin/debugfs")


def verify(path, digest):
    if path.is_symlink() or SUPPORT["sha256_file"](path) != digest:
        raise ValueError(f"unexpected reference object {path.name}")


def extract(archive, member, path, digest):
    with zipfile.ZipFile(archive) as source, source.open(member) as data, path.open("xb") as out:
        shutil.copyfileobj(data, out)
    verify(path, digest)


def prepare(tmp):
    def dump(image, source, dest):
        subprocess.run([DEBUGFS, "-R", f"dump {source} {dest}", str(image)], cwd=tmp, check=True)
        return tmp / dest

    pin = next(row.split("=")[1] for row in (HERE / "reference.lock").read_text().splitlines()
               if row.startswith("sha256_system.img="))
    verify(IMAGE, pin)
    compressed = dump(f"{IMAGE}?offset=3145728", "/system/apex/com.google.android.appsearch.capex",
                      "appsearch.capex")
    verify(compressed, "08abfe449c366eef6e8484e1f015669fa88e0fa31c9a3f0b31eb0a8517ff61cf")
    apex, image = tmp / "appsearch.apex", tmp / "payload.img"
    extract(compressed, "original_apex", apex,
            "0e77f19fab5164ab11f2c7d3b7cce29bf61f4a065459fb0ce45708dc252c1cd7")
    extract(apex, "apex_payload.img", image,
            "2b9db9b129a0c7a21115404f6ce690ce8cdcb866fc096cb603898527b4dd4ab9")
    verify(dump(image, "/javalib/service-appsearch.jar", "service.jar"),
           "f2512f6a0ddcb804fee1879e4547b9b89e843dbd1d42b5b12a393af15477d4f2")
    store = SUPPORT["Store"]()
    for line in (HERE / "appsearch-native.lock").read_text().splitlines():
        digest, size, guest = line.split()
        name = Path(guest).name
        if guest != "/apex/com.android.appsearch/lib64/" + name or name not in {
                "libc++.so", "libicing.so", "libprotobuf-cpp-lite.so"}:
            raise ValueError(guest)
        source = dump(image, "/lib64/" + name, name)
        verify(source, digest)
        if source.stat().st_size != int(size):
            raise ValueError(name)
        if not store.object_path(digest).exists():
            store.put(source, expected=digest, allow_copy=False)
        verify(store.object_path(digest), digest)
        print(guest, digest)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=HERE.parents[1] / "target") as scratch:
        prepare(Path(scratch))
