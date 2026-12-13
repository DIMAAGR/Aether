"""Admission contract for the r1 role packages exported by the Colab recipe.

Each entry is taken from the module's Android.bp at android-15.0.0_r1 and from
Soong's packaging of apps in an APEX:
- the APK goes to app/ or priv-app/<InstallApkName>@<BUILD_ID>/ (apex.go apexFilesForAndroidApp);
- its privapp_allowlist goes to etc/permissions;
- JNI is embedded and stored uncompressed (app.go useEmbeddedNativeLibs);
- an app without a certificate gets the product default certificate (app.go processMainCert).

The definitive profile follows the r1 product: base_system.mk installs
com.android.extservices, the ExtServices-sminus variant that the reference image
also carries, and com.android.adservices packages AdServicesApk next to SdkSandbox.

The signer refuses any candidate whose unsigned bytes are not listed in APPROVED.
"""
from pathlib import Path
import struct
import zipfile

BUILD_ID = "AP3A.240905.015.A2"  # build/make/core/build_id.mk at android-15.0.0_r1
PAGE = 16384
TAG = "refs/tags/android-15.0.0_r1"

# Roles absent from mac_permissions.xml: the product default certificate and the
# Safety Center resources certificate. Both get the "default" seinfo upstream.
APP_ROLES = ("testkey", "com.android.safetycenter.resources", "com.android.adservices.api",
             "com.android.connectivity.resources")

ROLE_PACKAGES = {
    "PermissionController": dict(
        package="com.android.permissioncontroller", apex="com.android.permission", dir="priv-app",
        role="platform", allowlist="privapp-permissioncontroller.xml", jni=False),
    "SafetyCenterResources": dict(
        package="com.android.safetycenter.resources", apex="com.android.permission", dir="priv-app",
        role="com.android.safetycenter.resources", allowlist=None, jni=False),
    "ExtServices-sminus": dict(
        package="android.ext.services", apex="com.android.extservices", dir="priv-app",
        role="testkey", allowlist="privapp-extservices-sminus.xml", jni=True),
    "AdServicesApk": dict(
        package="com.android.adservices.api", apex="com.android.adservices", dir="priv-app",
        role="com.android.adservices.api", allowlist="privapp-adservices.xml", jni=False),
    "SdkSandbox": dict(
        package="com.android.sdksandbox", apex="com.android.adservices", dir="app",
        role="sdk_sandbox", allowlist=None, jni=False),
}

# Built and reviewed before the product check, kept as an experimental artifact
# outside the definitive profile: com.android.extservices_tplus is not the r1
# product's module and lacks android.ext.adservices, which the reference carries.
EXPERIMENTAL = {
    "ExtServices-tplus": dict(
        package="android.ext.services", apex="com.android.extservices_tplus", dir="priv-app",
        role="testkey", allowlist="privapp-extservices-tplus.xml", jni=True,
        sha256="74231c99ab77a1857e64cc8c74e7ab3b5562edd1d263a4b8ccb7511b388653bd"),
}

# Allowlists and license texts for the APEX content trees, pinned at r1.
ROLE_SOURCES = {
    "privapp-permissioncontroller.xml": (
        "platform/packages/modules/Permission", "permissions/com.android.permissioncontroller.xml",
        "04c79fa8040e2154aed6e25d0a77dcfb3376f3e9197142a8b6c058296fc90280"),
    "privapp-extservices-sminus.xml": (
        "platform/packages/modules/ExtServices", "apex/permissions/android.ext_sminus.services.xml",
        "06f0a7ce461a78d4c5ab5a3ffc7ae37e8dcc8d777d65197025639f960b8869d3"),
    "privapp-extservices-tplus.xml": (
        "platform/packages/modules/ExtServices", "apex/permissions/android.ext_tplus.services.xml",
        "6df894aa3ef874db61d5a672b28eb0f69a966be0cd296bc73529b75c6223d0ae"),
    "privapp-adservices.xml": (
        "platform/packages/modules/AdServices", "apex/permissions/com.android.adservices.api.xml",
        "19fe7af0d32495f9076406b79c526b07b88247db1b52650d497634f23c9d97e1"),
    # Permission has no NOTICE; its Android.bp applies Android-Apache-2.0.
    "permission-LICENSE": (
        "platform/build/soong", "licenses/LICENSE",
        "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"),
    "extservices-NOTICE": (
        "platform/packages/modules/ExtServices", "NOTICE",
        "38751245389e1e23f73e6f5384b5cbe7fa972cc4410c5adc9c04b082a0b9561a"),
    "adservices-NOTICE": (
        "platform/packages/modules/AdServices", "NOTICE",
        "38751245389e1e23f73e6f5384b5cbe7fa972cc4410c5adc9c04b082a0b9561a"),
}
NOTICES = {"com.android.permission": "permission-LICENSE",
           "com.android.extservices": "extservices-NOTICE",
           "com.android.adservices": "adservices-NOTICE"}

# Unsigned SHA-256 of each reviewed Colab export: recipe 17895140, resolved.xml 55a20f3d...,
# with the two Connectivity lint baselines extended for THREAD_NETWORK_PRIVILEGED only.
# Review: export.py inspect, aapt2 package and components, privileged permissions within
# the r1 allowlists and the 16 KiB AArch64 ELF contract of the embedded JNI.
# ExtServices-sminus and AdServicesApk have no reviewed export yet: the APEX recipe
# produces them, and the signer refuses the profile until their bytes are reviewed.
APPROVED = {
    "PermissionController": "7fe88cd98934ddf5bab176a04645143f786a5462ff584ca187910cd23639f0cc",
    "SafetyCenterResources": "a16e3db21dad9b034e9c1d94742d3cc018932d668fb4465855ecc28dbfcbcd5c",
    "SdkSandbox": "d660521c72676aae12c39c4368f314e5a6522dc895ce7d8704272f4c6d54bdf9",
    # Reviewed from the 9652a8ef export with review_roles.py on 10 December 2026.
    "ExtServices-sminus": "fb3743209f0d61dd6f142b78eb3bf5302e7d7034f0ecf9701342524aa7d75573",
    "AdServicesApk": "db59af9bbb83785788a86385d63fcf130e4396536694ce6e1b40577655fe3157",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def destination(module):
    spec = ROLE_PACKAGES[module]
    return Path("apex", spec["apex"], spec["dir"], f"{module}@{BUILD_ID}", module + ".apk")


def allowlist_destination(module):
    spec = ROLE_PACKAGES[module]
    if spec["allowlist"] is None:
        return None
    return Path("apex", spec["apex"], "etc/permissions", ROLE_SOURCES[spec["allowlist"]][1].rsplit("/", 1)[1])


def plan(records, approved=APPROVED):
    """Check one export per role, a shared source manifest and reviewed bytes."""
    seen = {}
    for record in records:
        module = record["module"]
        require(module in ROLE_PACKAGES, f"unknown role package: {module}")
        require(module not in seen, f"duplicate candidate: {module}")
        seen[module] = record
    require(set(seen) == set(ROLE_PACKAGES), f"incomplete role set: missing {sorted(set(ROLE_PACKAGES) - set(seen))}")
    manifests = {r["sha256"]["resolved.xml"] for r in seen.values()}
    require(len(manifests) == 1, "candidates come from different source manifests")
    for module, record in seen.items():
        require("soong_product" in record, f"{module}: export predates the prebuilt-SDK product")
        require(record["apex"] == ROLE_PACKAGES[module]["apex"], f"{module}: unexpected APEX")
        require(approved.get(module) == record["sha256"]["candidate.apk"], f"unapproved candidate: {module}")
    return [seen[m] for m in ROLE_PACKAGES]


def check_elf(data, name):
    require(data[:4] == b"\x7fELF" and data[4] == 2 and data[5] == 1, f"{name}: not ELF64 little-endian")
    machine, = struct.unpack_from("<H", data, 18)
    require(machine == 183, f"{name}: not AArch64")
    phoff, = struct.unpack_from("<Q", data, 32)
    phentsize, phnum = struct.unpack_from("<HH", data, 54)
    loads = 0
    for i in range(phnum):
        kind, = struct.unpack_from("<I", data, phoff + i * phentsize)
        if kind == 1:
            align, = struct.unpack_from("<Q", data, phoff + i * phentsize + 48)
            require(align >= PAGE and align % PAGE == 0, f"{name}: PT_LOAD alignment {align} below 16 KiB")
            loads += 1
    require(loads > 0, f"{name}: no PT_LOAD")


def check_native(apk, module):
    """Embedded JNI must be AArch64, stored and page-aligned, matching the declared role."""
    with zipfile.ZipFile(apk) as archive, open(apk, "rb") as raw:
        libs = [i for i in archive.infolist() if i.filename.startswith("lib/")]
        require(bool(libs) == ROLE_PACKAGES[module]["jni"], f"{module}: unexpected native library set")
        for info in libs:
            require(info.filename.startswith("lib/arm64-v8a/") and info.filename.endswith(".so"),
                    f"{module}: native library outside arm64-v8a: {info.filename}")
            require(info.compress_type == zipfile.ZIP_STORED, f"{module}: compressed {info.filename}")
            raw.seek(info.header_offset + 26)
            name, extra = struct.unpack("<HH", raw.read(4))
            require((info.header_offset + 30 + name + extra) % PAGE == 0,
                    f"{module}: {info.filename} not 16 KiB aligned")
            check_elf(archive.read(info), info.filename)
        return [i.filename for i in libs]
