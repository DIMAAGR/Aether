"""Build the Aether M05 no-player variant of the Android 15 media JNI.

Only for the pinned ARM64 AOSP pair. MediaCodecList.cpp uses this same
local factory when a remote player never registers. No APK is rewritten.
Frameworks/av and frameworks/base, Android Open Source Project, Apache-2.0.
"""
import hashlib
from pathlib import Path
import tempfile

import lief

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "essentials/android/media/libmedia_jni.so"
PROVIDER = ROOT / "essentials/android/window-manager/layer-profile/system/lib64/libstagefright.so"
OUTPUT = SOURCE.with_name("libmedia_jni-local.so")
REMOTE = "_ZN7android14MediaCodecList11getInstanceEv"
LOCAL = "_ZN7android14MediaCodecList16getLocalInstanceEv"


def checked(path, digest):
    if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
        raise ValueError(f"unexpected image {path}")
    return lief.parse(str(path))


def layout(binary):
    return [(s.type, s.flags, s.alignment, s.file_offset, s.virtual_address,
             s.physical_size, s.virtual_size) for s in binary.segments]


def symbols(binary, substitute=False):
    return [(LOCAL if substitute and s.name == REMOTE else s.name, s.value, s.size,
             s.type, s.binding, s.visibility, s.shndx) for s in binary.dynamic_symbols]


def build():
    provider = checked(PROVIDER, "4c0fc7c9bd53d474a38b6837358d4214fd116777df8e4ee2608cb755d58647ed")
    image = checked(SOURCE, "ade698b5da2e62859b6f660deef3e5d94c0ab3bc59fa2f0bb708ef7ac366c8ec")
    if not all(provider.get_dynamic_symbol(name).exported for name in (REMOTE, LOCAL)):
        raise ValueError("missing upstream factory")
    if not image.get_dynamic_symbol(REMOTE).imported or "libstagefright.so" not in image.libraries:
        raise ValueError("unexpected JNI dependency")
    expected = symbols(image, substitute=True)
    segments = layout(image)
    image.get_dynamic_symbol(REMOTE).name = LOCAL
    with tempfile.TemporaryDirectory(dir=OUTPUT.parent) as temp:
        out = Path(temp) / OUTPUT.name
        image.write(str(out))
        result = checked(out, "3c63659ebcc66a360f895261b632f1a6f95828772d0e56a0a4158e824b2a54cd")
        if layout(result) != segments or symbols(result) != expected or image.libraries != result.libraries:
            raise ValueError("changed load layout, exports or dependencies")
        old, new = SOURCE.read_bytes(), out.read_bytes()
        if old[0x3c000:0x936d0] != new[0x3c000:0x936d0]:
            raise ValueError("changed executable bytes")
        if OUTPUT.exists() and OUTPUT.read_bytes() != new:
            raise ValueError("different output exists")
        out.replace(OUTPUT)
    print("verified local stagefright factory, identical RX and segment layout")


if __name__ == "__main__":
    build()
