#!/usr/bin/env python3
"""Exercise the role-package admission contract without the Android toolchain."""
from contextlib import contextmanager
from pathlib import Path
import runpy
import struct
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
C = runpy.run_path(str(HERE / "roles.py"))
BUILD = runpy.run_path(str(HERE / "build.py"))
PAGE = C["PAGE"]


@contextmanager
def rejects(message):
    try:
        yield
    except ValueError as err:
        assert message in str(err), err
    else:
        raise AssertionError(f"expected rejection: {message}")


def record(module, apk="a" * 64, manifest="m" * 64, apex=None, product=True):
    spec = C["ROLE_PACKAGES"][module]
    r = dict(module=module, apex=apex or (spec["apex"] + ("_tplus" if module == "ExtServices-tplus" else "")),
             sha256={"candidate.apk": apk, "resolved.xml": manifest, "additions.xml": "x" * 64})
    if product:
        r["soong_product"] = "aether_m05_arm64"
    return r


def check_plan():
    approved = {m: f"{i}" * 64 for i, m in enumerate(C["ROLE_PACKAGES"])}
    full = [record(m, approved[m]) for m in C["ROLE_PACKAGES"]]
    assert [r["module"] for r in C["plan"](list(reversed(full)), approved)] == list(C["ROLE_PACKAGES"])
    with rejects("unapproved candidate: PermissionController"):
        C["plan"](full)  # nothing is approved before the Colab build is reviewed
    with rejects("incomplete role set"):
        C["plan"](full[:3], approved)
    with rejects("duplicate candidate"):
        C["plan"](full + full[:1], approved)
    with rejects("unknown role package"):
        C["plan"]([dict(full[0], module="AdServicesApk")] + full[1:], approved)
    with rejects("different source manifests"):
        C["plan"]([record(full[0]["module"], approved[full[0]["module"]], "n" * 64)] + full[1:], approved)
    with rejects("predates the prebuilt-SDK product"):
        C["plan"]([record(full[0]["module"], approved[full[0]["module"]], product=False)] + full[1:], approved)
    with rejects("unexpected APEX"):
        C["plan"]([record(full[0]["module"], approved[full[0]["module"]], apex="com.android.art")] + full[1:], approved)
    with rejects("unapproved candidate: SdkSandbox"):
        C["plan"](full, dict(approved, SdkSandbox="f" * 64))


def check_layout():
    expected = {
        "PermissionController": "apex/com.android.permission/priv-app/PermissionController@AP3A.240905.015.A2/PermissionController.apk",
        "SafetyCenterResources": "apex/com.android.permission/priv-app/SafetyCenterResources@AP3A.240905.015.A2/SafetyCenterResources.apk",
        "ExtServices-tplus": "apex/com.android.extservices/priv-app/ExtServices-tplus@AP3A.240905.015.A2/ExtServices-tplus.apk",
        "SdkSandbox": "apex/com.android.adservices/app/SdkSandbox@AP3A.240905.015.A2/SdkSandbox.apk",
    }
    assert {m: str(C["destination"](m)) for m in C["ROLE_PACKAGES"]} == expected
    assert str(C["allowlist_destination"]("PermissionController")) == \
        "apex/com.android.permission/etc/permissions/com.android.permissioncontroller.xml"
    assert str(C["allowlist_destination"]("ExtServices-tplus")) == \
        "apex/com.android.extservices/etc/permissions/android.ext_tplus.services.xml"
    assert C["allowlist_destination"]("SdkSandbox") is None
    # Upstream MAC signers and app-only roles stay disjoint, and every role has a key.
    roles = {s["role"] for s in C["ROLE_PACKAGES"].values()}
    assert not set(C["APP_ROLES"]) & set(BUILD["ROLES"])
    assert roles <= set(C["APP_ROLES"]) | set(BUILD["ROLES"])
    assert set(C["NOTICES"]) == {s["apex"] for s in C["ROLE_PACKAGES"].values()}
    assert set(C["NOTICES"].values()) | {s["allowlist"] for s in C["ROLE_PACKAGES"].values()} - {None} == \
        set(C["ROLE_SOURCES"])


def elf(align=PAGE, machine=183):
    header = bytearray(64)
    header[:6] = b"\x7fELF\x02\x01"
    struct.pack_into("<H", header, 18, machine)
    struct.pack_into("<Q", header, 32, 64)
    struct.pack_into("<HH", header, 54, 56, 1)
    phdr = bytearray(56)
    struct.pack_into("<I", phdr, 0, 1)
    struct.pack_into("<Q", phdr, 48, align)
    return bytes(header + phdr)


def apk(path, libs, pad=True, compress=zipfile.ZIP_STORED):
    with zipfile.ZipFile(path, "w") as archive:
        archive.writestr("AndroidManifest.xml", b"m")
        for name, data in libs.items():
            info = zipfile.ZipInfo(name)
            info.compress_type = compress
            if pad:
                # Pad the local extra field like zipalign -P 16 does.
                offset = archive.fp.tell() + 30 + len(name.encode())
                info.extra = b"\0" * (-offset % PAGE)
            archive.writestr(info, data)


def check_native(work):
    good = work / "good.apk"
    apk(good, {"lib/arm64-v8a/libextservices_jni.so": elf()})
    assert C["check_native"](good, "ExtServices-tplus") == ["lib/arm64-v8a/libextservices_jni.so"]
    none = work / "none.apk"
    apk(none, {})
    assert C["check_native"](none, "PermissionController") == []
    with rejects("unexpected native library set"):
        C["check_native"](none, "ExtServices-tplus")
    with rejects("unexpected native library set"):
        C["check_native"](good, "SdkSandbox")
    cases = {
        "native library outside arm64-v8a": dict(libs={"lib/x86_64/libextservices_jni.so": elf()}),
        "compressed": dict(libs={"lib/arm64-v8a/libextservices_jni.so": elf()}, compress=zipfile.ZIP_DEFLATED),
        "not 16 KiB aligned": dict(libs={"lib/arm64-v8a/libextservices_jni.so": elf()}, pad=False),
        "below 16 KiB": dict(libs={"lib/arm64-v8a/libextservices_jni.so": elf(align=4096)}),
        "not AArch64": dict(libs={"lib/arm64-v8a/libextservices_jni.so": elf(machine=62)}),
    }
    for message, kwargs in cases.items():
        bad = work / "bad.apk"
        apk(bad, **kwargs)
        with rejects(message):
            C["check_native"](bad, "ExtServices-tplus")


def main():
    check_plan()
    check_layout()
    with tempfile.TemporaryDirectory() as tmp:
        check_native(Path(tmp))
    print("role admission: plan, layout, signer roles and embedded JNI checks passed")


if __name__ == "__main__":
    main()
