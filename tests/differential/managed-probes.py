#!/usr/bin/env python3
"""Compare managed resolution, hidden-API access, JNI and Binder on the same artifacts."""

import argparse
import hashlib
import os
from pathlib import Path
import re
import runpy
import shlex
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
ART = runpy.run_path(str(HERE / "art-high-heap-bench.py"))
ARTIFACTS = runpy.run_path(str(ROOT / "tests/support/artifacts.py"))
OUT = ROOT / "target/differential/managed-probes"
FIXTURES = ROOT / "tests/fixtures"
GUEST = ART["GUEST"]
BINDER_ROOT = f"{GUEST}/binder-root"
SDK = Path(os.environ.get("ANDROID_HOME", os.environ.get(
    "ANDROID_SDK_ROOT", Path.home() / "Library/Android/sdk")))
NATIVE = {
    "jni": ("JniProbe", "libaether_jni_probe.so", "jni_probe.c", ()),
    "binder": ("BinderProbe", "libaether_binder_probe.so", "binder_probe.c", ("-lbinder_ndk",)),
    "properties": ("PropertiesProbe", "libaether_properties_probe.so", "properties_probe.c", ("-lc",)),
}
RESOLUTION_SHA256 = "d2408e5a012203da66a3a1d7ad7746332f8e53a228fa2641c19ea1750b628bd4"
HIDDEN_API_SHA256 = "df1c10cebe32cfa103adedf768a9fac5e608ad62c3bf5b7317ba8f05b7f3fbfb"
JNI_SHA256 = "fc32833e9c05e81cb9368e7ad4585c4a47a6938a90056f1a990b9ca2c9efa2d3"
BINDER_DEX_SHA256 = "d80e3fa99a6cce70d9908b569d5c59092a7af8e7c186252d325505c8435f5331"
BINDER_ELF_SHA256 = "28a052b64400fbfc7025080df15c2f6eae5f7047da50c17936d158236a1ef4c0"
PROPERTIES_DEX_SHA256 = "c8c14a1167efd7e1fb470bb6ed60bdddce55bf839f875a7d8c9c0b763400cccf"
PROPERTIES_ELF_SHA256 = "0dd406db29e7f38f678750656dbed826b3c4098f70c8ce4470a8eda8318ed0e9"
# ART options per hidden-API case, as in tests/differential/m03.rs.
HIDDEN_API_OPTIONS = {
    "off": (),
    "policy": ("-Xhidden-api-policy:enabled",),
    "target-26": ("-Xhidden-api-policy:enabled", "-Xtarget-sdk-version:26"),
    "target-28": ("-Xhidden-api-policy:enabled", "-Xtarget-sdk-version:28"),
    "target-36": ("-Xhidden-api-policy:enabled", "-Xtarget-sdk-version:36"),
}
MANAGED = {"resolution": "dex-resolution", "hidden-api": "hidden-api"}


def hidden_api(method_o, field_q, blocked):
    return [f"hidden-api: {name}={value}" for name, value in (
        ("unsupported", "allowed"), ("max-target-o", method_o),
        ("max-target-q", field_q), ("blocked", blocked))]


def build(probe):
    output = OUT / probe
    output.mkdir(parents=True, exist_ok=True)
    source = FIXTURES / MANAGED.get(probe, f"{probe}-probe")
    with tempfile.TemporaryDirectory() as classes:
        if probe == "resolution":
            files = [source / "ResolutionProbe.java", source / "LinkageTarget.java"]
            subprocess.run(["javac", "--release", "11", "-d", classes, *files], check=True)
            subprocess.run(["javac", "--release", "11", "-d", classes,
                            source / "runtime/LinkageTarget.java"], check=True)
        elif probe == "hidden-api":
            subprocess.run(["javac", "--release", "11", "-d", classes,
                            source / "HiddenApiProbe.java"], check=True)
        else:
            subprocess.run(["javac", "--release", "11", "-d", classes, source / f"{NATIVE[probe][0]}.java"],
                           check=True)
        subprocess.run([SDK / "build-tools/36.1.0/d8", "--debug", "--min-api", "35",
                        "--output", output, *sorted(Path(classes).glob("*.class"))], check=True)
    if probe in NATIVE:
        _, library, filename, linker = NATIVE[probe]
        subprocess.run(["/bin/sh", "-ec", """
. tests/fixtures/ndk.sh
library=$1; source=$2; output=$3; shift 3
"$ndk_bin/clang" --target="aarch64-linux-android$API_LEVEL" -O2 -ffreestanding \
    -fPIC -ffixed-x18 -fvisibility=hidden -fno-stack-protector -nostdlib -shared \
    -Wall -Wextra -Werror -Wl,-z,max-page-size=16384,-z,now,-z,defs,--build-id=sha1 \
    -Wl,-soname,"$library" "$source" -o "$output" "$@"
""", "build-native", library, source / filename, output / library, *linker], cwd=ROOT, check=True)
    return output


def capture(command, output, name, timeout=70, env=None, publish=None):
    stdout, stderr = output / f"{name}.stdout", output / f"{name}.stderr"
    with stdout.open("wb") as out, stderr.open("wb") as err:
        try:
            if publish is None:
                status = subprocess.run(command, cwd=ROOT, stdout=out, stderr=err,
                                        timeout=timeout, env=env).returncode
            else:
                deadline = time.monotonic() + timeout
                with subprocess.Popen(command, cwd=ROOT, stdout=out, stderr=err, env=env) as child:
                    try:
                        while b"properties: ready-for-publication\n" not in stdout.read_bytes():
                            if child.poll() is not None:
                                raise RuntimeError(f"{name} exited before the publication barrier")
                            if time.monotonic() >= deadline:
                                raise subprocess.TimeoutExpired(command, timeout)
                            time.sleep(0.01)
                        # The worker enters its bounded wait immediately after this marker.
                        time.sleep(0.05)
                        publish()
                        status = child.wait(timeout=max(0, deadline - time.monotonic()))
                    finally:
                        if child.poll() is None:
                            child.kill()
        except subprocess.TimeoutExpired:
            (output / f"{name}.status").write_text(f"timeout ({timeout} s)\n")
            raise
    (output / f"{name}.status").write_text(f"{status}\n")
    return subprocess.CompletedProcess(
        command, status, stdout.read_text(errors="replace"), stderr.read_text(errors="replace"))


def verify(run, environment, case):
    lines = [line for line in run.stdout.splitlines()
             if line.startswith(("resolution:", "hidden-api:", "jni:", "binder:", "properties:"))]
    expected = {
        "linkage": ["resolution: present=42", "resolution: missing-method=java.lang.NoSuchMethodError",
                    "resolution: resumed=42"],
        "missing-class": [],
        # hidden_api.cc r1: blocked and max-target-o need a target SDK to be
        # denied. max-target-q follows its compat change, enabled by default.
        "off": hidden_api("allowed", "allowed", "allowed"),
        "policy": hidden_api("allowed", "NoSuchFieldException", "allowed"),
        "target-26": hidden_api("allowed", "NoSuchFieldException", "NoSuchMethodException"),
        "target-28": hidden_api("NoSuchMethodException", "NoSuchFieldException",
                                "NoSuchMethodException"),
        "target-36": hidden_api("NoSuchMethodException", "NoSuchFieldException",
                                "NoSuchMethodException"),
        "jni": ["jni: missing-method=java.lang.UnsatisfiedLinkError", "jni: callback=22,-2 local=ok global=ok"],
        "binder": ["binder: activity=present ping=ok absent=not-found"],
        "properties": ["properties: sdk=35 callback=matched absent=not-found wait=timed-out"],
    }
    expected["publication"] = [*expected["properties"], "properties: ready-for-publication",
                               "properties: publication=observed property-serial=changed global-serial=changed"]
    if environment == "aether" and case == "target-36":
        # Known laboratory divergence. From target 29 on, ART verifies in the
        # background a DEX under the process data directory, which is empty
        # here and matches any path (oat_file_manager.cc r1). It then creates
        # `oat` beside the DEX, a write this profile does not admit.
        assert run.returncode == 3 and not lines, (environment, case, run.returncode, lines)
        assert ('linux: alteração de "/data/local/tmp/aether-diff/oat" fora do diretório admitido\n'
                in run.stderr), (environment, case)
        print(f"{environment} {case} status=3: known divergence", flush=True)
        return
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


def run_host(driver, args, logs, case, extra):
    trace = [] if args.trace_aether else ["--no-trace"]
    env = os.environ.copy()
    publish = None
    if args.android_snapshot:
        env["AETHER_TEST_ANDROID_SNAPSHOT"] = str(args.android_snapshot.resolve())
    if case == "publication":
        snapshot = logs / "session"
        ARTIFACTS["clone"](args.android_snapshot, snapshot)
        env["AETHER_TEST_ANDROID_SNAPSHOT"] = str(snapshot)
        areas = [Path("dev/__properties__") / name for name in
                 ("properties_serial", "u:object_r:debug_prop:s0")]
        initial = [(args.android_snapshot / path).read_bytes() for path in areas]

        def publish():
            result = capture([driver, "publish-property", snapshot], logs, "aether-publisher", timeout=5)
            assert result.returncode == 0, result
            assert result.stdout.strip() == "property-waiter-woken=true global-waiter-woken=true", result
            for path, before in zip(areas, initial):
                assert (args.android_snapshot / path).read_bytes() == before, path
                assert (snapshot / path).read_bytes() != before, path

    return capture([driver, "linux-launch", "dex-high-heap", *trace, args.probe, *extra],
                   logs, f"aether-{case}", timeout=args.host_timeout, env=env, publish=publish)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("probe", choices=(*MANAGED, *NATIVE))
    parser.add_argument("--logs", type=Path, required=True)
    parser.add_argument("--trace-aether", action="store_true")
    parser.add_argument("--trace-android", action="store_true",
                        help="record Binder setup and transactions with reference strace")
    parser.add_argument("--host-timeout", type=int, default=70)
    side = parser.add_mutually_exclusive_group()
    side.add_argument("--android-only", action="store_true",
                      help="verify the staged probe only on the Android reference")
    side.add_argument("--host-only", action="store_true",
                        help="replay staged Binder or properties artifacts without using ADB")
    parser.add_argument("--android-snapshot", type=Path,
                        help="use a separately staged Android resource snapshot on the host")
    parser.add_argument("--publication", action="store_true", help="run the dynamic properties comparison")
    args = parser.parse_args()
    if args.host_timeout < 1:
        parser.error("--host-timeout must be positive")
    if args.host_only and args.probe not in ("binder", "properties"):
        parser.error("--host-only requires the binder or properties probe")
    if args.trace_android and (args.host_only or args.probe != "binder"):
        parser.error("--trace-android requires a Binder comparison with the reference")
    if args.probe == "properties" and not args.android_snapshot:
        parser.error("the properties probe requires --android-snapshot")
    if args.publication and args.probe != "properties":
        parser.error("--publication requires the properties probe")
    logs = args.logs.resolve()
    logs.mkdir(parents=True, exist_ok=False)
    if args.host_only:
        fixture = OUT / args.probe
        dex = fixture / "classes.dex"
        library = fixture / "files" / GUEST.lstrip("/") / NATIVE[args.probe][1]
        dex_hash, elf_hash = ((BINDER_DEX_SHA256, BINDER_ELF_SHA256) if args.probe == "binder"
                              else (PROPERTIES_DEX_SHA256, PROPERTIES_ELF_SHA256))
        for path, expected in ((dex, dex_hash), (library, elf_hash)):
            if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != expected:
                parser.error(f"missing or changed staged artifact: {path}")
            print(f"{expected} {path.name}", flush=True)
        case = "publication" if args.publication else args.probe
        extra = [case] if args.publication else []
        verify(run_host(ART["driver"](), args, logs, case, extra), "aether", case)
        return
    fixture = build(args.probe)
    cases = (("linkage", "missing-class") if args.probe == "resolution"
             else tuple(HIDDEN_API_OPTIONS) if args.probe == "hidden-api"
             else ("publication",) if args.publication else (args.probe,))
    dex = f"{GUEST}/" + {"resolution": "m03-resolution.dex", "hidden-api": "m03-hidden-api.dex", "jni": "m04-jni.dex",
                        "binder": "m05-binder.dex", "properties": "m05-properties.dex"}[args.probe]
    subprocess.run([HERE / "reference.sh", "check"], check=True, timeout=30)
    device = ART["Device"]()
    art_root = BINDER_ROOT if args.probe == "binder" else f"{GUEST}/art-root"
    device.shell(f"mkdir -p {art_root}/etc")
    public = FIXTURES / "dex-probe/public.libraries.txt"
    if args.probe == "binder":
        # Use the same public SONAME the locked Android image exposes. Keep
        # the namespace of the older JNI and resolution fixtures intact.
        platform_list = device.shell("cat /system/etc/public.libraries.txt")
        assert "libbinder_ndk.so" in platform_list.splitlines()
        public = logs / "public.libraries.txt"
        public.write_text((FIXTURES / "dex-probe/public.libraries.txt").read_text() +
                          "libbinder_ndk.so\n")
    device.push(public, f"{art_root}/etc/public.libraries.txt")
    files = [(fixture / "classes.dex", dex)]
    if args.probe in NATIVE:
        library = NATIVE[args.probe][1]
        files.append((fixture / library, f"{GUEST}/{library}"))
    for source, destination in files:
        digest = hashlib.sha256(source.read_bytes()).hexdigest()
        device.push(source, destination)
        assert device.digests([destination]).get(destination) == digest
        print(f"{digest} {source.name}", flush=True)
    if args.probe in MANAGED:
        assert hashlib.sha256((fixture / "classes.dex").read_bytes()).hexdigest() == (
            RESOLUTION_SHA256 if args.probe == "resolution" else HIDDEN_API_SHA256)
    else:
        if args.probe == "binder":
            assert hashlib.sha256((fixture / "classes.dex").read_bytes()).hexdigest() == BINDER_DEX_SHA256
        if args.probe == "properties":
            assert hashlib.sha256((fixture / "classes.dex").read_bytes()).hexdigest() == PROPERTIES_DEX_SHA256
        subprocess.run([HERE / "runner/build.sh"], check=True)
        helper = f"{GUEST}/managed-ref"
        device.push(HERE / "runner/build/aether-ref", helper)
        device.shell(f"chmod 755 {helper}")
        native = f"{GUEST}/{library}"
        source = fixture / library
        digest = hashlib.sha256(source.read_bytes()).hexdigest()
        expected = {"jni": JNI_SHA256, "binder": BINDER_ELF_SHA256,
                    "properties": PROPERTIES_ELF_SHA256}[args.probe]
        assert digest == expected
        stats = device.shell(f"{helper} fs-info {native}").strip()
        assert re.fullmatch(r"[a-f0-9]{240}", stats), "invalid Android statfs"
        snapshot = fixture / "files"
        target = snapshot / native.lstrip("/")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(source.read_bytes())
        manifest = f"file {native} {digest}\nfs {native} {stats}\n"
        if args.probe == "binder":
            config = f"{art_root}/etc/public.libraries.txt"
            target = snapshot / config.lstrip("/")
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(public.read_bytes())
            manifest += f"dir {art_root}\ndir {art_root}/etc\n"
            manifest += f"file {config} {hashlib.sha256(target.read_bytes()).hexdigest()}\n"
        (snapshot / "manifest.txt").write_text(manifest)
        (logs / "statfs.hex").write_text(stats + "\n")
    identity = ART["stage_variant"](device)
    print(identity, flush=True)
    variant = ART["VARIANT"]
    boot = ":".join(f"{variant}/javalib/{jar}.jar" for jar in ART["JARS"])
    boot += ":/apex/com.android.i18n/javalib/core-icu4j.jar"
    class_name = {"resolution": "ResolutionProbe", "hidden-api": "HiddenApiProbe"}.get(
        args.probe) or NATIVE[args.probe][0]
    command = [f"{variant}/bin/dalvikvm64", "-Xgc:SS", *ART["COMMON"],
               f"-Xbootclasspath:{boot}", *ART["HEAP"], "-Xuse-stderr-logger", "-cp", dex, class_name]
    if args.trace_android:
        command = ["strace", "-f", "-yy", "-ttt", "-e",
                   "trace=openat,faccessat,fstat,close,mmap,ioctl,futex,clone,prctl", *command]
    driver = ART["driver"]()
    for case in cases:
        extra = [case] if args.probe in MANAGED or case == "publication" else []
        # The guest receives the mode as ART options, never as an argument.
        reference = (command[:1] + list(HIDDEN_API_OPTIONS[case]) + command[1:]
                     if args.probe == "hidden-api" else command + extra)
        publish = None
        if case == "publication":
            device.shell("setprop debug.aether.publication before")

            def publish():
                subprocess.run([*device.adb, "shell", "setprop debug.aether.publication after"],
                               check=True, timeout=4)

        try:
            android = capture([*device.adb, "shell",
                               f"cd {GUEST} && ANDROID_ROOT={art_root} "
                               f"LD_LIBRARY_PATH={variant}/lib64:/apex/com.android.i18n/lib64 "
                               f"timeout -k 2 60 {shlex.join(reference)}"],
                              logs, f"android-{case}", publish=publish)
        finally:
            if case == "publication":
                device.shell("setprop debug.aether.publication ''")
        verify(android, "android-ss", case)
        if not args.android_only:
            verify(run_host(driver, args, logs, case, extra), "aether", case)


if __name__ == "__main__":
    main()
