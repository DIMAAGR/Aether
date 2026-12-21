#!/usr/bin/env python3
"""Compare the selected framework bootstrap on the Aether and Android runtimes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import runpy
import shlex
import subprocess

HERE = Path(__file__).resolve().parent
ART = runpy.run_path(str(HERE / "art-high-heap-bench.py"))
MANAGED = runpy.run_path(str(HERE / "managed-probes.py"))
ROOT = HERE.parents[1]
ARTIFACTS = runpy.run_path(str(ROOT / "tests/support/artifacts.py"))
PROPERTY_LOCK = ROOT / "src/core/app/activity/framework_properties.lock"
FIXTURE = ROOT / "target/differential/framework-probe"
FRAMEWORK = "/system/framework/framework.jar"
SERVICES = "/system/framework/services.jar"
DEX = "2dcab669f0997f8fb10e47f7709c992d92f2cdcdc027f5161904e739ffda9999"
QUEUE = "25a58c402572b5feb1c204b5603d5ee52fc08f4ea02da0201fd2eb86d320c153"
ASSETS = "34d73519d7dbdd6dd5542b50a3eefd102000e23649ac9b1afe759f47b34821c0"
BINDER = "2979bdd6be2e83eb875f89d5fa632d7019e6c093b2d6a06f3b441ea50ab1259a"
ASSET_MANAGER = "b2a3d39c8c7bfc88a63c71ac4e57766e6f27376b3a6ba3ce8ea62caad22ee078"
LIBRARIES = {"queue": QUEUE, "assets": ASSETS, "binder": BINDER, "asset-manager": ASSET_MANAGER}
COMPONENTS = {
    "dispatch": ("binder", "queue"),
    "asset-manager": ("binder", "asset-manager"),
    "manifest": ("binder", "asset-manager"),
    "r8-divergence": ("binder", "asset-manager"),
}
# The probe dex and the module variants built by tests/fixtures/r8-divergence-probe,
# in the order FrameworkProbe passes them on.
R8_PROBE = ROOT / "target/differential/r8-divergence-probe"
R8_FILES = (
    ("classes.dex", "73307f5836b030bf6427f3dfcb1cea408f445625a45b5178428e6c103322aa8b"),
    ("permission-build.jar", "60a63b126c3f2cb3f4663f348ac3dad8e6213b5d5b7cb5d59210bfe3ee05d830"),
    ("permission-r1.dex", "4646f24f7573159e48b3cc445dd71ef39daa6228ff490aad6895d85a104348bf"),
    ("sdksandbox-build.jar", "4c5fb8bf35b799789402fac2461f56bd7694bd47ff7068093133b8c4d2c3b45f"),
    ("sdksandbox-r1.dex", "30e2f1092a94d87287ff8a68b359a49e518e33e7cd410ccf0f40a5485978aaca"),
)
R8_ORACLE = HERE / "r8-divergence.expected"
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
            if mode == "r8-divergence":
                for name, digest in R8_FILES:
                    remote = f"{directory}/r8-{name}"
                    device.push(R8_PROBE / name, remote)
                    expected[remote] = digest
                    parameters.append(remote)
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


def project_framework_properties(source, destination, pins, store):
    """Reuse the exact read-only reference areas without changing the source snapshot."""
    observed = {}
    for guest, digest in pins.items():
        file = source / guest.lstrip("/")
        if not file.is_file() or file.is_symlink():
            raise RuntimeError(f"missing reference property {guest}")
        current = ARTIFACTS["sha256_file"](file)
        if current != digest:
            observed[guest] = current
    if not observed:
        return {}
    manifest = (source / "manifest.txt").read_text()
    for guest, current in observed.items():
        rows = [line.split() for line in manifest.splitlines()
                if line.startswith("file " + guest + " ")]
        if len(rows) != 1 or rows[0][2] != current:
            raise RuntimeError(f"reference property manifest differs: {guest}")
    ARTIFACTS["clone"](source, destination, allow_copy=False)
    for guest, current in observed.items():
        digest = pins[guest]
        file = destination / guest.lstrip("/")
        store.materialize(digest, file, mode=file.stat().st_mode & 0o777, replace=True)
        if ARTIFACTS["sha256_file"](file) != digest:
            raise RuntimeError(f"reference property projection differs: {guest}")
        manifest = manifest.replace(f"file {guest} {current}", f"file {guest} {digest}", 1)
        if ARTIFACTS["sha256_file"](source / guest.lstrip("/")) != current:
            raise RuntimeError(f"reference property source changed: {guest}")
    (destination / "manifest.txt").write_text(manifest)
    return {guest: {"before": current, "reference": pins[guest]} for guest, current in observed.items()}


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
    probe.add_argument("--r8-divergence", action="store_true")
    parser.add_argument("--capture-oracle", action="store_true",
                        help="record the Android transcript of --r8-divergence as the oracle")
    args = parser.parse_args()
    if args.capture_oracle and not (args.r8_divergence and args.side == "android"):
        parser.error("--capture-oracle requires --side android --r8-divergence")
    check_file(FIXTURE / "classes.dex", DEX)
    check_file(args.assets / "framework.jar", JAR)
    modes = (("queue", args.queue), ("assets", args.resources), ("binder", args.binder),
             ("dispatch", args.dispatch), ("asset-manager", args.asset_manager),
             ("manifest", args.manifest), ("crypto", args.crypto),
             ("asset-manager", args.asset_manager_hosted), ("process-name", args.process_name),
             ("server-classes", args.server_classes), ("r8-divergence", args.r8_divergence))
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
    if args.r8_divergence:
        for name, digest in R8_FILES:
            check_file(R8_PROBE / name, digest)
        if not args.capture_oracle and not R8_ORACLE.is_file():
            raise RuntimeError(f"missing oracle: {R8_ORACLE}")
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
        env = None
        if mode in ("asset-manager", "manifest") and "AETHER_TEST_ANDROID_SNAPSHOT" not in os.environ:
            source = ROOT / "target/differential/art/high-heap-apex/files"
            projection = logs / "property-snapshot"
            pins = {guest: digest for digest, guest in map(str.split, PROPERTY_LOCK.read_text().splitlines())}
            changes = project_framework_properties(source, projection, pins, ARTIFACTS["Store"]())
            if changes:
                (logs / "property-projection.json").write_text(json.dumps(changes, indent=2) + "\n")
                env = dict(os.environ, AETHER_TEST_ANDROID_SNAPSHOT=str(projection))
        run = MANAGED["capture"](command, logs, "aether", timeout=55, env=env)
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
    if args.r8_divergence:
        expected.extend((
            "framework: R8 variants dispatched Binder transactions identically",
            "framework: R8 variants differ in transaction names only as derived",
            "framework: R8 variants and invocation forms resolved equals identically",
        ))
    if run.returncode != 0 or observed != expected:
        raise RuntimeError(f"{args.side}: status={run.returncode}; see {logs}")
    if args.r8_divergence:
        transcript = "".join(f"{line}\n" for line in run.stdout.splitlines()
                             if line.startswith("r8: "))
        (logs / "r8-transcript.txt").write_text(transcript)
        if args.capture_oracle:
            R8_ORACLE.write_text(transcript)
        elif transcript != R8_ORACLE.read_text():
            raise RuntimeError(f"{args.side}: R8 transcript differs from {R8_ORACLE}")
        print(f"{hashlib.sha256(transcript.encode()).hexdigest()} r8-transcript.txt")
    for line in observed:
        print(line)


if __name__ == "__main__":
    main()
