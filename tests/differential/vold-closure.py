"""Inventory only. Read the pinned AVD system extent and compare a session projection."""
from pathlib import Path
import hashlib
import os
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
SDK = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
IMAGE = SDK / "system-images/android-35/google_apis_ps16k/arm64-v8a/system.img"
E2 = Path(os.environ.get("AETHER_E2FSPROGS", "/opt/homebrew/opt/e2fsprogs"))
NDK = Path(os.environ.get("ANDROID_NDK_HOME", SDK / "ndk/28.2.13676358"))
READELF = NDK / "toolchains/llvm/prebuilt/darwin-x86_64/bin/llvm-readelf"


def inventory(reader, session, daemon="vold"):
    def system(path, label):
        # Same pinned GPT + super layout and label reader as package-policy.sh.
        return subprocess.run([reader, IMAGE, f"offset={512*(4096+2048)}", path,
                               f"u:object_r:{label}:s0"], stdout=subprocess.PIPE, check=True).stdout

    daemons = {"vold": "vold_exec", "keystore2": "keystore_exec"}
    if daemon not in daemons:
        raise ValueError("expected vold or keystore2")
    queue = [daemon]
    seen = set()
    missing = []
    while queue:
        name = queue.pop(0)
        if name in seen:
            continue
        seen.add(name)
        if not re.fullmatch(r"[A-Za-z0-9_@.+-]+", name) or name in (".", ".."):
            raise ValueError(name)
        if name == daemon:
            data = system("/system/bin/" + daemon, daemons[daemon])
            origin = "image"
        else:
            # Bionic lives in the runtime APEX. Check the session manifest first.
            if name in ("libc.so", "libm.so", "libdl.so", "libdl_android.so"):
                guest = "apex/com.android.runtime/lib64/bionic/" + name
                data = (session / guest).read_bytes()
                row = f"file /{guest} {hashlib.sha256(data).hexdigest()}"
                if row not in (session / "manifest.txt").read_text().splitlines():
                    raise ValueError(guest)
                origin = "session-runtime"
            elif daemon == "keystore2" and name == "libandroidicu.so":
                digest = "23c832d86b6a94b439bef7fcccbafdc0ef69f8c6d0ec57734d9d9f0f23c13f5a"
                data = (HERE.parents[1] / "essentials/android/store/sha256" / digest[:2] / digest).read_bytes()
                if hashlib.sha256(data).hexdigest() != digest:
                    raise ValueError(name)
                origin = "reference-i18n"
            elif daemon == "keystore2" and name in ("libicuuc.so", "libicui18n.so"):
                guest = "apex/com.android.i18n/lib64/" + name
                data = (session / guest).read_bytes()
                row = f"file /{guest} {hashlib.sha256(data).hexdigest()}"
                if row not in (session / "manifest.txt").read_text().splitlines():
                    raise ValueError(guest)
                origin = "session-i18n"
            else:
                data = system("/system/lib64/" + name, "system_lib_file")
                origin = "image"
            paths = [session / directory / name for directory in
                     ("system/lib64", "apex/com.android.runtime/lib64/bionic")]
            if daemon == "keystore2":
                paths.append(session / "apex/com.android.i18n/lib64" / name)
            if not any(p.is_file() and p.read_bytes() == data for p in paths):
                missing.append(name)
        dynamic = subprocess.check_output([READELF, "-d", "-"], input=data).decode()
        needed = re.findall(r"\(NEEDED\).*?\[([^]]+)\]", dynamic)
        queue.extend(needed)
        print(origin, name, hashlib.sha256(data).hexdigest(), len(needed), *needed, flush=True)
    print("dependencies", len(seen) - 1, "absent-or-different", len(missing), *sorted(missing))


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        raise SystemExit("usage: vold-closure.py SESSION [vold|keystore2]")
    session = Path(sys.argv[1]).resolve(strict=True)
    expected = dict(line.split("=", 1) for line in (HERE / "reference.lock").read_text().splitlines()
                    if line.startswith("sha256_system.img="))
    with IMAGE.open("rb") as image:
        if hashlib.file_digest(image, "sha256").hexdigest() != expected["sha256_system.img"]:
            raise ValueError("system.img differs from reference.lock")
    with tempfile.TemporaryDirectory() as tmp:
        reader = Path(tmp) / "read"
        subprocess.run(["cc", "-O2", "-Wall", "-Wextra", "-Werror", "-I", E2 / "include",
                        HERE.parent / "fixtures/system-server/read_policy_image.c",
                        E2 / "lib/libext2fs.2.1.dylib",
                        f"-Wl,-needed_library,{E2}/lib/libcom_err.1.1.dylib", "-o", reader], check=True)
        inventory(reader, session, *sys.argv[2:])
