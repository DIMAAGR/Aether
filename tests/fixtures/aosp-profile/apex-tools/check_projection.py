"""Positive and refused cases of projection.py, in a scratch store.

Each refused case must raise Refused with its diagnostic and leave the scratch
store exactly as before, with an empty staging directory. Re-signed variants
use the local APEX authority, so the case reaches the check it targets instead
of failing the container signature. Metadata cases run the payload walk over
small ext4 images built with the Homebrew e2fsprogs: they exercise the
validator, not AVB, which the container cases cover.
"""
import io
import json
import os
from pathlib import Path
import runpy
import shutil
import struct
import subprocess
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
P = runpy.run_path(str(HERE / "projection.py"))
APEX = P["APEX"]
ROOT = P["ROOT"]
Refused = P["Refused"]
MKE2FS = Path(os.environ.get("MKE2FS", "/opt/homebrew/opt/e2fsprogs/sbin/mke2fs"))
GOOGLE_PERMISSION = ROOT / "target/differential/aet-030-closure-audit/ref/system/apex/com.google.android.permission.capex"


def listing(out):
    return sorted(p.name for p in Path(out).iterdir() if p.name != "tmp")


def rebuild(source, dest, auth, alias, replace=None, add=None, alignment="4096"):
    """Copy the container with some entries replaced or added, then zipalign
    and sign it with ALIAS of the authority, as apex.py signs."""
    replace, add = replace or {}, add or {}
    unsigned = dest.with_suffix(".unsigned")
    with zipfile.ZipFile(source) as src, zipfile.ZipFile(unsigned, "w") as out:
        for info in src.infolist():
            if info.filename.startswith("META-INF/"):
                continue
            data = replace.get(info.filename, src.read(info))
            out.writestr(info, data, compress_type=info.compress_type)
        for name, data in add.items():
            out.writestr(name, data)
    aligned = dest.with_suffix(".aligned")
    P["run"](P["ZIPALIGN"], "-f", alignment, unsigned, aligned)
    P["run"](P["APKSIGNER"], "sign", "--ks", auth / "container.p12", "--ks-pass", f"file:{auth / 'password'}",
             "--ks-key-alias", alias, "--v1-signer-name", "CERT", "--min-sdk-version", "30",
             "--v1-signing-enabled", "true", "--v2-signing-enabled", "false", "--v3-signing-enabled", "true",
             "--v4-signing-enabled", "false", "--alignment-preserved", "true", "--out", dest, aligned)
    unsigned.unlink()
    aligned.unlink()
    return dest


def payload_of(apex):
    with zipfile.ZipFile(apex) as z:
        return z.read("apex_payload.img"), z.read("apex_pubkey")


def vbmeta_offset(rt, payload, scratch):
    image = scratch / "probe.img"
    image.write_bytes(payload)
    info = P["run"](rt["avbtool"], "info_image", "--image", image).stdout
    image.unlink()
    return int(next(l.split(":")[1] for l in info.splitlines() if l.startswith("VBMeta offset")))


def flipped(data, offset):
    data = bytearray(data)
    data[offset] ^= 1
    return bytes(data)


# statfs of three APEX mounts captured on the reference device: f_blocks,
# f_bfree, f_bavail, f_files, f_ffree.
REFERENCE_STATFS = {
    "com.android.i18n.apex": (0x2247, 8, 0, 0x20, 7),
    "com.android.runtime.apex": (0x736, 10, 0, 0x30, 11),
    "com.google.android.os.statsd.apex": (0x35A, 8, 0, 0x20, 5),
}


def statfs_cases(results):
    """The computed statfs equals what the reference kernel reported."""
    for name, expected in REFERENCE_STATFS.items():
        payload, _ = payload_of(GOOGLE_PERMISSION.parent / name)
        values = struct.unpack("<15Q", bytes.fromhex(P["filesystem"](payload)))
        wanted = (0xEF53, 4096, *expected, 0x8B5C283902BA2BD9, 255, 4096, 0x405, 0, 0, 0, 0)
        results[f"statfs_{name}"] = {"ok": values == wanted}
        print(f"{'ok' if values == wanted else 'FAIL'}    statfs_{name}")


def expect_refusal(name, action, needle, out, results):
    before = listing(out)
    try:
        action()
    except Refused as error:
        message = str(error)
        clean = listing(out) == before and not any((Path(out) / "tmp").iterdir())
        ok = needle in message and clean
        results[name] = {"refused": True, "message": message, "store_unchanged": clean, "ok": ok}
        print(f"{'ok' if ok else 'FAIL'}    {name}: {message[:110]}")
        return
    results[name] = {"refused": False, "ok": False}
    print(f"FAIL  {name}: accepted")


def ext4_cases(scratch, results):
    """The walk refuses what the projection cannot represent faithfully."""
    label = scratch / "label"
    label.write_bytes(b"u:object_r:system_file:s0\0")
    body = scratch / "body"
    body.write_bytes(b"aether\n")

    def image(name, extra):
        img = scratch / f"{name}.img"
        img.unlink(missing_ok=True)
        P["run"](MKE2FS, "-q", "-F", "-t", "ext4", "-b", "4096", "-O", "^has_journal", img, "1M")
        commands = ["mkdir etc", f"write {body} apex_manifest.pb", f"write {body} etc/file"]
        for path in ("/", "/etc", "/apex_manifest.pb", "/etc/file", "/lost+found"):
            commands.append(f"ea_set -f {label} {path} security.selinux")
        commands += extra
        script = scratch / f"{name}.cmd"
        script.write_text("\n".join(commands) + "\n")
        P["run"](P["DEBUGFS"], "-w", "-f", script, img)
        return img

    base = P["walk"](image("base", []))
    ok = set(base) == {"/", "/apex_manifest.pb", "/etc", "/etc/file", "/lost+found"}
    results["ext4_base_accepted"] = {"ok": ok, "entries": sorted(base)}
    print(f"{'ok' if ok else 'FAIL'}    ext4_base_accepted: {sorted(base)}")
    cases = {
        "ext4_setuid": (["sif /etc/file mode 0104644"], "setuid ou setgid"),
        "ext4_setgid": (["sif /etc/file mode 0102644"], "setuid ou setgid"),
        "ext4_hard_link": (["ln /etc/file /etc/alias", "sif /etc/file links_count 2"], "link físico"),
        "ext4_symlink": (["symlink /etc/escape /system"], "tipo de arquivo recusado"),
        "ext4_device": (["cd /etc", "mknod node c 1 3"], "tipo de arquivo recusado"),
        "ext4_fifo": (["cd /etc", "mknod pipe p"], "tipo de arquivo recusado"),
        "ext4_name": ([f"write {body} etc/bad:name"], "nome não normalizado"),
        "ext4_unlabeled": ([f"write {body} etc/plain"], "rótulo SELinux ausente"),
        "ext4_foreign_xattr": ([f"ea_set -f {label} /etc/file user.aether"], "atributo estendido recusado"),
    }
    for name, (extra, needle) in cases.items():
        img = image(name, extra)
        try:
            P["walk"](img)
            results[name] = {"refused": False, "ok": False}
            print(f"FAIL  {name}: accepted")
        except Refused as error:
            ok = needle in str(error)
            results[name] = {"refused": True, "message": str(error), "ok": ok}
            print(f"{'ok' if ok else 'FAIL'}    {name}: {error}")


def main(work, resolved, apexes):
    rt = APEX["env"](work, resolved)
    auth = APEX["check_authority"]()
    pins = P["load_pins"]()
    apexes = dict(apexes)
    scratch_root = ROOT / "target/check-projection"
    scratch_root.mkdir(parents=True, exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="run-", dir=scratch_root))
    out = scratch / "store"
    variants = scratch / "variants"
    variants.mkdir()
    results = {}
    try:
        for module, apex in apexes.items():
            final, record, how = P["project"](rt, apex, module, out, pins)
            again = P["project"](rt, apex, module, out, pins)[2]
            ok = how == "projected" and again == "reused"
            results[f"accepted_{module}"] = {"ok": ok, "root": record["hashtree_root"], "files": record["files"]}
            print(f"{'ok' if ok else 'FAIL'}    accepted_{module}: root {record['hashtree_root'][:16]} {how}, then {again}")
        module = "com.android.permission"
        apex = apexes[module]
        other = "com.android.extservices"
        payload, pubkey = payload_of(apex)
        other_payload, other_pubkey = payload_of(apexes[other])
        vbmeta = vbmeta_offset(rt, payload, variants)

        def variant(name, alias=module, **kw):
            return rebuild(apex, variants / f"{name}.apex", auth, alias, **kw)

        project = lambda path, pins=pins, as_module=module: P["project"](rt, path, as_module, out, pins)
        cases = [
            ("payload_byte", lambda: project(variant("payload_byte", replace={"apex_payload.img": flipped(payload, 4096 * 3)})),
             "payload recusado pelo avbtool"),
            ("footer_byte", lambda: project(variant("footer_byte", replace={"apex_payload.img": flipped(payload, vbmeta + 300)})),
             "payload recusado pelo avbtool"),
            ("truncated_image", lambda: project(variant("truncated", replace={"apex_payload.img": payload[:-4096]})),
             "payload recusado pelo avbtool"),
            ("other_payload_and_key", lambda: project(variant("other_payload", replace={
                "apex_payload.img": other_payload, "apex_pubkey": other_pubkey})), "chave do payload fora da identidade"),
            ("other_payload_same_pubkey", lambda: project(variant("other_payload_pinned_key", replace={
                "apex_payload.img": other_payload})), "payload recusado pelo avbtool"),
            ("other_container_cert", lambda: project(variant("other_cert", alias=other)),
             "certificado de contêiner fora da identidade"),
            ("extra_entry", lambda: project(variant("extra", add={"extra.bin": b"aether"})),
             "entradas do contêiner divergentes"),
            ("misaligned_entries", lambda: project(variant("misaligned", alignment="4")),
             "entrada desalinhada no contêiner"),
            ("other_module_name", lambda: project(apexes[other]), "identidade divergente"),
            ("older_than_active", lambda: project(apex, pins={**pins, module: {**pins[module], "version": 352090001}}),
             "versão anterior à ativa"),
            ("version_mismatch", lambda: project(apex, pins={**pins, module: {**pins[module], "version": 352089999}}),
             "versão divergente da identidade"),
            ("revoked_identity", lambda: project(apex, pins={**pins, module: {**pins[module], "state": "revoked"}}),
             "identidade revogada"),
            ("unpinned_module", lambda: project(apex, as_module="com.android.art"), "módulo sem identidade fixada"),
            ("google_container", lambda: project(GOOGLE_PERMISSION), "entradas do contêiner divergentes"),
        ]
        with zipfile.ZipFile(GOOGLE_PERMISSION) as capex:
            google = variants / "google-original.apex"
            google.write_bytes(capex.read("original_apex"))
        google_payload, google_pubkey = payload_of(google)
        cases += [
            ("google_original_apex", lambda: project(google), "identidade do AndroidManifest divergente"),
            ("google_payload_in_aosp_container", lambda: project(variant("google_payload", replace={
                "apex_payload.img": google_payload, "apex_pubkey": google_pubkey})),
             "chave do payload fora da identidade"),
            ("google_payload_with_pinned_key", lambda: project(variant("google_payload_pinned", replace={
                "apex_payload.img": google_payload})), "payload recusado pelo avbtool"),
        ]
        for name, action, needle in cases:
            expect_refusal(name, action, needle, out, results)
        # A published projection is immutable: a changed byte is refused on reuse.
        final = out / results[f"accepted_{module}"]["root"]
        target = final / "tree/etc/sdkinfo.pb"
        os.chmod(final / "tree/etc", 0o755)
        os.chmod(target, 0o644)
        target.write_bytes(flipped(target.read_bytes(), 0))
        os.chmod(target, 0o444)
        os.chmod(final / "tree/etc", 0o555)
        expect_refusal("tampered_projection", lambda: project(apex), "projeção alterada", out, results)
        ext4 = scratch / "ext4"
        ext4.mkdir()
        ext4_cases(ext4, results)
        statfs_cases(results)
    finally:
        P["writable"](scratch)
        report = ROOT / "target/check-projection/last.json"
        report.write_text(json.dumps(results, indent=1, sort_keys=True) + "\n")
        shutil.rmtree(scratch, ignore_errors=True)
    failed = [k for k, v in results.items() if not v["ok"]]
    print(f"{len(results) - len(failed)} de {len(results)} casos conferidos")
    if failed:
        raise SystemExit(f"casos divergentes: {failed}")
