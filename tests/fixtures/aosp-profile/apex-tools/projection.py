#!/usr/bin/env python3
"""Verify signed role APEX and project their payloads for a session.

usage:
  projection.py pin WORK RESOLVED_XML      write the public pins of the local APEX authority
  projection.py project WORK RESOLVED_XML OUT MODULE=APEX...
                                           verify each APEX and publish its projection
  projection.py classpaths CLASSPATHS PROJECTION...
                                           compare the session classpaths with the modules
  projection.py check WORK RESOLVED_XML MODULE=APEX...
                                           positive and refused cases in a scratch store

The projection replaces apexd, the loop device and dm-verity on the Mac. It
trusts no path twice: the container is cloned into a private 0700 staging
directory, read once, and every check and the extraction use that copy.

A projection is accepted only when, in this order:
- the container has exactly the entries of an apexer r1 image APEX, with every
  stored entry aligned to 4096 as Soong's signapk leaves it;
- apex_manifest.pb and the aapt2 badging name the module and its pinned version;
- apksigner finds one v3 signer whose certificate is the module's pinned one;
- apex_pubkey is the module's pinned AVB key, distinct from the container key;
- avbtool r1 verifies the vbmeta signature with that key, recomputes the whole
  hashtree and compares it with the descriptor root and the on-disk tree;
- the AVB metadata are SHA256_RSA4096, sha256, the manifest salt and apex.key;
- the payload has only directories and regular files with one link, normalized
  names, no setuid or setgid bit, and a security.selinux label on every inode.

The result lives under OUT/<hashtree root>, read-only: the verified container,
the payload tree and entries.tsv with mode, owner, label and SHA-256 of every
path. Reusing it rechecks the pins and every byte. A refused APEX leaves nothing
in OUT. The public pins are identities.tsv and identities/<module>.payload.pem;
the private keys stay in the authority under .git.
"""
import hashlib
import io
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import stat
import struct
import subprocess
import sys
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
APEX = runpy.run_path(str(HERE / "apex.py"))
ARTIFACTS = APEX["ARTIFACTS"]
ROOT = APEX["ROOT"]
SDK = APEX["SDK"]
APKSIGNER = APEX["APKSIGNER"]
AAPT2 = SDK / "build-tools/35.0.0/aapt2"
ZIPALIGN = APEX["ZIPALIGN"]
DEBUGFS = APEX["DEBUGFS"]
MODULES = APEX["MODULES"]
PINS = HERE / "identities.tsv"
PUBLIC = HERE / "identities"
ENTRIES = {"AndroidManifest.xml", "resources.arsc", "assets/NOTICE.html.gz", "apex_payload.img",
           "apex_manifest.pb", "apex_build_info.pb", "apex_pubkey",
           "META-INF/CERT.SF", "META-INF/CERT.RSA", "META-INF/MANIFEST.MF"}
LABELED_XATTRS = {"security.selinux", "security.capability"}


class Refused(Exception):
    pass


def refuse(condition, message):
    if not condition:
        raise Refused(message)


def run(*args, check=True):
    result = subprocess.run([str(a) for a in args], capture_output=True, text=True)
    if check and result.returncode != 0:
        raise Refused(f"{Path(str(args[0])).name} falhou: {result.stderr.strip()[-400:]}")
    return result


def sha_bytes(data):
    return hashlib.sha256(data).hexdigest()


# Protobuf wire format, only for the two small messages read here.
def fields(data):
    pos, out = 0, []
    while pos < len(data):
        key, pos = varint(data, pos)
        number, wire = key >> 3, key & 7
        if wire == 0:
            value, pos = varint(data, pos)
        elif wire == 2:
            size, pos = varint(data, pos)
            value, pos = data[pos:pos + size], pos + size
            refuse(pos <= len(data), "protobuf truncado")
        else:
            raise Refused(f"protobuf com tipo de campo inesperado {wire}")
        out.append((number, value))
    return out


def varint(data, pos):
    shift = value = 0
    while True:
        refuse(pos < len(data) and shift < 64, "varint inválido")
        byte = data[pos]
        pos += 1
        value |= (byte & 0x7f) << shift
        if not byte & 0x80:
            return value, pos
        shift += 7


def apex_manifest(data):
    """apex_manifest.proto: name = 1, version = 2."""
    values = dict(fields(data))
    refuse(isinstance(values.get(1), bytes) and isinstance(values.get(2), int), "apex_manifest.pb sem nome ou versão")
    return values[1].decode(), values[2]


def classpath_jars(data):
    """classpaths.proto: ExportedClasspathsJars.jars = 1; Jar.path = 1, Jar.classpath = 2."""
    jars = []
    for number, jar in fields(data):
        refuse(number == 1 and isinstance(jar, bytes), "classpaths.pb inesperado")
        values = dict(fields(jar))
        jars.append((values[1].decode(), values.get(2, 0)))
    return jars


def load_pins(path=PINS):
    pins = {}
    for line in Path(path).read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        module, version, state, cert, key = line.split("\t")
        pins[module] = {"version": int(version), "state": state, "container_certificate": cert, "payload_key": key,
                        "pem": PUBLIC / f"{module}.payload.pem"}
    return pins


def pin(work, resolved):
    rt = APEX["env"](work, resolved)
    auth = APEX["check_authority"]()
    PUBLIC.mkdir(exist_ok=True)
    rows = ["# module\tversion\tstate\tcontainer certificate SHA-256\tAVB payload key SHA-256"]
    modules = MODULES
    extra = APEX["TETHERING"]
    if (auth / f"{extra}.payload.pem").exists():
        modules += (extra,)
    for module in modules:
        pem = PUBLIC / f"{module}.payload.pem"
        public = run("openssl", "rsa", "-in", auth / f"{module}.payload.pem", "-pubout").stdout
        if pem.exists():
            refuse(pem.read_text() == public, "chave pública existente divergente")
        else:
            with pem.open("x") as f:
                f.write(public)
        with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp:
            blob = Path(tmp) / "avbpubkey"
            run(rt["avbtool"], "extract_public_key", "--key", pem, "--output", blob)
            key = sha_bytes(blob.read_bytes())
        rows.append("\t".join((module, "352090000", "active", APEX["container_certificate"](auth, module), key)))
    # Extending a checkout must not rotate or reactivate a pinned role.
    if PINS.exists():
        refuse(set(PINS.read_text().splitlines()) <= set(rows), "alteração de identidade existente")
    PINS.write_text("\n".join(rows) + "\n")


def debugfs(image, commands):
    with tempfile.NamedTemporaryFile("w", dir=Path(image).parent, delete=False) as script:
        script.write("\n".join(commands) + "\n")
    try:
        return run(DEBUGFS, "-f", script.name, image).stdout
    finally:
        os.unlink(script.name)


NAME = re.compile(r"^[A-Za-z0-9._@+-]+$")


def walk(image):
    """Every inode below the root, with type, mode, owner, links, size and xattrs."""
    entries, pending = {}, ["/"]
    while pending:
        listing = debugfs(image, [f"ls -p {d}" for d in pending])
        current, pending = None, []
        for line in listing.splitlines():
            if line.startswith("debugfs: ls -p "):
                current = line[len("debugfs: ls -p "):]
                continue
            match = re.fullmatch(r"/(\d+)/(\d+)/(\d+)/(\d+)/(.*)/(\d*)/", line)
            if not match:
                continue
            inode, mode, uid, gid, name, size = match.groups()
            if name == "." and current == "/":
                # The payload root becomes /apex/<module> in the session.
                entries["/"] = {"mode": int(mode, 8), "uid": int(uid), "gid": int(gid), "size": 0}
            # Free slots of the preallocated lost+found have inode 0.
            if name in (".", "..") or (inode == "0" and not name):
                continue
            refuse(NAME.fullmatch(name) and name not in (".", ".."), f"nome não normalizado no payload: {name!r}")
            path = (current.rstrip("/") + "/" + name)
            mode = int(mode, 8)
            entries[path] = {"mode": mode, "uid": int(uid), "gid": int(gid), "size": int(size or 0)}
            if stat.S_ISDIR(mode):
                pending.append(path)
    details = debugfs(image, [f"stat {p}" for p in entries] + [f"ea_list {p}" for p in entries])
    blocks = re.split(r"^debugfs: ", details, flags=re.M)
    for block in blocks:
        head, _, body = block.partition("\n")
        verb, _, path = head.partition(" ")
        if path not in entries:
            continue
        entry = entries[path]
        if verb == "stat":
            entry["links"] = int(re.search(r"Links:\s+(\d+)", body).group(1))
        elif verb == "ea_list":
            entry["xattrs"] = dict(re.findall(r"^\s+(\S+) \(\d+\) = \"(.*)\"$", body, re.M))
    for path, entry in entries.items():
        mode = entry["mode"]
        refuse(stat.S_ISDIR(mode) or stat.S_ISREG(mode), f"tipo de arquivo recusado no payload: {path} {oct(mode)}")
        refuse(not mode & (stat.S_ISUID | stat.S_ISGID), f"setuid ou setgid no payload: {path}")
        refuse(not stat.S_ISREG(mode) or entry.get("links") == 1, f"link físico no payload: {path}")
        xattrs = entry.get("xattrs", {})
        refuse(set(xattrs) <= LABELED_XATTRS, f"atributo estendido recusado: {path} {sorted(xattrs)}")
        label = xattrs.get("security.selinux", "")
        refuse(re.fullmatch(r"u:object_r:[a-z0-9_]+:s0\\000", label), f"rótulo SELinux ausente: {path}")
        entry["label"] = label[:-4]
    return entries


# Mount flags of the reference APEX mounts: ST_RDONLY, ST_NODEV and ST_NOATIME.
APEX_MOUNT_FLAGS = 0x405


def filesystem(payload):
    """The statfs an Android mount of this image reports, as the 120-byte arm64
    structure. It follows ext4_statfs of the kernel over the superblock."""
    block = payload[1024:2048]
    word = lambda offset: struct.unpack_from("<I", block, offset)[0]
    refuse(struct.unpack_from("<H", block, 56)[0] == 0xEF53 and word(24) == 2 and word(20) == 0,
           "superbloco ext4 inesperado")
    inodes, blocks, reserved, free, free_inodes = word(0), word(4), word(8), word(12), word(16)
    refuse(blocks <= word(32) and word(0x60) & 0x50 == 0x40 and not struct.unpack_from("<H", block, 0xCE)[0],
           "geometria ext4 fora da modelada")
    # One group: superblock, descriptors, two bitmaps and the inode table.
    table = (word(40) * struct.unpack_from("<H", block, 88)[0] + 4095) // 4096
    held = reserved + min(blocks // 50, 4096)
    low, high = struct.unpack_from("<QQ", block, 0x68)
    return struct.pack("<15Q", 0xEF53, 4096, blocks - (4 + table), free, max(free - held, 0), inodes,
                       free_inodes, low ^ high, 255, 4096, APEX_MOUNT_FLAGS, 0, 0, 0, 0).hex()


def read_only(tree):
    for d, dirs, files in os.walk(tree):
        for f in files:
            os.chmod(Path(d, f), 0o444)
        os.chmod(d, 0o555)


def writable(tree):
    if os.path.lexists(tree):
        for d, _, _ in os.walk(tree):
            os.chmod(d, 0o755)


def verify_existing(final, record, pins, *, tree=None):
    """Recheck a published projection: same record, pins still active, every byte."""
    published = json.loads((final / "record.json").read_text())
    refuse(published == record, f"projeção existente divergente: {final.name}")
    check_record_pins(published, pins)
    refuse(sha_bytes((final / "container.apex").read_bytes()) == record["container_sha256"], "projeção alterada: contêiner")
    # A session verifies the exact APFS clone consumed by its class loader.
    # Standalone verification still checks the published tree.
    tree = final / "tree" if tree is None else tree
    refuse(not tree.is_symlink() and tree.is_dir(), "raiz de projeção inválida")
    entries = (final / "entries.tsv").read_bytes()
    # Reject links and inaccessible subtrees before following any entry.
    def failed(error):
        raise error
    actual = {"/"}
    for root, dirs, files in os.walk(tree, onerror=failed):
        for name in dirs + files:
            node = Path(root, name)
            refuse(not node.is_symlink(), "link na projeção")
            actual.add("/" + str(node.relative_to(tree)))
    seen = set()
    for line in entries.decode().splitlines():
        kind, path, mode, uid, gid, label, digest = line.split("\t")
        refuse(path.startswith("/") and not path.startswith("//") and ".." not in Path(path).parts
               and str(Path(path)) == path and path in actual and path not in seen and kind in ("dir", "file"),
               "entrada inválida na projeção")
        target = tree / path.lstrip("/")
        seen.add(path)
        if kind == "file":
            refuse(target.is_file() and not target.is_symlink() and sha_bytes(target.read_bytes()) == digest,
                   f"projeção alterada: {path}")
        else:
            refuse(target.is_dir() and not target.is_symlink(), f"projeção alterada: {path}")
    refuse(actual == seen, f"projeção alterada: entradas {sorted(actual ^ seen)[:4]}")
    return entries


def check_record_pins(record, pins):
    pin = pins.get(record["module"])
    refuse(pin is not None, f"módulo sem identidade fixada: {record['module']}")
    refuse(pin["state"] == "active", f"identidade revogada: {record['module']}")
    refuse(record["container_certificate"] == pin["container_certificate"], "certificado de contêiner fora da identidade")
    refuse(record["payload_key"] == pin["payload_key"], "chave do payload fora da identidade")


def project(rt, apex, module, out, pins):
    pin = pins.get(module)
    refuse(pin is not None, f"módulo sem identidade fixada: {module}")
    refuse(pin["state"] == "active", f"identidade revogada: {module}")
    out = Path(out)
    (out / "tmp").mkdir(parents=True, exist_ok=True)
    staging = Path(tempfile.mkdtemp(prefix="projection-", dir=out / "tmp"))
    try:
        private = staging / "container.apex"
        ARTIFACTS["clone"](apex, private)
        os.chmod(private, 0o400)
        data = private.read_bytes()
        container_sha = sha_bytes(data)
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            names = z.namelist()
            refuse(len(names) == len(set(names)), "entradas duplicadas no contêiner")
            refuse(set(names) == ENTRIES, f"entradas do contêiner divergentes: {sorted(set(names) ^ ENTRIES)}")
            manifest = z.read("apex_manifest.pb")
            name, version = apex_manifest(manifest)
            refuse(name == module, f"identidade divergente: manifesto {name}, perfil {module}")
            refuse(version >= pin["version"], f"versão anterior à ativa: {version} < {pin['version']}")
            refuse(version == pin["version"], f"versão divergente da identidade: {version}")
            stored = APEX["stored_offsets"](z, data)
            for name, offset in stored.items():
                refuse(offset % 4096 == 0, f"entrada desalinhada no contêiner: {name}")
            refuse({"apex_payload.img", "resources.arsc"} <= set(stored), "payload ou recursos comprimidos")
            payload_bytes = z.read("apex_payload.img")
            pubkey = z.read("apex_pubkey")
            signer = z.read("META-INF/CERT.RSA")
        badging = run(AAPT2, "dump", "badging", private).stdout
        refuse(f"package: name='{module}' versionCode='{version}'" in badging, "identidade do AndroidManifest divergente")
        signature = run(APKSIGNER, "verify", "-v", "--print-certs", private, check=False)
        refuse(signature.returncode == 0, f"assinatura do contêiner inválida: {signature.stderr.strip()[-200:]}")
        certs = re.findall(r"Signer #\d+ certificate SHA-256 digest: ([0-9a-f]+)", signature.stdout)
        refuse("(APK Signature Scheme v3): true" in signature.stdout, "contêiner sem assinatura v3")
        refuse(certs == [pin["container_certificate"]], f"certificado de contêiner fora da identidade: {certs}")
        refuse(sha_bytes(pubkey) == pin["payload_key"], "chave do payload fora da identidade")
        expected_blob = staging / "pinned.avbpubkey"
        run(rt["avbtool"], "extract_public_key", "--key", pin["pem"], "--output", expected_blob)
        refuse(expected_blob.read_bytes() == pubkey, "apex_pubkey diverge da chave fixada")
        container_pem = run("openssl", "pkcs7", "-inform", "DER", "-print_certs", "-in",
                            input_file(staging, "signer.p7", signer)).stdout
        container_modulus = subprocess.run(["openssl", "x509", "-modulus", "-noout"], input=container_pem,
                                           capture_output=True, text=True).stdout.strip()
        payload_modulus = run("openssl", "rsa", "-pubin", "-in", pin["pem"], "-modulus", "-noout").stdout.strip()
        refuse(container_modulus and container_modulus != payload_modulus, "chaves de payload e contêiner iguais")
        payload = staging / "payload.img"
        payload.write_bytes(payload_bytes)
        os.chmod(payload, 0o400)
        verified = run(rt["avbtool"], "verify_image", "--image", payload, "--key", pin["pem"], check=False)
        refuse(verified.returncode == 0, f"payload recusado pelo avbtool: {verified.stderr.strip()[-200:]}")
        refuse("Successfully verified" in verified.stdout and "hashtree" in verified.stdout, "hashtree não verificado")
        avb = run(rt["avbtool"], "info_image", "--image", payload).stdout
        values = {k: re.findall(rf"^\s*{k}:\s+(\S+)", avb, re.M)
                  for k in ("Algorithm", "Hash Algorithm", "Salt", "Root Digest")}
        refuse(values["Algorithm"] == ["SHA256_RSA4096"] and values["Hash Algorithm"] == ["sha256"]
               and values["Salt"] == [sha_bytes(manifest)] and len(values["Root Digest"]) == 1,
               f"metadados AVB divergentes: {values}")
        refuse(re.findall(r"Prop: apex\.key -> '([^']*)'", avb) == [module], "propriedade apex.key divergente")
        root = values["Root Digest"][0]
        entries = walk(payload)
        refuse("/apex_manifest.pb" in entries, "payload sem apex_manifest.pb")
        tree = staging / "tree"
        tree.mkdir()
        run(DEBUGFS, "-R", f"rdump / {tree}", payload)
        rows, listed = [], set()
        for path, entry in sorted(entries.items()):
            target = tree / path.lstrip("/")
            listed.add(path)
            if stat.S_ISDIR(entry["mode"]):
                refuse(target.is_dir() and not target.is_symlink(), f"extração incompleta: {path}")
                digest = "-"
                kind = "dir"
            else:
                refuse(target.is_file() and not target.is_symlink() and target.stat().st_size == entry["size"],
                       f"extração incompleta: {path}")
                digest = sha_bytes(target.read_bytes())
                kind = "file"
            rows.append("\t".join((kind, path, f"{stat.S_IMODE(entry['mode']):04o}", str(entry["uid"]),
                                   str(entry["gid"]), entry["label"], digest)))
        actual = {"/" + str(Path(d, n).relative_to(tree)) for d, dirs, files in os.walk(tree) for n in dirs + files}
        refuse(actual | {"/"} == listed, f"extração com entradas a mais: {sorted(actual - listed)[:4]}")
        refuse((tree / "apex_manifest.pb").read_bytes() == manifest, "manifesto do payload diverge do contêiner")
        refuse(sha_bytes(private.read_bytes()) == container_sha and payload.read_bytes() == payload_bytes,
               "cópia privada alterada durante a verificação")
        record = {"module": module, "version": version, "container_sha256": container_sha,
                  "container_certificate": certs[0], "payload_key": sha_bytes(pubkey), "hashtree_root": root,
                  "statfs": filesystem(payload_bytes), "files": sum(r.startswith("file\t") for r in rows)}
        final = out / root
        if final.exists():
            verify_existing(final, record, pins)
            return final, record, "reused"
        result = staging / "result"
        result.mkdir()
        private.rename(result / "container.apex")
        tree.rename(result / "tree")
        (result / "entries.tsv").write_text("\n".join(rows) + "\n")
        (result / "record.json").write_text(json.dumps(record, indent=1, sort_keys=True) + "\n")
        read_only(result)
        # Renaming a directory rewrites its "..": the top stays writable until published.
        os.chmod(result, 0o755)
        result.rename(final)
        os.chmod(final, 0o555)
        verify_existing(final, record, pins)
        return final, record, "projected"
    finally:
        writable(staging)
        shutil.rmtree(staging, ignore_errors=True)


def input_file(directory, name, data):
    path = Path(directory) / name
    path.write_bytes(data)
    return f"{path}"


def check_classpaths(classpaths, projections):
    """The boot and system server classpaths of the session list exactly the
    jars each projected module exports through etc/classpaths."""
    pins = load_pins()
    verified = []
    for projection in map(Path, projections):
        record = json.loads((projection / "record.json").read_text())
        verify_existing(projection, record, pins)
        verified.append((projection / "tree", record))
    return check_verified_classpaths(classpaths, verified)


def check_verified_classpaths(classpaths, verified):
    """Call only on the same trees just validated by verify_existing."""
    lines = Path(classpaths).read_text().splitlines()
    session = {"boot": lines[0].split(":"), "system_server": lines[1].split(":")}
    # packages/modules/common/proto/classpaths.proto r1.
    protos = {"boot": ("bootclasspath.pb", 1), "system_server": ("systemserverclasspath.pb", 2)}
    report = {}
    for tree, record in verified:
        module = record["module"]
        prefix = f"/apex/{module}/"
        report[module] = {"root": record["hashtree_root"]}
        if module == APEX["TETHERING"]:
            # STANDALONE_SYSTEMSERVER_JARS is separate from SYSTEMSERVERCLASSPATH.
            standalone = prefix + "javalib/service-connectivity.jar"
            server = classpath_jars((tree / "etc/classpaths/systemserverclasspath.pb").read_bytes())
            refuse(server == [(standalone, 4)] and (tree / "javalib/service-connectivity.jar").is_file(),
                   "standalone connectivity classpath mismatch")
            boot = classpath_jars((tree / "etc/classpaths/bootclasspath.pb").read_bytes())
            wanted = [jar for jar in session["boot"] if jar.startswith(prefix)]
            refuse(len(wanted) == 3 and boot == [(jar, 1) for jar in wanted],
                   "tethering bootclasspath order mismatch")
            report[module]["standalone"] = [standalone]
        for name, (proto, kind) in protos.items():
            source = tree / "etc/classpaths" / proto
            jars = classpath_jars(source.read_bytes()) if source.exists() else []
            exported = {path for path, value in jars if value == kind}
            listed = {path for path in session[name] if path.startswith(prefix)}
            refuse(listed == exported, f"classpath {name} diverge de {module}: {sorted(listed ^ exported)}")
            for path in listed:
                refuse((tree / path[len(prefix):]).is_file(),
                       f"jar do classpath ausente na projeção: {path}")
            report[module][name] = sorted(listed)
    return report


def pairs(args):
    out = []
    for arg in args:
        module, _, path = arg.partition("=")
        refuse(module and path, f"argumento inválido: {arg}")
        out.append((module, Path(path)))
    return out


def main():
    args = sys.argv[1:]
    try:
        if len(args) == 3 and args[0] == "pin":
            pin(args[1], args[2])
            print(PINS.read_text(), end="")
            return
        if len(args) >= 5 and args[0] == "project":
            rt = APEX["env"](args[1], args[2])
            pins = load_pins()
            for module, apex in pairs(args[4:]):
                final, record, how = project(rt, apex, module, args[3], pins)
                print(f"{module} {how} root={record['hashtree_root']} container={record['container_sha256'][:16]} "
                      f"files={record['files']} -> {final}")
            return
        if len(args) >= 3 and args[0] == "classpaths":
            print(json.dumps(check_classpaths(args[1], args[2:]), indent=1, sort_keys=True))
            return
        if len(args) >= 4 and args[0] == "check":
            runpy.run_path(str(HERE / "check_projection.py"))["main"](args[1], args[2], pairs(args[3:]))
            return
    except Refused as error:
        raise SystemExit(f"projeção recusada: {error}")
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
