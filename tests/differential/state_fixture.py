"""The State Probe: one own app that counts its openings in private data."""
import os
from pathlib import Path
import subprocess

from compat_sources import ROOT, SDK, TOOLS

NAME = "org.aetherprobe.state"
HERE = ROOT / "tests/fixtures/state-probe"


def run(*args):
    done = subprocess.run(args, capture_output=True, text=True, timeout=90)
    if done.returncode:
        raise ValueError(f"{args[0]}: {done.stdout}{done.stderr}")


def key(out, name):
    store = out / f"{name}.p12"
    run("keytool", "-genkeypair", "-alias", "fixture", "-keyalg", "EC", "-keystore", store, "-storepass", "fixture",
        "-validity", "30", "-dname", f"CN=Aether disposable fixture {name}")
    return store


def sign(store, source, target, *options):
    run(TOOLS / "apksigner", "sign", "--ks", store, "--ks-pass", "pass:fixture", *options, "--out", target, source)


def signer(apk):
    text = subprocess.run([TOOLS / "apksigner", "verify", "--print-certs", apk], capture_output=True, text=True,
                          check=True, timeout=60).stdout
    line, = (l for l in text.splitlines() if "certificate SHA-256 digest" in l)
    return line.split()[-1]


def unsigned(out, debuggable=False, version=1, target=35):
    """An aligned APK of the probe. `out` is its own new directory."""
    out.mkdir(parents=True)
    platform = SDK / "platforms/android-35/android.jar"
    manifest = out / "AndroidManifest.xml"
    manifest.write_text((HERE / "AndroidManifest.xml.in").read_text().replace("@DEBUGGABLE@", str(debuggable).lower()))
    run(TOOLS / "aapt2", "link", "-I", platform, "--manifest", manifest, "--min-sdk-version",
        str(min(target, 35)), "--target-sdk-version", str(target), "--version-code", str(version), "--version-name", f"{version}.0", "-o", out / "base.apk")
    run("javac", "--release", "11", "-cp", platform, "-d", out / "classes",
        *(HERE / "src").rglob("*.java"))
    run(TOOLS / "d8", "--release", "--min-api", "35", "--lib", platform, "--output", out,
        *(out / "classes").rglob("*.class"))
    run("zip", "-q", "-X", "-j", out / "base.apk", out / "classes.dex")
    run(TOOLS / "zipalign", "-f", "-P", "16", "4", out / "base.apk", out / "unsigned.apk")
    return out / "unsigned.apk"
