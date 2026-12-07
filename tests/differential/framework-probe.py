#!/usr/bin/env python3
"""Compare the selected framework bootstrap on the Aether and Android runtimes."""
import argparse
import hashlib
from pathlib import Path
import runpy
import shlex
import subprocess

HERE = Path(__file__).resolve().parent
ART = runpy.run_path(str(HERE / "art-high-heap-bench.py"))
MANAGED = runpy.run_path(str(HERE / "managed-probes.py"))
ROOT = HERE.parents[1]
FIXTURE = ROOT / "target/differential/framework-probe"
FRAMEWORK = "/system/framework/framework.jar"
DEX = "a23060e378d72efd83b1ff9fcd8768fe8847d6cb299e08f7d82ba041323e422e"
QUEUE = "25a58c402572b5feb1c204b5603d5ee52fc08f4ea02da0201fd2eb86d320c153"
ASSETS = "34d73519d7dbdd6dd5542b50a3eefd102000e23649ac9b1afe759f47b34821c0"
BINDER = "1430106663315d175e47742793320b45208e2d3e3f99e2b9c42f7003da3833f7"
LIBRARIES = {"queue": QUEUE, "assets": ASSETS, "binder": BINDER}
JAR = "f3a7bca4fadf18b9454d004f7aec9dea9a44cb197e61df80ed545a97e87b107c"
APK = ROOT / "tests/fixtures/activity-probe/build/activity-probe-unsigned.apk"
APK_SHA = "cb669a1bbbe7d8b9d90abe5591e6dc56d387cf95c09b7081e7c65fda44c871d3"


def check_file(file, digest):
    if hashlib.sha256(file.read_bytes()).hexdigest() != digest:
        raise RuntimeError(f"unexpected SHA-256: {file}")
    print(f"{digest} {file.name}", flush=True)


def android(logs, mode):
    subprocess.run([HERE / "reference.sh", "check"], check=True, timeout=30)
    device = ART["Device"]()
    if device.digests([FRAMEWORK]).get(FRAMEWORK) != JAR:
        raise RuntimeError("reference framework.jar differs")
    ART["stage_variant"](device)
    directory = device.shell("mktemp -d /data/local/tmp/aether-framework.XXXXXXXX").strip()
    variant = ART["VARIANT"]
    remote_dex = f"{directory}/classes.dex"
    parts = [f"{variant}/javalib/{name}.jar" for name in ART["JARS"]]
    parts.extend(("/apex/com.android.i18n/javalib/core-icu4j.jar", FRAMEWORK))
    try:
        device.push(FIXTURE / "classes.dex", remote_dex)
        expected = {remote_dex: DEX}
        parameters = []
        if mode:
            parts.append(remote_dex)
            parameters.append(mode)
            for component in ("binder", "queue") if mode == "dispatch" else (mode,):
                library = f"libaether_framework_{component}.so"
                native = f"{directory}/{library}"
                device.push(FIXTURE / library, native)
                expected[native] = LIBRARIES[component]
                parameters.append(native)
            if mode == "assets":
                apk = f"{directory}/activity-probe.apk"
                device.push(APK, apk)
                expected[apk] = APK_SHA
                parameters.append(apk)
        if device.digests(list(expected)) != expected:
            raise RuntimeError("remote fixture differs")
        command = [
            "env", "ANDROID_ROOT=/system",
            f"LD_LIBRARY_PATH={variant}/lib64:/apex/com.android.i18n/lib64",
            "timeout", "-k", "2", "45", f"{variant}/bin/dalvikvm64", "-Xgc:SS",
            *ART["COMMON"], f"-Xbootclasspath:{':'.join(parts)}", *ART["HEAP"],
            "-Xuse-stderr-logger", "-cp", remote_dex, "FrameworkProbe",
        ]
        command.extend(parameters)
        return MANAGED["capture"](
            [*device.adb, "shell", shlex.join(command)], logs, "android", timeout=55)
    finally:
        device.shell(f"rm -rf -- {shlex.quote(directory)}", check=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--side", choices=("aether", "android"), required=True)
    parser.add_argument("--assets", type=Path, required=True)
    parser.add_argument("--logs", type=Path, required=True)
    probe = parser.add_mutually_exclusive_group()
    probe.add_argument("--queue", action="store_true")
    probe.add_argument("--resources", action="store_true")
    probe.add_argument("--binder", action="store_true")
    probe.add_argument("--dispatch", action="store_true")
    args = parser.parse_args()
    check_file(FIXTURE / "classes.dex", DEX)
    check_file(args.assets / "framework.jar", JAR)
    if args.queue or args.dispatch:
        check_file(FIXTURE / "libaether_framework_queue.so", QUEUE)
    if args.resources:
        check_file(FIXTURE / "libaether_framework_assets.so", ASSETS)
        check_file(APK, APK_SHA)
    if args.binder or args.dispatch:
        check_file(FIXTURE / "libaether_framework_binder.so", BINDER)
    modes = (("queue", args.queue), ("assets", args.resources), ("binder", args.binder),
             ("dispatch", args.dispatch))
    mode = next((name for name, requested in modes if requested), None)
    logs = args.logs.resolve()
    logs.mkdir(parents=True)
    if args.side == "android":
        run = android(logs, mode)
    else:
        command = [
            ART["driver"](), "linux-launch", "dex-high-heap", "framework", str(args.assets.resolve())
        ]
        if mode:
            command.append(mode)
        run = MANAGED["capture"](command, logs, "aether", timeout=55)
    observed = [line for line in run.stdout.splitlines() if line.startswith("framework: ")]
    expected = ["framework: boot classes and context hierarchy resolved"]
    if args.queue:
        expected.append("framework: upstream MessageQueue initialized and woken on quit")
    if args.resources:
        expected.append("framework: APK resource strings decoded and missing APK rejected")
        expected.append("framework: APK classes resolved in their own application loader")
    if args.binder or args.dispatch:
        expected.append("framework: upstream Binder and Parcel preserved the object and identity")
    if args.dispatch:
        expected.append("framework: upstream Looper dispatched ordered callbacks and quit")
    if run.returncode != 0 or observed != expected:
        raise RuntimeError(f"{args.side}: status={run.returncode}; see {logs}")
    for line in observed:
        print(line)


if __name__ == "__main__":
    main()
