#!/usr/bin/env python3
"""Run the r1 apexer, unmodified, on the Mac for the role APEX.

usage:
  apex.py equivalence WORK EXPORT     rebuild the unsigned payload of an exported
                                      APEX and compare it with the reference
  apex.py init-authority              create the local APEX identities, once
  apex.py assemble WORK EXPORT PROFILE
                                      assemble and sign the APEX with the role
                                      APKs of PROFILE and the local identities

The runtime is apexer.py, apex_manifest.py and the two protos of system/apex,
manifest.py of build/soong and mke2fs.conf of system/extras, fetched at the
revisions of the export's resolved.xml and checked against the digests below.
The protos are compiled by grpcio-tools into a virtual environment installed
from requirements.txt with pinned hashes. The tools are the macOS builds of
mke2fs, e2fsdroid, resize2fs and sefcontext_compile from apex-tools/run.sh,
the avbtool.py of external/avb at the same revision and the SDK aapt2. Tools
reach the work directory as clones from the shared artifact store.

The equivalence runs apexer with --unsigned_payload_only on the exported
image tree, file_contexts, canned_fs_config and apex_manifest.pb, the inputs
Soong gave apexer on Linux. The filesystem must equal the reference payload
byte for byte, before the AVB footer. The hashtree is then recomputed unsigned
with the salt apexer derives from the manifest, and must equal the reference
tree and root digest. The reference signature uses the public r1 test key and
is not part of the comparison.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import secrets
import shutil
import stat
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
ARTIFACTS = runpy.run_path(str(ROOT / "tests/support/artifacts.py"))
STORE = ARTIFACTS["Store"]()
SDK = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
HOST_TOOLS = ROOT / "target/differential/aet-030-apex-host-tools-clean/out/bin"

# (project, path, sha256) at the revision resolved.xml pins for the project.
SOURCES = (
    ("system/apex", "apexer/apexer.py", "f2b6c221b91778dc370533219fd1c28e5e3170d58d3e0a8ac932273010f01899"),
    ("system/apex", "apexer/apex_manifest.py", "7654d946b0de668dbdf03fe4fa36cfed3bb357f080aa17b37c5d08a76da512f9"),
    ("system/apex", "proto/apex_manifest.proto", "0636a5056a9f4b3fd8bda4cac83b060fffc81ee54dee36cb9162e0d00e6eb8bb"),
    ("system/apex", "proto/apex_build_info.proto", "6fe328a24674e1402ed94b6e538aabe446638ec82c7cf1fe2ff362f5a1cf89d3"),
    ("build/soong", "scripts/manifest.py", "2cb629cb1e4d7f71e5dcc75e5ac5686cd5e887b031d8fe70232c647c1a3be31b"),
    ("system/extras", "ext4_utils/mke2fs.conf", "ad58a58dcdd24d85055814ca9cac67db89d4e67c434e96774bdce0d0a007d067"),
    ("external/avb", "avbtool.py", "78a50c8620985709f2e131cf948dcd66ecc43f09ed735e09d75751a7e21e4eb8"),
)
TOOLS = {
    "mke2fs": (HOST_TOOLS / "mke2fs", "0194f562b89b1aa2d5932cf830ae7448f4cf1a2608877f56fa5c5031afd5bcc7"),
    "e2fsdroid": (HOST_TOOLS / "e2fsdroid", "2d922eb50574fec4b6fd89a8ded8a35fc06f5b6a47f87f454dee3d934eb4bccc"),
    "resize2fs": (HOST_TOOLS / "resize2fs", "840e17a2ff72bccf75d7e561d2fac9660e4594c34741dcd5c7a4ed9331e3f0bc"),
    "sefcontext_compile": (HOST_TOOLS / "sefcontext_compile",
                           "368e2b6c6dbbc4bc1a35dd8f1465fd8bb1c383159c65ca412dbde6ab7f94c2b4"),
    "aapt2": (SDK / "build-tools/35.0.0/aapt2", "729a6a8deba828992c50cb448d4ef3947003ec5a0d1deead7534897c8fc3486f"),
}
EXPORT_FILES = ("image.zip", "file_contexts", "canned_fs_config", "apex_manifest.pb", "reference-devkey.apex",
                "resolved.xml")


def require(condition, message):
    if not condition:
        raise SystemExit(f"apex: {message}")


def sha(path):
    return ARTIFACTS["sha256_file"](path)


def run(*args, env=None, **kw):
    result = subprocess.run([str(a) for a in args], capture_output=True, text=True,
                            env={**os.environ, **(env or {})}, **kw)
    require(result.returncode == 0, f"{Path(str(args[0])).name} falhou\n{result.stdout}\n{result.stderr}")
    return result.stdout


def pinned(resolved, project):
    for node in ET.parse(resolved).getroot().iter("project"):
        if node.get("path", node.get("name")) == project:
            return node.get("revision")
    raise SystemExit(f"apex: {project} ausente em {resolved}")


def fetch(project, revision, path, digest, dest):
    """A pinned upstream file, kept as a store object and cloned to DEST."""
    obj = STORE.object_path(digest)
    if not obj.exists():
        url = f"https://android.googlesource.com/platform/{project}/+/{revision}/{path}?format=TEXT"
        with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
            raw = Path(tmp) / "raw"
            raw.write_bytes(__import__("base64").b64decode(run("curl", "-fsSL", url)))
            STORE.put(raw, digest)
    STORE.materialize(digest, dest, mode=0o644, replace=True)


def env(work, resolved):
    """Prepare WORK/apexer, WORK/bin and WORK/venv. Idempotent; every input is rechecked."""
    work = Path(work).resolve()
    apexer, bin_dir, venv = work / "apexer", work / "bin", work / "venv"
    for d in (apexer, bin_dir):
        d.mkdir(parents=True, exist_ok=True)
    proto = work / "proto"
    proto.mkdir(exist_ok=True)
    for project, path, digest in SOURCES:
        dest = (proto if path.endswith(".proto") else apexer) / Path(path).name
        fetch(project, pinned(resolved, project), path, digest, dest)
    python = venv / "bin/python"
    if not python.exists():
        run(sys.executable, "-m", "venv", venv)
        run(python, "-m", "pip", "install", "-q", "--require-hashes", "--only-binary=:all:", "--no-deps",
            "-r", HERE / "requirements.txt")
    run(python, "-m", "grpc_tools.protoc", f"--proto_path={proto}", f"--python_out={apexer}",
        proto / "apex_manifest.proto", proto / "apex_build_info.proto")
    for name, (source, digest) in TOOLS.items():
        if not source.exists() and source.parent == HOST_TOOLS:
            source.parent.mkdir(exist_ok=True, parents=True)
            STORE.materialize(digest, source, mode=0o755)
        require(sha(source) == digest, f"ferramenta divergente: {name}")
        dest = bin_dir / name
        if not dest.exists() or sha(dest) != digest:
            dest.unlink(missing_ok=True)
            ARTIFACTS["clone"](source, dest)
    avbtool = bin_dir / "avbtool"
    avbtool.write_text(f'#!/bin/sh\nexec "{python}" "{apexer / "avbtool.py"}" "$@"\n')
    avbtool.chmod(0o755)
    return {"apexer": apexer / "apexer.py", "python": python, "bin": bin_dir, "avbtool": avbtool}


def export_inputs(export):
    export = Path(export)
    record = json.loads((export / "candidate.json").read_text())
    require(record.get("kind") == "apex", f"não é uma exportação APEX: {export}")
    for name in EXPORT_FILES:
        require(sha(export / name) == record["sha256"][name], f"exportação adulterada: {name}")
    return record


def unpack_tree(image_zip, dest):
    """The image.apex tree with the zip's modes; export.py refused links and specials."""
    with zipfile.ZipFile(image_zip) as z:
        for info in z.infolist():
            target = dest / info.filename
            require(target.resolve().is_relative_to(dest.resolve()), f"caminho fora da árvore: {info.filename}")
            if info.is_dir():
                target.mkdir(parents=True, exist_ok=True)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(z.read(info))
            mode = (info.external_attr >> 16) & 0o7777
            if mode:
                os.chmod(target, mode)


def avb_info(rt, image):
    info = run(rt["avbtool"], "info_image", "--image", image)
    keys = ("Original image size", "Tree Offset", "Tree Size", "Salt", "Root Digest", "Hash Algorithm")
    return {k: re.search(rf"{k}:\s+(\S+)", info).group(1) for k in keys}


def equivalence(work, export):
    rt = env(work, Path(export) / "resolved.xml")
    record = export_inputs(export)
    export = Path(export).resolve()
    out = Path(work).resolve() / "equivalence" / record["module"]
    if out.exists():
        subprocess.run(["rm", "-rf", out], check=True)
    out.mkdir(parents=True)
    tree = out / "image"
    unpack_tree(export / "image.zip", tree)
    payload = out / "unsigned-payload.img"
    run(rt["python"], rt["apexer"], "--force", "--manifest", export / "apex_manifest.pb",
        "--file_contexts", export / "file_contexts", "--canned_fs_config", export / "canned_fs_config",
        "--payload_type", "image", "--payload_fs_type", "ext4", "--unsigned_payload_only",
        "--apexer_tool_path", rt["bin"], tree, payload)
    with zipfile.ZipFile(export / "reference-devkey.apex") as z:
        z.extract("apex_payload.img", out)
    reference = out / "apex_payload.img"
    ref = avb_info(rt, reference)
    size = int(ref["Original image size"])
    with open(reference, "rb") as f:
        ref_fs = f.read(size)
    mac_fs = payload.read_bytes()
    salt = hashlib.sha256((export / "apex_manifest.pb").read_bytes()).hexdigest()
    treed = out / "mac-hashtree.img"
    ARTIFACTS["clone"](payload, treed)
    run(rt["avbtool"], "add_hashtree_footer", "--image", treed, "--partition_name", "payload",
        "--do_not_generate_fec", "--hash_algorithm", "sha256", "--salt", salt)
    mac = avb_info(rt, treed)
    off, length = int(ref["Tree Offset"]), int(ref["Tree Size"])
    with open(reference, "rb") as f, open(treed, "rb") as g:
        f.seek(off)
        g.seek(int(mac["Tree Offset"]))
        tree_equal = f.read(length) == g.read(int(mac["Tree Size"]))
    result = {
        "module": record["module"], "export": record["sha256"]["reference-devkey.apex"],
        "filesystem_bytes": {"reference": size, "mac": len(mac_fs)},
        "filesystem_sha256": {"reference": hashlib.sha256(ref_fs).hexdigest(),
                              "mac": hashlib.sha256(mac_fs).hexdigest()},
        "byte_identical": ref_fs == mac_fs,
        "salt_from_manifest_equal": salt == ref["Salt"],
        "hashtree": {"reference": ref, "mac": mac, "bytes_equal": tree_equal,
                     "root_equal": ref["Root Digest"] == mac["Root Digest"]},
        "inputs": {name: record["sha256"][name] for name in EXPORT_FILES},
        "runtime": {p: d for _, p, d in SOURCES},
        "tools": {name: digest for name, (_, digest) in TOOLS.items()},
    }
    (out / "equivalence.json").write_text(json.dumps(result, indent=1, sort_keys=True))
    print(f"{record['module']} byte_identical={result['byte_identical']} bytes={size}/{len(mac_fs)} "
          f"salt_equal={result['salt_from_manifest_equal']} tree_equal={tree_equal} "
          f"root_equal={result['hashtree']['root_equal']}")
    return result


# Local identities: one payload key (AVB, SHA256_RSA4096 as apexer uses) and
# one container key per module, distinct, kept only in the Git administrative
# directory of this checkout.
MODULES = ("com.android.permission", "com.android.extservices", "com.android.adservices")
APKSIGNER = SDK / "build-tools/35.0.0/apksigner"
ZIPALIGN = SDK / "build-tools/35.0.0/zipalign"
DEBUGFS = Path(os.environ.get("DEBUGFS", "/opt/homebrew/opt/e2fsprogs/sbin/debugfs"))


def identity():
    git_dir = Path(run("git", "-C", ROOT, "rev-parse", "--absolute-git-dir").strip())
    return git_dir / "aether-m05-fixture-apex-authority-v1"


def init_authority():
    auth = identity()
    require(not os.path.lexists(auth), "autoridade APEX já existe")
    old = os.umask(0o077)
    try:
        with tempfile.TemporaryDirectory(dir=auth.parent) as tmp:
            staged = Path(tmp) / "authority"
            staged.mkdir(mode=0o700)
            (staged / "password").write_text(secrets.token_urlsafe(48) + "\n")
            for module in MODULES:
                run("openssl", "genrsa", "-out", staged / f"{module}.payload.pem", "4096")
                run("keytool", "-genkeypair", "-keystore", staged / "container.p12", "-storetype", "PKCS12",
                    "-storepass:file", staged / "password", "-alias", module, "-keyalg", "RSA",
                    "-keysize", "4096", "-validity", "3650", "-dname", f"CN=Aether M05 APEX {module}")
            staged.rename(auth)
    finally:
        os.umask(old)


TETHERING = "com.android.tethering"


def add_tethering():
    """Extend only the local fixture identities. Never overwrite a payload key."""
    import fcntl
    auth = check_authority()
    with (auth / "password").open("rb") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        store = auth / "container.p12"
        payload = auth / f"{TETHERING}.payload.pem"
        profile = runpy.run_path(str(HERE.parent / "build.py"))
        present = profile["aliases"](store, auth / "password")
        require(present in (set(MODULES), {*MODULES, TETHERING}), "unexpected container aliases")
        pins = runpy.run_path(str(HERE / "projection.py"))["load_pins"]()
        before = {m: container_certificate(auth, m) for m in present}
        for m in present:
            require(m not in pins or pins[m]["container_certificate"] == before[m], "container identity changed")
            public = run("openssl", "rsa", "-in", auth / f"{m}.payload.pem", "-pubout")
            if m in pins:
                require(pins[m]["pem"].read_text() == public, "payload identity changed")
        if TETHERING in present:
            return
        require(TETHERING not in pins and not os.path.lexists(payload), "partial or missing tethering authority")
        with tempfile.TemporaryDirectory(dir=auth) as tmp:
            staged = Path(tmp)
            shutil.copyfile(store, staged / store.name)
            (staged / store.name).chmod(0o600)
            (staged / "password").symlink_to(auth / "password")
            run("openssl", "genrsa", "-out", staged / payload.name, "4096")
            (staged / payload.name).chmod(0o600)
            run("keytool", "-genkeypair", "-keystore", staged / store.name, "-storetype", "PKCS12",
                "-storepass:file", auth / "password", "-alias", TETHERING, "-keyalg", "RSA",
                "-keysize", "4096", "-validity", "3650", "-dname", f"CN=Aether M05 APEX {TETHERING}")
            require(profile["aliases"](staged / store.name, auth / "password") == present | {TETHERING},
                    "unexpected staged aliases")
            for m, der in before.items():
                require(container_certificate(staged, m) == der, "rotated identity")
            require(container_certificate(staged, TETHERING) not in before.values(), "reused certificate")
            os.link(staged / payload.name, payload)
            try:
                os.replace(staged / store.name, store)
            except OSError:
                payload.unlink()
                raise
        print("preserved all original container certificates and payloads, added tethering")


def check_authority():
    auth = identity()
    paths = [(auth, stat.S_IFDIR | 0o700), (auth / "password", stat.S_IFREG | 0o600),
             (auth / "container.p12", stat.S_IFREG | 0o600)]
    modules = MODULES
    if os.path.lexists(auth / f"{TETHERING}.payload.pem"):
        modules += (TETHERING,)
    paths += [(auth / f"{m}.payload.pem", stat.S_IFREG | 0o600) for m in modules]
    for path, mode in paths:
        info = path.lstat()
        require(info.st_uid == os.getuid() and info.st_mode == mode, f"autoridade APEX insegura: {path.name}")
    return auth


def container_certificate(auth, module):
    der = subprocess.run(["keytool", "-exportcert", "-keystore", auth / "container.p12",
                          "-storepass:file", auth / "password", "-alias", module],
                         check=True, capture_output=True).stdout
    return hashlib.sha256(der).hexdigest()


def modulus(*args):
    return run("openssl", *args, "-modulus", "-noout").strip()


def payload_public(rt, auth, module, dest):
    run(rt["avbtool"], "extract_public_key", "--key", auth / f"{module}.payload.pem", "--output", dest)


def unpack_payload(image, dest):
    Path(dest).mkdir(parents=True)
    run(DEBUGFS, "-R", f"rdump / {dest}", image)


def stored_offsets(z, data):
    """Data offset of each uncompressed entry. The local header, not the
    central directory, carries the padding zipalign adds."""
    offsets = {}
    for info in z.infolist():
        header = data[info.header_offset:info.header_offset + 30]
        require(len(header) == 30 and header[:4] == b"PK\x03\x04", f"cabeçalho local inválido: {info.filename}")
        if info.compress_type == zipfile.ZIP_STORED:
            offsets[info.filename] = info.header_offset + 30 + int.from_bytes(header[26:28], "little") + \
                int.from_bytes(header[28:30], "little")
    return offsets


def tree_digests(root):
    out = {}
    for d, _, names in os.walk(root):
        for n in names:
            p = Path(d, n)
            out[str(p.relative_to(root))] = sha(p)
    return out


def sign_container(rt, auth, module, out, unsigned, build_info):
    # Soong signs APEX with signapk -a 4096: every stored entry is page aligned.
    aligned = out / f"{module}.aligned.apex"
    run(ZIPALIGN, "-f", "4096", unsigned, aligned)
    min_sdk = run(rt["python"], "-c", "import sys; sys.path.insert(0, sys.argv[1]); import apex_build_info_pb2 as b; "
                  "i = b.ApexBuildInfo(); i.ParseFromString(open(sys.argv[2], 'rb').read()); print(i.min_sdk_version)",
                  rt["apexer"].parent, build_info).strip()
    signed = out / f"{module}.apex"
    run(APKSIGNER, "sign", "--ks", auth / "container.p12", "--ks-pass", f"file:{auth / 'password'}",
        "--ks-key-alias", module, "--v1-signer-name", "CERT", "--min-sdk-version", min_sdk,
        "--v1-signing-enabled", "true",
        "--v2-signing-enabled", "false", "--v3-signing-enabled", "true", "--v4-signing-enabled", "false",
        "--alignment-preserved", "true", "--out", signed, aligned)
    return signed


def assemble(work, export, profile):
    """Steps 3 to 6 of the audit order: the role APKs already signed by build.py
    replace the test-key APKs of the exported tree; apexer builds the payload
    and the container with the module payload key; apksigner signs the
    container with the module container key."""
    auth = check_authority()
    export = Path(export).resolve()
    rt = env(work, export / "resolved.xml")
    record = export_inputs(export)
    module = record["module"]
    require(module in MODULES, f"módulo fora do perfil: {module}")
    contributed = Path(profile).resolve() / "apex" / module
    out = Path(work).resolve() / "assembly" / module
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    tree = out / "image"
    unpack_tree(export / "image.zip", tree)
    image_apks = sorted(str(p.relative_to(tree)) for p in tree.rglob("*.apk"))
    profile_apks = sorted(str(p.relative_to(contributed)) for p in contributed.rglob("*.apk"))
    require(image_apks == profile_apks, f"papéis divergentes: {image_apks} != {profile_apks}")
    for rel in image_apks:
        ARTIFACTS["replace_file"](contributed / rel, tree / rel)
    for xml in contributed.glob("etc/permissions/*.xml"):
        require(xml.read_bytes() == (tree / xml.relative_to(contributed)).read_bytes(),
                f"allowlist divergente da exportação: {xml.name}")
    with zipfile.ZipFile(export / "reference-devkey.apex") as z:
        build_info = out / "reference-build-info.pb"
        build_info.write_bytes(z.read("apex_build_info.pb"))
    assets = out / "assets"
    assets.mkdir()
    ARTIFACTS["clone"](export / "NOTICE.html.gz", assets / "NOTICE.html.gz")
    pem = auth / f"{module}.payload.pem"
    avbpubkey = out / f"{module}.avbpubkey"
    payload_public(rt, auth, module, avbpubkey)
    unsigned = out / f"{module}.unsigned.apex"
    run(rt["python"], rt["apexer"], "--force", "--include_build_info", "--do_not_check_keyname",
        "--build_info", build_info,
        "--manifest", export / "apex_manifest.pb", "--file_contexts", export / "file_contexts",
        "--canned_fs_config", export / "canned_fs_config", "--key", pem, "--pubkey", avbpubkey,
        "--assets_dir", assets, "--android_jar_path", SDK / "platforms/android-35/android.jar",
        "--payload_type", "image", "--payload_fs_type", "ext4", "--apexer_tool_path", rt["bin"],
        tree, unsigned)
    signed = sign_container(rt, auth, module, out, unsigned, build_info)
    report = verify(rt, auth, export, record, signed, tree, out)
    report["apex_sha256"] = sha(signed)
    (out / "assembly.json").write_text(json.dumps(report, indent=1, sort_keys=True))
    print(f"{module} apex={report['apex_sha256']} container={report['container_certificate'][:16]} "
          f"payload_key={report['payload_public_key'][:16]} refusals={report['refusals']}")
    return report


def verify(rt, auth, export, record, signed, tree, out):
    module = record["module"]
    report = {"module": module}
    result = run(APKSIGNER, "verify", "-v", "--print-certs", signed)
    certs = re.findall(r"Signer #\d+ certificate SHA-256 digest: ([0-9a-f]+)", result)
    expected_cert = container_certificate(auth, module)
    require(certs == [expected_cert] and "(APK Signature Scheme v3): true" in result, "assinatura do contêiner")
    report["container_certificate"] = expected_cert
    pem = auth / f"{module}.payload.pem"
    with zipfile.ZipFile(signed) as z:
        names = sorted(z.namelist())
        with zipfile.ZipFile(export / "reference-devkey.apex") as ref:
            require(names == sorted(ref.namelist()), f"entradas divergentes: {names}")
            report["same_entries_as_reference"] = True
            report["equal_to_reference"] = {n: z.read(n) == ref.read(n) for n in names
                                            if n not in ("apex_payload.img",) and not n.startswith("META-INF/")}
        stored = stored_offsets(z, signed.read_bytes())
        require({"apex_payload.img", "resources.arsc"} <= set(stored)
                and not any(offset % 4096 for offset in stored.values()), f"entradas desalinhadas: {stored}")
        require(z.read("apex_manifest.pb") == (export / "apex_manifest.pb").read_bytes(), "manifesto do contêiner")
        payload = out / "signed-payload.img"
        payload.write_bytes(z.read("apex_payload.img"))
        require(z.read("apex_pubkey") == (out / f"{module}.avbpubkey").read_bytes(), "apex_pubkey")
    run(rt["avbtool"], "verify_image", "--image", payload, "--key", pem)
    info = run(rt["avbtool"], "info_image", "--image", payload)
    salt = hashlib.sha256((export / "apex_manifest.pb").read_bytes()).hexdigest()
    fields = {k: re.search(rf"^\s*{k}:\s+(\S+)", info, re.M).group(1) for k in ("Algorithm", "Salt", "Hash Algorithm")}
    require(fields == {"Algorithm": "SHA256_RSA4096", "Salt": salt, "Hash Algorithm": "sha256"}
            and re.findall(r"Prop: apex\.key -> '([^']*)'", info) == [module], f"metadados AVB: {fields}")
    report["payload_public_key"] = hashlib.sha256((out / f"{module}.avbpubkey").read_bytes()).hexdigest()
    container_pub = run("bash", "-c", 'keytool -exportcert -rfc -keystore "$1" -storepass:file "$2" -alias "$3" '
                        '| openssl x509 -modulus -noout', "_", auth / "container.p12", auth / "password", module)
    require(container_pub.strip() != modulus("rsa", "-in", pem), "chaves de payload e contêiner iguais")
    badging = run(SDK / "build-tools/35.0.0/aapt2", "dump", "badging", signed)
    require(f"package: name='{module}' versionCode='352090000'" in badging, "identidade do contêiner")
    contents = out / "contents"
    unpack_payload(payload, contents)
    expected = tree_digests(tree)
    actual = tree_digests(contents)
    actual.pop("apex_manifest.pb", None)
    actual = {k: v for k, v in actual.items() if not k.startswith("lost+found")}
    require(actual == expected, "conteúdo do payload diverge da árvore montada")
    report["payload_files"] = len(expected)
    # Refusals: a flipped payload byte, another module's payload key, another
    # module's container certificate.
    refusals = {}
    tampered = out / "tampered-payload.img"
    data = bytearray(payload.read_bytes())
    data[4096 * 3] ^= 1
    tampered.write_bytes(data)
    refusals["payload_byte"] = subprocess.run([rt["avbtool"], "verify_image", "--image", tampered, "--key", pem],
                                              capture_output=True).returncode != 0
    tampered.unlink()
    other = next(m for m in MODULES if m != module)
    refusals["other_payload_key"] = subprocess.run(
        [rt["avbtool"], "verify_image", "--image", payload, "--key", auth / f"{other}.payload.pem"],
        capture_output=True).returncode != 0
    refusals["other_container_cert"] = container_certificate(auth, other) not in certs
    require(all(refusals.values()), f"recusa ausente: {refusals}")
    report["refusals"] = refusals
    payload.unlink()
    return report


def main():
    if sys.argv[1:] == ["add-tethering"]:
        add_tethering()
        return
    if sys.argv[1:] == ["init-authority"]:
        init_authority()
        print(identity())
        return
    if len(sys.argv) == 5 and sys.argv[1] == "assemble":
        assemble(sys.argv[2], sys.argv[3], sys.argv[4])
        return
    if len(sys.argv) == 4 and sys.argv[1] == "equivalence":
        result = equivalence(sys.argv[2], sys.argv[3])
        ok = result["byte_identical"] and result["salt_from_manifest_equal"] and \
            result["hashtree"]["bytes_equal"] and result["hashtree"]["root_equal"]
        sys.exit(0 if ok else 1)
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
