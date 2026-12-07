#!/usr/bin/env python3
"""Compare managed resolution and JNI contracts on the same DEX bytes."""

import argparse
import hashlib
import os
from pathlib import Path
import re
import runpy
import shlex
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
ART = runpy.run_path(str(HERE / "art-high-heap-bench.py"))
OUT = ROOT / "target/differential/managed-probes"
FIXTURES = ROOT / "tests/fixtures"
GUEST = ART["GUEST"]
SDK = Path(os.environ.get("ANDROID_HOME", os.environ.get(
    "ANDROID_SDK_ROOT", Path.home() / "Library/Android/sdk")))
LIBRARY = "libaether_jni_probe.so"
RESOLUTION_SHA256 = "d2408e5a012203da66a3a1d7ad7746332f8e53a228fa2641c19ea1750b628bd4"
JNI_SHA256 = "fc32833e9c05e81cb9368e7ad4585c4a47a6938a90056f1a990b9ca2c9efa2d3"


def build(probe):
    output = OUT / probe
    output.mkdir(parents=True, exist_ok=True)
    source = FIXTURES / ("dex-resolution" if probe == "resolution" else "jni-probe")
    with tempfile.TemporaryDirectory() as classes:
        if probe == "resolution":
            files = [source / "ResolutionProbe.java", source / "LinkageTarget.java"]
            subprocess.run(["javac", "--release", "11", "-d", classes, *files], check=True)
            subprocess.run(["javac", "--release", "11", "-d", classes,
                            source / "runtime/LinkageTarget.java"], check=True)
        else:
            subprocess.run(["javac", "--release", "11", "-d", classes, source / "JniProbe.java"],
                           check=True)
        subprocess.run([SDK / "build-tools/36.1.0/d8", "--debug", "--min-api", "35",
                        "--output", output, *sorted(Path(classes).glob("*.class"))], check=True)
    if probe == "jni":
        subprocess.run(["/bin/sh", "-ec", """
. tests/fixtures/ndk.sh
"$ndk_bin/clang" --target="aarch64-linux-android$API_LEVEL" -O2 -ffreestanding \
    -fPIC -ffixed-x18 -fvisibility=hidden -fno-stack-protector -nostdlib -shared \
    -Wall -Wextra -Werror -Wl,-z,max-page-size=16384,-z,now,-z,defs,--build-id=sha1 \
    -Wl,-soname,libaether_jni_probe.so tests/fixtures/jni-probe/jni_probe.c -o "$1"
""", "build-jni", output / LIBRARY], cwd=ROOT, check=True)
    return output


def capture(command, output, name):
    run = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, timeout=70)
    (output / f"{name}.stdout").write_text(run.stdout)
    (output / f"{name}.stderr").write_text(run.stderr)
    (output / f"{name}.status").write_text(f"{run.returncode}\n")
    return run


def verify(run, environment, case):
    lines = [line for line in run.stdout.splitlines() if line.startswith(("resolution:", "jni:"))]
    expected = {
        "linkage": ["resolution: present=42", "resolution: missing-method=java.lang.NoSuchMethodError",
                    "resolution: resumed=42"],
        "missing-class": [],
        "jni": ["jni: missing-method=java.lang.UnsatisfiedLinkError", "jni: callback=22,-2 local=ok global=ok"],
    }
    status = int(case == "missing-class")
    assert run.returncode == status, (environment, case, run.returncode, status)
    assert lines == expected[case], (environment, case, lines)
    if case == "missing-class":
        assert 'java.lang.ClassNotFoundException: aether.fixture.Absent' in run.stderr, environment
    if case == "jni":
        assert re.search(
            r"Load /data/local/tmp/aether-diff/libaether_jni_probe\.so using isolated ns (\S+) "
            r"\(caller=/data/local/tmp/aether-diff/m04-jni\.dex\): ok",
            run.stderr,
        ), (environment, "isolated class-loader namespace missing")
    if environment == "aether":
        assert f"linux: exit_group={status}\n" in run.stderr, (environment, case)
    print(f"{environment} {case} status={status}: matched", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("probe", choices=("resolution", "jni"))
    parser.add_argument("--logs", type=Path, required=True)
    args = parser.parse_args()
    logs = args.logs.resolve()
    logs.mkdir(parents=True, exist_ok=False)
    fixture = build(args.probe)
    cases = ("linkage", "missing-class") if args.probe == "resolution" else ("jni",)
    dex = f"{GUEST}/" + ("m03-resolution.dex" if args.probe == "resolution" else "m04-jni.dex")
    subprocess.run([HERE / "reference.sh", "check"], check=True, timeout=30)
    device = ART["Device"]()
    device.shell(f"mkdir -p {GUEST}/art-root/etc")
    device.push(FIXTURES / "dex-probe/public.libraries.txt",
                f"{GUEST}/art-root/etc/public.libraries.txt")
    for source, destination in [(fixture / "classes.dex", dex)] + (
            [(fixture / LIBRARY, f"{GUEST}/{LIBRARY}")] if args.probe == "jni" else []):
        digest = hashlib.sha256(source.read_bytes()).hexdigest()
        device.push(source, destination)
        assert device.digests([destination]).get(destination) == digest
        print(f"{digest} {source.name}", flush=True)
    if args.probe == "resolution":
        assert hashlib.sha256((fixture / "classes.dex").read_bytes()).hexdigest() == RESOLUTION_SHA256
    else:
        subprocess.run([HERE / "runner/build.sh"], check=True)
        helper = f"{GUEST}/managed-ref"
        device.push(HERE / "runner/build/aether-ref", helper)
        device.shell(f"chmod 755 {helper}")
        native = f"{GUEST}/{LIBRARY}"
        source = fixture / LIBRARY
        assert hashlib.sha256(source.read_bytes()).hexdigest() == JNI_SHA256
        stats = device.shell(f"{helper} fs-info {native}").strip()
        assert re.fullmatch(r"[a-f0-9]{240}", stats), "invalid Android statfs"
        snapshot = fixture / "files"
        target = snapshot / native.lstrip("/")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(source.read_bytes())
        (snapshot / "manifest.txt").write_text(
            f"file {native} {JNI_SHA256}\nfs {native} {stats}\n")
        (logs / "statfs.hex").write_text(stats + "\n")
    identity = ART["stage_variant"](device)
    print(identity, flush=True)
    variant = ART["VARIANT"]
    boot = ":".join(f"{variant}/javalib/{jar}.jar" for jar in ART["JARS"])
    boot += ":/apex/com.android.i18n/javalib/core-icu4j.jar"
    class_name = "ResolutionProbe" if args.probe == "resolution" else "JniProbe"
    command = [f"{variant}/bin/dalvikvm64", "-Xgc:SS", *ART["COMMON"],
               f"-Xbootclasspath:{boot}", *ART["HEAP"], "-Xuse-stderr-logger", "-cp", dex, class_name]
    driver = ART["driver"]()
    for case in cases:
        extra = [case] if args.probe == "resolution" else []
        android = capture([*device.adb, "shell",
                           f"cd {GUEST} && ANDROID_ROOT={GUEST}/art-root "
                           f"LD_LIBRARY_PATH={variant}/lib64:/apex/com.android.i18n/lib64 "
                           f"timeout -k 2 60 {shlex.join(command + extra)}"],
                          logs, f"android-{case}")
        verify(android, "android-ss", case)
        host = capture([driver, "linux-launch", "dex-high-heap", "--no-trace", args.probe, *extra],
                       logs, f"aether-{case}")
        verify(host, "aether", case)


if __name__ == "__main__":
    main()
