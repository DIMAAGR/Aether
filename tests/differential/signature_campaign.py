"""AET-073: apksig adapter differential for Android 15. No guest launch."""
from pathlib import Path
import hashlib
import re
import subprocess
import sys
import tempfile
import uuid

from compat_sources import CACHE, FOSS, APPS, ROOT, TOOLS, checked, digest
sys.path.insert(0, str(ROOT / "tests/support"))
from batch import Case, run

BASE = ROOT / "tests/fixtures/probe-apk/build/probe.apk"
PIN = "f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154"
SIGN = TOOLS / "apksigner"


def prepare(path):
    checked(digest(BASE) == PIN, "unexpected M00 probe")
    path.mkdir()
    with tempfile.TemporaryDirectory() as temp:
        def key(n):
            return ["--ks", Path(temp) / f"{n}.p12", "--ks-pass", "pass:fixture"]

        for n in (1, 2):
            subprocess.run(["keytool", "-genkeypair", "-alias", "fixture", "-keyalg", "EC",
                            "-keystore", key(n)[1], "-storepass", "fixture", "-validity", "30",
                            "-dname", f"CN=Aether disposable fixture {n}"], check=True, timeout=30)
            subprocess.run(["keytool", "-exportcert", "-alias", "fixture", "-keystore", key(n)[1],
                            "-storepass", "fixture", "-file", path / f"{n}.der"], check=True, timeout=30)
        tree = path / "lineage"
        subprocess.run([SIGN, "rotate", "--out", tree, "--old-signer", *key(1), "--new-signer", *key(2)],
                       check=True, timeout=30)
        for variant in ("v1", "v2", "v3", "rotation"):
            extra = ["--next-signer", *key(2), "--lineage", tree, "--rotation-min-sdk-version", "28"] if variant == "rotation" else []
            subprocess.run([SIGN, "sign", "--min-sdk-version", "24",
                            "--v1-signing-enabled", str(variant == "v1").lower(),
                            "--v2-signing-enabled", str(variant != "v1").lower(),
                            "--v3-signing-enabled", str(variant in ("v3", "rotation")).lower(),
                            "--v4-signing-enabled", "false", "--out", path / (variant+".apk"),
                            *key(1), *extra, BASE], check=True, timeout=30)
    signed = (path / "v2.apk").read_bytes()
    cert = (path / "1.der").read_bytes()
    magic = signed.index(b"APK Sig Block 42")
    start = signed.index(cert)
    def change(i):
        return signed[:i] + bytes([signed[i] ^ 1]) + signed[i+1:]
    for label, data in [("changed", change(100)), ("size", change(magic-8)),
                        ("truncated", signed[:magic+5]), ("certificate", change(start))]:
        (path / (label+".apk")).write_bytes(data)
    checked(digest(BASE) == PIN, "M00 modified")


def attempt(path, command, step):
    with (path / (step+".stderr.log")).open("wb") as err, (path / (step+".stdout.log")).open("wb") as out:
        status = subprocess.run(command, stderr=err, stdout=out, timeout=40).returncode
    (path / (step+".status.log")).write_text(str(status))
    return status, (path / (step+".stdout.log")).read_text()


def compare(path, name, apk, valid):
    path.mkdir()
    sdk, text = attempt(path, [SIGN, "verify", "--min-sdk-version", "35", "--max-sdk-version", "35",
                               "--verbose", "--print-certs", apk], "sdk")
    code, result = attempt(path, [ROOT / "target/release/aether", "inspect", "--signature", apk], "aether")
    checked(sdk == (0 if valid else 1), f"reference exit {sdk}")
    checked(code == (0 if valid else 3), f"inspect exit {code}")
    if valid:
        certs = re.findall(r"^Signer #\d+ certificate SHA-256 digest: ([0-9a-f]{64})$", text, re.M)
        checked(certs and sorted(certs) == sorted(re.findall(r"^signer=(.*)$", result, re.M)), "signer")
        checked(f"SHA256={digest(apk)}" in result, "wrong APK")
        if name in ("v2", "v3", "rotation"):
            checked("scheme=" + ("v2" if name == "v2" else "v3") + " " in result, "scheme")
        if name == "rotation":
            checked(re.findall(r"^lineage=(.*)$", result, re.M) == [
                digest(apk.parent / f"{n}.der") for n in (1, 2)], "lineage")


if __name__ == "__main__":
    root = ROOT / "target/differential" / ("m05-suite-" + uuid.uuid4().hex[:10])
    plan = [[Case("keys", "AET-073", "Fixtures independentes", prepare)]]
    for label in ("v1", "v2", "v3", "rotation", "changed", "size", "truncated", "certificate", "unsigned"):
        plan.append([Case(label, "Assinatura", label, lambda path, n=label: compare(
            path, n, BASE if n == "unsigned" else root / "keys" / (n+".apk"),
            n in ("v2", "v3", "rotation")), ("keys",))])
    for name in APPS + FOSS:
        file = CACHE / (name+".apk")
        if file.exists():
            plan.append([Case(name, "Corpus", name, lambda path, n=name, f=file: compare(path, n, f, True))])
    sys.exit(run(plan, root, workers=1))
