"""Inventory the Android 15 HWUI dependencies already admitted for the HOME process.

Run with the NDK llvm-readelf, verified WindowManager profile and staged framework.
Print only the additional library paths. No ELF copy or new authority.
"""
from pathlib import Path
import hashlib
import re
import subprocess
import sys

readelf, profile, staged = sys.argv[1:]
profile, staged = Path(profile), Path(staged)
catalog = {}
for line in Path("src/subsystems/linux/arch/aarch64_darwin/art-images.tsv").read_text().splitlines():
    if line and not line.startswith("#"):
        digest, *_, guest = line.split()
        catalog.setdefault(guest, []).append(digest)

# Already published by ART, Binder and AssetManager, with their existing pins.
base = {Path(row.split()[1]).name for row in Path("tests/differential/art.lock").read_text().splitlines()
        if row and not row.startswith("#")}
# libcrypto is the integrity-checked hosted FIPS module shared with SystemServer.
base.update({"libperfetto_c.so", "libtracing_perfetto.so", "android.os.flags-aconfig-cc-host.so",
             "libincfs.so", "libcrypto.so", "libandroidfw.so", "libhidlbase.so", "libaconfig_storage_read_api_cc.so",
             "server_configurable_flags.so"})
# Canvas JNI resolves AHardwareBuffer_fromHardwareBuffer via dlopen.
profile_files = {line.split()[1] for line in Path("tests/differential/window-manager-files.lock").read_text().splitlines()
                 if line.startswith("file ")}
pending = ["libhwui.so", "libandroid.so"]
selected = set()
while pending:
    name = pending.pop()
    if not re.fullmatch(r"[A-Za-z0-9_+@.-]+\.so", name):
        raise ValueError(name)
    guest = ("/apex/com.android.i18n/lib64/" if name == "libandroidicu.so" else "/system/lib64/") + name
    if guest in selected or (name in base and guest not in profile_files):
        continue
    file = profile / guest.lstrip("/") if guest in profile_files else staged / name
    if catalog[guest] != [hashlib.sha256(file.read_bytes()).hexdigest()]:
        raise ValueError(f"missing or ambiguous ELF pin for {guest}")
    selected.add(guest)
    info = subprocess.check_output([readelf, "-dW", file], text=True)
    pending.extend(re.findall(r"\(NEEDED\)\s+Shared library: \[([^\]]+)\]", info))
print(*sorted(selected), sep="\n")
