"""Build and verify only the connectivity closure used in the M05 diagnostic."""
import gzip
import html
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
P = runpy.run_path(str(HERE / "projection.py"))
A = P["APEX"]
C = runpy.run_path(str(HERE.parent / "connectivity.py"))
APP = C["PROFILE"]
ROOT, STORE, MODULE = A["ROOT"], A["STORE"], A["TETHERING"]
run, require, sha = A["run"], A["require"], A["sha"]
VERSION = 352090000
APK = "priv-app/ServiceConnectivityResources@AP3A.240905.015.A2/ServiceConnectivityResources.apk"
CERT = "349dffa1a6cb630f7d64e2b0ea810afad7f2d07d41213353e757d176828548d5"
SERVER = "8b3c8273f3ee72fec006e1a6c1bc84336930a47cc282dd1fe281f98fa535283f"
JNI = "38c499e8097439be324573d624fbf18f7b35bb683257e551b0b7bf2509a2c47b"
CLASSPATHS = {
    "bootclasspath.pb": "5147574d2d632c7666cf4f2de5d74c91f90b9a56acbd1c43cac6a242ca3c4b5a",
    "systemserverclasspath.pb": "7ce69273b096935598617640caa4d4d8d79cf90bc158fa0af9e6f44df18124ce",
}

COMPAT = "etc/compatconfig/connectivity-platform-compat-config.xml"
COMPAT_SHA256 = "7c19e4169d2ddae83d7668dba2637204931f00c9b2d5c08030d53949e9e1c4e3"
PUBLISHED_ROOT = "863dc66e3054683623daf7abdcd0666657bf32564271ffa794bc2381dbc0192f"
PUBLISHED_RECORD = "0b834bb60f1fb81547c5bad01ac6e0376b077adc187adb2be8e38bf380b1e892"
PUBLISHED_ENTRIES = "9aed7bd835316735ee38842c6bf4aa385f77322f0234e5a734fcd902c3cfad86"
PUBLISHED_APK = "cd7139de03bb54ab18407be51fae60221986c172ea39a84bd57f7bab850a51f4"


def reference_compat(work):
    """Recover the generated XML from the same fixed Android image, once."""
    obj = STORE.object_path(COMPAT_SHA256)
    if obj.exists():
        require(sha(obj) == COMPAT_SHA256, "changed compat config object")
        return
    image = A["SDK"] / "system-images/android-35/google_apis_ps16k/arm64-v8a/system.img"
    expected, = [line.partition("=")[2] for line in (ROOT / "tests/differential/reference.lock").read_text().splitlines()
                 if line.startswith("sha256_system.img=")]
    require(sha(image) == expected, "reference image digest differs")
    debugfs = os.environ.get("AETHER_DEBUGFS", "/opt/homebrew/opt/e2fsprogs/sbin/debugfs")
    def extract(device, path, dest, digest):
        with dest.open("xb") as out:
            subprocess.run([debugfs, "-R", "cat " + path, str(device)], stdout=out, check=True)
        require(sha(dest) == digest, "reference member digest differs")
    def unpack(source, member, dest, digest):
        with zipfile.ZipFile(source) as archive:
            require(archive.namelist().count(member) == 1 and archive.getinfo(member).file_size <= 64 * 1024**2,
                    "unexpected reference member")
            dest.write_bytes(archive.read(member))
        require(sha(dest) == digest, "reference APEX digest differs")
    with tempfile.TemporaryDirectory(dir=work) as tmp:
        scratch = Path(tmp)
        capex, apex, payload = (scratch / name for name in ("tethering.capex", "tethering.apex", "tethering.ext4"))
        extract(f"{image}?offset=3145728", "/system/apex/com.google.android.tethering.capex", capex,
                "45b3a2f265a134a3d142ca0f83af197860ece2beaea73e592db200fd323bfa75")
        unpack(capex, "original_apex", apex, "1e52a8aa8beb40008f7a78989f0cf4811772d493ace1922cc4b42561a5db4a1f")
        unpack(apex, "apex_payload.img", payload, "fcc4df2a36c52627215b7b1520e77138bcf4682787d4c48199b840cba599e58e")
        xml = scratch / Path(COMPAT).name
        extract(payload, "/" + COMPAT, xml, COMPAT_SHA256)
        STORE.put(xml, COMPAT_SHA256)
    print("compat config", COMPAT_SHA256, flush=True)


def reuse_resources(tree, projection):
    """Preserve the already signed APK when only the APEX payload changes."""
    require(projection.name == PUBLISHED_ROOT and projection == ROOT / "target/store/apex" / PUBLISHED_ROOT
            and projection.resolve() == projection, "unexpected prior projection")
    require(sha(projection / "record.json") == PUBLISHED_RECORD and sha(projection / "entries.tsv") == PUBLISHED_ENTRIES,
            "prior inventory differs")
    record = json.loads((projection / "record.json").read_text())
    P["verify_existing"](projection, record, P["load_pins"]())
    apk = projection / "tree" / APK
    require(sha(apk) == PUBLISHED_APK, "prior resource APK differs")
    cert = run(A["APKSIGNER"], "verify", "-v", "--print-certs", apk)
    require("Signer #1 certificate SHA-256 digest: " + CERT in cert and "(APK Signature Scheme v3): true" in cert,
            "wrong prior resource signer")
    run(A["ZIPALIGN"], "-c", "-P", "16", "4", apk)
    STORE.put(apk, PUBLISHED_APK)
    STORE.materialize(PUBLISHED_APK, tree / APK)
    print("reused APK", PUBLISHED_APK, flush=True)


def materialize(tree, assets, classpaths):
    entries = {"javalib/service-connectivity.jar": SERVER}
    prefix = f"/apex/{MODULE}/"
    for lock in ("activity-system-server-classpath.lock", "activity-connectivity-native.lock"):
        for line in (ROOT / "tests/differential" / lock).read_text().splitlines():
            digest, path = line.split()
            if path.startswith(prefix):
                entries[path[len(prefix):]] = digest
    entries["lib64/libservice-connectivity.so"] = JNI
    entries[COMPAT] = COMPAT_SHA256
    for name, digest in CLASSPATHS.items():
        entries["etc/classpaths/" + name] = digest
    for path, digest in entries.items():
        dest = tree / path
        dest.parent.mkdir(exist_ok=True, parents=True)
        if not STORE.object_path(digest).exists():
            source = assets / dest.name
            if digest == JNI:
                source = ROOT / "target/differential/network-stats" / dest.name
            if dest.name in CLASSPATHS:
                source = classpaths / dest.name
            STORE.put(source, digest)
        STORE.materialize(digest, dest)
    return entries


def sign_resources(tree, work):
    auth = APP["check_authority"](apps=True)
    require(APP["certificate"](auth, C["PACKAGE"]) == CERT, "unexpected APK identity")
    for path, digest in APP["TOOLS_LOCK"].items():
        if path.name in ("zipalign", "apksigner.jar"):
            require(sha(path) == digest, "unexpected signer tool")
    dest = tree / APK
    dest.parent.mkdir(parents=True)
    APP["sign"](auth, C["PACKAGE"], C["build"](), dest, work)
    print("APK", sha(dest), flush=True)


def assemble(rt, resolved, work, tree, entries):
    auth = A["check_authority"]()
    pem = auth / f"{MODULE}.payload.pem"
    require(pem.lstat().st_mode == 0o100600 and pem.owner() == auth.owner(), "unsafe payload key")
    pin = P["load_pins"]()[MODULE]
    require(pin["state"] == "active" and A["container_certificate"](auth, MODULE) == pin["container_certificate"],
            "untrusted container identity")
    public = work / f"{MODULE}.avbpubkey"
    A["payload_public"](rt, auth, MODULE, public)
    require(sha(public) == pin["payload_key"], "unexpected payload key")
    for project, path, digest, name in (
        ("packages/modules/Connectivity", "Tethering/apex/AndroidManifest.xml",
         "c832f77324f29b27ee9a73ebbe59a1cff138626bc4ddcc80c0b6d15ef7762a18", "AndroidManifest.xml"),
        ("packages/modules/Connectivity", "Tethering/apex/manifest.json",
         "b1c38ee87474737aa388f48308eea9a1e08b98c3967cad2b2fc691df34491e40", "manifest.json"),
        ("system/sepolicy", "apex/com.android.tethering-file_contexts",
         "cf93d7f4b3353d870d08a5c95edcac264140e8ad763a42a3e7f0faf0238b30be", "file_contexts"),
    ):
        A["fetch"](project, A["pinned"](resolved, project), path, digest, work / name)
    manifest = work / "apex_manifest.pb"
    run(rt["python"], "-c", """import sys,json,pathlib
sys.path.insert(0,sys.argv[1])
from apex_manifest_pb2 import ApexManifest
source=pathlib.Path(sys.argv[2]).read_text()
m=json.loads(''.join(l for l in source.splitlines() if not l.lstrip().startswith('//')))
if m!={'name':sys.argv[4],'version':0}: raise ValueError(m)
pathlib.Path(sys.argv[3]).write_bytes(ApexManifest(name=m['name'],version=int(sys.argv[5])).SerializeToString())
""", rt["apexer"].parent, work / "manifest.json", manifest, MODULE, VERSION)
    rules = ["/ 1000 1000 0755", "/apex_manifest.pb 1000 1000 0644"]
    for item in sorted(tree.rglob("*")):
        rules.append("/" + str(item.relative_to(tree)) + (" 0 2000 0755" if item.is_dir() else " 1000 1000 0644"))
    config = work / "canned_fs_config"
    config.write_text("\n".join(rules) + "\n")
    assets = work / "assets"
    assets.mkdir()
    notice = ("Local test only. Android Open Source Project, Apache License 2.0.\n"
              "ServiceConnectivityResources android-15.0.0_r1. NetworkStats JNI adapted locally.\n"
              "Other binaries from the pinned Android 15 reference. No redistribution.\n"
              + "\n".join(f"{path} {digest}" for path, digest in sorted(entries.items())))
    (assets / "NOTICE.html.gz").write_bytes(gzip.compress(("<pre>" + html.escape(notice) + "</pre>").encode(),
                                                        mtime=0))
    unsigned = work / f"{MODULE}.unsigned.apex"
    run(rt["python"], rt["apexer"], "--include_build_info", "--do_not_check_keyname",
        "--manifest", manifest, "--android_manifest", work / "AndroidManifest.xml",
        "--min_sdk_version", 30, "--target_sdk_version", 35,
        "--file_contexts", work / "file_contexts", "--canned_fs_config", config,
        "--key", pem, "--pubkey", public, "--assets_dir", assets,
        "--android_jar_path", A["SDK"] / "platforms/android-35/android.jar",
        "--payload_type", "image", "--payload_fs_type", "ext4", "--apexer_tool_path", rt["bin"], tree, unsigned)
    info = work / "apex_build_info.pb"
    with zipfile.ZipFile(unsigned) as z:
        info.write_bytes(z.read("apex_build_info.pb"))
    return A["sign_container"](rt, auth, MODULE, work, unsigned, info)


def main(tool_dir, resolved, assets, classpaths, published=None):
    require(sha(resolved) == "9652a8efe234b0781b9f3111f011aac04da436110c1b01e9a8f94280b52b8157", "wrong export")
    rt = A["env"](tool_dir, resolved)
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
        work = Path(tmp)
        tree = work / "image"
        reference_compat(work)
        entries = materialize(tree, assets, classpaths)
        if published is None:
            sign_resources(tree, work)
        else:
            reuse_resources(tree, published)
        entries[APK] = sha(tree / APK)
        signed = assemble(rt, resolved, work, tree, entries)
        final, record, status = P["project"](rt, signed, MODULE, ROOT / "target/store/apex", P["load_pins"]())
        print(final, record["container_sha256"], sha(final / "entries.tsv"), status)
        for path in tree.rglob("*"):
            if path.is_file():
                require(sha(path) == sha(final / "tree" / path.relative_to(tree)), "payload mismatch")
        print(P["check_classpaths"](assets / "classpaths.txt", [final]))


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
