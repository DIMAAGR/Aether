"""AET-073: apksig adapter differential for Android 15. No guest launch."""
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import uuid

from compat_sources import CACHE, FOSS, APPS, ROOT, SDK, TOOLS, checked, digest
sys.path.insert(0, str(ROOT / "tests/support"))
import suite_store
import signing_block
from batch import Case, run

BASE = ROOT / "tests/fixtures/probe-apk/build/probe.apk"
PIN = "f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154"
SIGN = TOOLS / "apksigner"
RESIGNED = ("resigned", "der-garbage", "der-length", "der-truncated", "der-empty", "no-certificate", "no-signer",
            "signer-length", "negative-length", "signer-cut", "block-sizes", "pair-length")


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
        # An older target distinguishes a valid v1-only signature from
        # the Probe whose target requires a newer signing scheme.
        manifest = path / "AndroidManifest.xml"
        manifest.write_text(
            '<manifest xmlns:android="http://schemas.android.com/apk/res/android" '
            'package="org.aether.fixture.legacy">'
            '<uses-sdk android:minSdkVersion="24" android:targetSdkVersion="28"/>'
            '<application android:hasCode="false"/></manifest>')
        legacy = path / "legacy.apk"
        subprocess.run([TOOLS / "aapt2", "link", "-I", SDK / "platforms/android-35/android.jar",
                        "--manifest", manifest, "-o", legacy], check=True, timeout=30)
        subprocess.run([SIGN, "sign", "--v1-signing-enabled", "true", "--v2-signing-enabled", "false",
                        "--v3-signing-enabled", "false", "--v4-signing-enabled", "false",
                        "--out", path / "legacy-v1.apk", *key(1), legacy], check=True, timeout=30)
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
        # Blocks signed again by the same key: only the malformed part can refuse them.
        private = Path(temp) / "1.pem"
        subprocess.run(["openssl", "pkcs12", "-in", key(1)[1], "-passin", "pass:fixture", "-nodes", "-nocerts",
                        "-out", private], check=True, timeout=30, capture_output=True)
        made = list(signing_block.variants((path / "v2.apk").read_bytes(), private, Path(temp)))
        checked(tuple(label for label, _, _ in made) == RESIGNED, "resigned variants")
        for label, data, _ in made:
            (path / (label+".apk")).write_bytes(data)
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
    if name == "legacy-v1":
        checked(sdk == 0 and "Verified using v1 scheme (JAR signing): true" in text
                and digest(apk.parent / "1.der") in text, "invalid legacy control")
        checked(code == 3 and "somente v1" in (path / "aether.stderr.log").read_text()
                and "signer=" not in result, "expected explicit v1 refusal")
        return
    checked(sdk == (0 if valid else 1), f"reference exit {sdk}")
    checked(code == (0 if valid else 3), f"inspect exit {code}")
    if not valid:
        diagnosis = (path / "aether.stderr.log").read_text()
        checked(diagnosis.strip() and "signer=" not in result, "refusal without a diagnosis")
        checked("panicked" not in diagnosis and "Exception in thread" not in diagnosis, "verifier crashed")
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
    root = suite_store.destination(ROOT / "target/differential", "aet073", uuid.uuid4().hex[:10])
    plan = [[Case("keys", "AET-073", "Fixtures independentes", prepare)]]
    for label in ("legacy-v1", "v1", "v2", "v3", "rotation", "changed", "size", "truncated", "certificate", "unsigned", *RESIGNED):
        plan.append([Case(label, "Assinatura", label, lambda path, n=label: compare(
            path, n, BASE if n == "unsigned" else root / "keys" / (n+".apk"),
            n in ("v2", "v3", "rotation", "resigned")), ("keys",))])
    for name in APPS + FOSS:
        file = CACHE / (name+".apk")
        if file.exists():
            plan.append([Case(name, "Corpus", name, lambda path, n=name, f=file: compare(path, n, f, True))])
    sys.exit(run(plan, root, workers=1))
