"""Build and run an own-package instrumentation on the dedicated API 35 AVD."""
from pathlib import Path
import os
import re
import runpy
import secrets
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
import batch
import suite_store

visual = runpy.run_path(str(ROOT / "tests/differential/visual-probes.py"))
SDK = visual["SDK"]
TOOLS = SDK / "build-tools/36.1.0"


def build(run, tmp, source, probe, add_library):
    platform = SDK / "platforms/android-35/android.jar"
    classes, dex = tmp / "classes", tmp / "dex"
    classes.mkdir()
    dex.mkdir()
    base = tmp / "base.apk"
    compiled = []
    if (source / "res").is_dir():
        resource_archive = tmp / "resources.zip"
        run("compile-resources", TOOLS / "aapt2", "compile", "--dir",
            source / "res", "-o", resource_archive)
        compiled.append(resource_archive)
    run("resources", TOOLS / "aapt2", "link", "-I", platform, "--manifest",
        source / "AndroidManifest.xml", "--min-sdk-version", "35", "--target-sdk-version", "35",
        "--version-code", "1", "--version-name", "1", "-o", base, *compiled)
    run("javac", "javac", "--release", "11", "-cp", platform, "-d", classes, source / (probe + ".java"))
    run("dex", TOOLS / "d8", "--release", "--min-api", "35", "--lib", platform,
        "--output", dex, *sorted(classes.rglob("*.class")))
    os.utime(dex / "classes.dex", (315619200, 315619200))
    run("archive", "zip", "-X", "-j", base, dex / "classes.dex", env=dict(os.environ, TZ="UTC"))
    if add_library:
        add_library(run, tmp)
    aligned = tmp / "aligned.apk"
    run("align", TOOLS / "zipalign", "-P", "16", "4", base, aligned)
    run("identity", "shasum", "-a", "256", aligned)
    key, apk = tmp / "probe.p12", tmp / "probe.apk"
    env = dict(os.environ, PROBE_PASS=secrets.token_hex(16))
    run("key", "keytool", "-genkeypair", "-keystore", key, "-storetype", "PKCS12",
        "-storepass:env", "PROBE_PASS", "-keyalg", "EC", "-alias", "probe", "-dname", "CN=Aether", env=env)
    run("sign", TOOLS / "apksigner", "sign", "--ks", key, "--ks-pass", "env:PROBE_PASS",
        "--out", apk, aligned, env=env)
    if compiled:
        run("signed-identity", "shasum", "-a", "256", apk)
        run("verify", TOOLS / "apksigner", "verify", "--print-certs", apk)
    else:
        run("verify", TOOLS / "apksigner", "verify", apk)
    return apk


def instrument(path, source, package, probe, validate, add_library=None, prepared=None, exercise=None):
    path.mkdir(mode=0o700)
    def run(label, *command, env=None):
        with (path / (label + ".stdout")).open("xb") as out, (path / (label + ".stderr")).open("xb") as err:
            result = subprocess.run(command, cwd=ROOT, env=env, stdout=out, stderr=err, timeout=90)
        (path / (label + ".exit")).write_text(f"{result.returncode}\n")
        result.check_returncode()
        return (path / (label + ".stdout")).read_text()

    with tempfile.TemporaryDirectory() as temp:
        if prepared is None:
            apk = build(run, Path(temp), source, probe, add_library)
        else:
            original, digest, signer = prepared
            apk = Path(temp) / "probe.apk"
            shutil.copyfile(original, apk)
            identity = run("signed-identity", "shasum", "-a", "256", apk).split()[0]
            if identity != digest:
                raise ValueError("prepared APK digest changed")
            verification = run("verify", TOOLS / "apksigner", "verify", "--print-certs", apk)
            certs = re.findall(r"^Signer #\d+ certificate SHA-256 digest: ([a-f0-9]{64})$",
                               verification, re.M)
            if certs != [signer]:
                raise ValueError("prepared APK signer changed")
            badging = run("prepared-package", TOOLS / "aapt2", "dump", "badging", apk)
            packages = re.findall(r"^package: name='([^']+)'", badging, re.M)
            if packages != [package]:
                raise ValueError("prepared APK package changed")
        ref = ROOT / "tests/differential/reference.sh"
        run("reference", ref, "check")
        serial = run("serial", ref, "serial").strip()
        if not re.fullmatch(r"emulator-\d+", serial):
            raise ValueError("missing dedicated AVD")
        adb = SDK / "platform-tools/adb", "-s", serial
        if run("absent", *adb, "shell", "pm", "list", "packages", "-u", package).strip():
            raise batch.Blocked("existing probe")
        if "Success" not in run("install", *adb, "install", "--no-streaming", apk).splitlines():
            raise RuntimeError("installation not confirmed")
        try:
            component = package + "/." + probe
            if exercise is None:
                validate(run("probe", *adb, "shell", "am", "instrument", "-w", component))
            else:
                exercise(path, run, adb, component)
        finally:
            if "Success" not in run("remove", *adb, "uninstall", package).splitlines():
                raise RuntimeError("removal not confirmed")
