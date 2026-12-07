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
SERVICES = "/system/framework/services.jar"
DEX = "419db4880c098f2ac031c0c36d47dde67381f9be71ce3b598b0743ec77c5becf"
QUEUE = "25a58c402572b5feb1c204b5603d5ee52fc08f4ea02da0201fd2eb86d320c153"
ASSETS = "34d73519d7dbdd6dd5542b50a3eefd102000e23649ac9b1afe759f47b34821c0"
BINDER = "60cc0e35e1fa636e9aa27538608f2d18edee88722a70d98870f94a848a7b2510"
ASSET_MANAGER = "b2a3d39c8c7bfc88a63c71ac4e57766e6f27376b3a6ba3ce8ea62caad22ee078"
LIBRARIES = {"queue": QUEUE, "assets": ASSETS, "binder": BINDER, "asset-manager": ASSET_MANAGER}
COMPONENTS = {
    "dispatch": ("binder", "queue"),
    "asset-manager": ("binder", "asset-manager"),
    "manifest": ("binder", "asset-manager"),
}
JAR = "f3a7bca4fadf18b9454d004f7aec9dea9a44cb197e61df80ed545a97e87b107c"
SERVICES_SHA = "3ba7e6040ba7db37e4c2be01c398326b053ce7dd3e99eca6ed535e422c611eda"
SYSTEM_APK = "/system/framework/framework-res.apk"
SYSTEM_APK_SHA = "301aa36a99e84c1c9e18f3c4bb460a4d45a275472796d3746a8f2778db9dd746"
CONSCRYPT = "/apex/com.android.conscrypt/javalib/conscrypt.jar"
CONSCRYPT_SHA = "c498f63443a847805325ff5bdf7f13afb8fc01c089e0c555db5586d471e5d54c"
HOSTED_CRYPTO_SHA = "ae1759307daad92c033b8301842c882485f984e2dcbc0db86f9036d1b24cd3d8"
PROCESS = "c11a786c1634bf3efb93e12f19c8f70ef634e7925aa949e98789543b1ed6e54e"
LAUNCHER = "2a0d11e2a546f457c66d673c0236bf2c09b93c6a0286506d8ea9b3c3f38f07ec"
APK = ROOT / "tests/fixtures/activity-probe/build/activity-probe-unsigned.apk"
APK_SHA = "cb669a1bbbe7d8b9d90abe5591e6dc56d387cf95c09b7081e7c65fda44c871d3"


def check_file(file, digest):
    if hashlib.sha256(file.read_bytes()).hexdigest() != digest:
        raise RuntimeError(f"unexpected SHA-256: {file}")
    print(f"{digest} {file.name}", flush=True)

def library_name(component):
    return f"libaether_framework_{component.replace('-', '_')}.so"


def android(logs, mode):
    subprocess.run([HERE / "reference.sh", "check"], check=True, timeout=30)
    device = ART["Device"]()
    if device.digests([FRAMEWORK]).get(FRAMEWORK) != JAR:
        raise RuntimeError("reference framework.jar differs")
    if mode == "asset-manager" and device.digests([SYSTEM_APK]).get(SYSTEM_APK) != SYSTEM_APK_SHA:
        raise RuntimeError("reference framework-res.apk differs")
    if mode == "server-classes" and device.digests([SERVICES]).get(SERVICES) != SERVICES_SHA:
        raise RuntimeError("reference services.jar differs")
    ART["stage_variant"](device)
    directory = device.shell("mktemp -d /data/local/tmp/aether-framework.XXXXXXXX").strip()
    variant = ART["VARIANT"]
    remote_dex = f"{directory}/classes.dex"
    parts = [f"{variant}/javalib/{name}.jar" for name in ART["JARS"]]
    parts.extend(("/apex/com.android.i18n/javalib/core-icu4j.jar", FRAMEWORK))
    if mode in ("asset-manager", "crypto"):
        if device.digests([CONSCRYPT]).get(CONSCRYPT) != CONSCRYPT_SHA:
            raise RuntimeError("reference Conscrypt differs")
        parts.append(CONSCRYPT)
    try:
        device.push(FIXTURE / "classes.dex", remote_dex)
        expected = {remote_dex: DEX}
        parameters = []
        executable = f"{variant}/bin/dalvikvm64"
        library_path = f"{variant}/lib64:/apex/com.android.i18n/lib64"
        if mode:
            parts.append(remote_dex)
            parameters.append(mode)
            if mode == "server-classes":
                parameters.append(SERVICES)
            for component in COMPONENTS.get(mode, (mode,) if mode in LIBRARIES else ()):
                library = library_name(component)
                native = f"{directory}/{library}"
                device.push(FIXTURE / library, native)
                expected[native] = LIBRARIES[component]
                parameters.append(native)
            if mode in ("assets", "asset-manager", "manifest"):
                apk = f"{directory}/activity-probe.apk"
                device.push(APK, apk)
                expected[apk] = APK_SHA
                parameters.append(apk)
            if mode == "process-name":
                for name, digest in (("aether-framework-launch", LAUNCHER),
                                     ("libaether_framework_process.so", PROCESS)):
                    remote = f"{directory}/{name}"
                    device.push(FIXTURE / name, remote)
                    expected[remote] = digest
                executable = f"{directory}/aether-framework-launch"
                device.shell(f"chmod 700 {shlex.quote(executable)}")
                library_path = f"{directory}:{library_path}"
        if device.digests(list(expected)) != expected:
            raise RuntimeError("remote fixture differs")
        command = [
            "env", "ANDROID_ROOT=/system",
            f"LD_LIBRARY_PATH={library_path}",
            "timeout", "-k", "2", "45", executable, "-Xgc:SS",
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
    probe.add_argument("--asset-manager", action="store_true")
    probe.add_argument("--manifest", action="store_true")
    probe.add_argument("--crypto", action="store_true")
    probe.add_argument("--asset-manager-hosted", action="store_true")
    probe.add_argument("--process-name", action="store_true")
    probe.add_argument("--server-classes", action="store_true")
    args = parser.parse_args()
    check_file(FIXTURE / "classes.dex", DEX)
    check_file(args.assets / "framework.jar", JAR)
    modes = (("queue", args.queue), ("assets", args.resources), ("binder", args.binder),
             ("dispatch", args.dispatch), ("asset-manager", args.asset_manager),
             ("manifest", args.manifest), ("crypto", args.crypto),
             ("asset-manager", args.asset_manager_hosted), ("process-name", args.process_name),
             ("server-classes", args.server_classes))
    mode = next((name for name, requested in modes if requested), None)
    if mode:
        for component in COMPONENTS.get(mode, (mode,) if mode in LIBRARIES else ()):
            check_file(FIXTURE / library_name(component), LIBRARIES[component])
    if mode in ("assets", "asset-manager", "manifest"):
        check_file(APK, APK_SHA)
    if mode == "asset-manager":
        check_file(args.assets / "framework-res.apk", SYSTEM_APK_SHA)
    if mode in ("asset-manager", "crypto"):
        check_file(args.assets / "conscrypt.jar", CONSCRYPT_SHA)
    if args.side == "aether" and (args.crypto or args.asset_manager_hosted):
        check_file(args.assets / "hosted-libcrypto.so", HOSTED_CRYPTO_SHA)
    if args.process_name:
        check_file(FIXTURE / "libaether_framework_process.so", PROCESS)
        check_file(FIXTURE / "aether-framework-launch", LAUNCHER)
    if args.server_classes:
        check_file(args.assets / "services.jar", SERVICES_SHA)
    logs = args.logs.resolve()
    logs.mkdir(parents=True)
    if args.side == "android":
        run = android(logs, mode)
    else:
        command = [
            ART["driver"](), "linux-launch", "dex-high-heap", "framework", str(args.assets.resolve())
        ]
        if mode:
            command.append("asset-manager-hosted" if args.asset_manager_hosted else mode)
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
    if mode in ("asset-manager", "manifest"):
        expected.append("framework: XmlBlock resolved the manifest and exported activity")
    if mode == "asset-manager":
        expected.append("framework: Resources resolved application and system tables")
    if args.crypto:
        expected.append("framework: Conscrypt matched the SHA-256 vector")
    if args.process_name:
        expected.append("framework: Process.setArgV0 set the guest task name")
    if args.server_classes:
        expected.append("framework: upstream activity, task, and package service classes resolved")
    if run.returncode != 0 or observed != expected:
        raise RuntimeError(f"{args.side}: status={run.returncode}; see {logs}")
    for line in observed:
        print(line)


if __name__ == "__main__":
    main()
