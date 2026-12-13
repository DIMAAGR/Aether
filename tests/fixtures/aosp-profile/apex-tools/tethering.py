"""Build and verify only the connectivity closure used in the M05 diagnostic."""
import gzip
import html
from pathlib import Path
import runpy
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


def materialize(tree, assets, classpaths):
    entries = {"javalib/service-connectivity.jar": SERVER}
    prefix = f"/apex/{MODULE}/"
    for lock in ("activity-system-server-classpath.lock", "activity-connectivity-native.lock"):
        for line in (ROOT / "tests/differential" / lock).read_text().splitlines():
            digest, path = line.split()
            if path.startswith(prefix):
                entries[path[len(prefix):]] = digest
    entries["lib64/libservice-connectivity.so"] = JNI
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


def main(tool_dir, resolved, assets, classpaths):
    require(sha(resolved) == "9652a8efe234b0781b9f3111f011aac04da436110c1b01e9a8f94280b52b8157", "wrong export")
    rt = A["env"](tool_dir, resolved)
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
        work = Path(tmp)
        tree = work / "image"
        entries = materialize(tree, assets, classpaths)
        sign_resources(tree, work)
        signed = assemble(rt, resolved, work, tree, entries)
        final, record, status = P["project"](rt, signed, MODULE, ROOT / "target/store/apex", P["load_pins"]())
        print(final, record["container_sha256"], sha(final / "entries.tsv"), status)
        for path in tree.rglob("*"):
            if path.is_file():
                require(sha(path) == sha(final / "tree" / path.relative_to(tree)), "payload mismatch")
        print(P["check_classpaths"](assets / "classpaths.txt", [final]))


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
