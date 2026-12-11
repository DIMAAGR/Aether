#!/usr/bin/env python3
"""Compile the Android 15 SettingsProvider from pinned source, without fixture keys."""
import argparse
import os
from pathlib import Path
import re
import runpy
import sys
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
BASE = runpy.run_path(str(HERE / "build.py"))
run, output, require, sha = BASE["run"], BASE["output"], BASE["require"], BASE["sha"]
INSTALLER = runpy.run_path(str(HERE / "installer.py"))["INPUTS"]
INPUTS = {
    "settings-source.tar.gz": BASE["SETTINGS_SOURCE"],
    "aconfigd.tar.gz": ("platform/system/server_configurable_flags", "aconfigd", "eb8195be6cde78bcebb58991bd203c4b04c3360056069eb040199d801e8812d6"),
    "rotation-lock.tar.gz": ("platform/frameworks/base", "packages/SettingsLib/DeviceStateRotationLock", "2af697ea265dd1d54f2d505a99e9f9a099fa6bbdc088ff46f51da623d84f31ae"),
    "display-utils.tar.gz": ("platform/frameworks/base", "packages/SettingsLib/DisplayUtils", "e42e25e41443105d1b9ec1a30cd3810a2b5f21fabbd736085524648f4e3afe42"),
    "aconfig.proto": ("platform/build", "tools/aconfig/aconfig_protos/protos/aconfig.proto", "fbc1e6d3b1975d39bec28f06c9d8e7e3c341232723b0822821d27c0255396d56"),
    "java-event-log-tags.py": ("platform/build", "tools/java-event-log-tags.py", "e662046c9466f9abf70faf0e59ed47e9d0f717202f726be592dd360b4deb6c0b"),
    "event_log_tags.py": ("platform/build", "tools/event_log_tags.py", "94478e2b6a0e006faeac6b121dda5eee55fdeb3c64c9c8dad488d07efc90cf7d"),
    "ChangeId.java": ("tools/platform-compat", "java/android/compat/annotation/ChangeId.java", "2771603c09cb3fab5b957a7b35571e8a3a6e642ea4fba0f3ce062cac7eac7ada"),
    "EnabledSince.java": ("tools/platform-compat", "java/android/compat/annotation/EnabledSince.java", "eab4e720790a210f10ec1dd59499bcef584b43de1d97c44b1b2f619ce2a935fb"),
}
for shared in ("aconfig", "UnsupportedAppUsage.java", "AconfigFlagAccessor.java", "AssumeTrueForR8.java",
               "AssumeFalseForR8.java", "ap3a-flags.tar.gz", "root-flags.tar.gz"):
    INPUTS[shared] = INSTALLER[shared]
INPUTS["framework-res-src.tar.gz"] = BASE["SOURCES"]["framework-res-src.tar.gz"]
# The protobuf release of external/protobuf in the r1, and the reader that turns
# the reference DEX into the classes javac links against.
MAVEN = "https://repo1.maven.org/maven2/com/google/protobuf/"
DOWNLOADS = {
    "protobuf-javalite.jar": (MAVEN + "protobuf-javalite/3.21.12/protobuf-javalite-3.21.12.jar",
                              "cf678ab3fbc992f4b4654a86c03557c21904d635202b67688fcb2eca442c2d40"),
    "protoc": (MAVEN + "protoc/3.21.12/protoc-3.21.12-osx-aarch_64.exe",
               "9f40368c858666e7036df0b9b58a4acd085fed58ab531294c3e5b5820f8af360"),
    "dex2jar.zip": ("https://github.com/pxb1988/dex2jar/releases/download/v2.4/dex-tools-v2.4.zip",
                    "ee7c45eb3c1d2474a6145d8d447e651a736a22d9664b6d3d3be5a5a817dda23a"),
}
# Boot classpath of the reference image: the hidden APIs the module is written against.
# None of these bytes enters the APK.
REFERENCE = {
    "framework.jar": "f3a7bca4fadf18b9454d004f7aec9dea9a44cb197e61df80ed545a97e87b107c",
    "core-libart.jar": "43ccd4e29eb1b8f88145ecbb714026b6548f2bdf462bf1c74c66e4725a6b2fed",
    "ext.jar": "ff7ad0acd65a2a0aa60ec258e647315f971647d25372041a1f826fdcb6d4be73",
    "framework-bluetooth.jar": "d73b49bd7b726ccdfd269e5aedc9be8d2aeb4e1a06867dd364532f585d1135a8",
    "framework-configinfrastructure.jar": "8cba4e843dd29236a17d31ad95fb5d59569a603a4b2ee16df6616eb0c6788972",
    "framework-connectivity.jar": "b9ce13844106c39189d94b539618313656a1ccadcf1b52922126883e10bc8a25",
    "framework-location.jar": "fa815629a4d95405e8c4480d6f14c1c629243d1a5c02cf0d88309a3386bde97c",
    "framework-permission-s.jar": "11c411079edc3e0f561feecec9b93985e11c8de23571ea664d7e0e65081eb010",
    "framework-statsd.jar": "7de0a2048466e68c2ab50551fc1a93c5c195dce2a09e3b6fd2e3c8a633268f55",
    "framework-wifi.jar": "7fab09515f2bb85fccef0834ccb89628875101c43a7684c0e07315aada7fed18",
    "telephony-common.jar": "890c86656ce414415be0e89ff5088345d414e54ba252830abbf0a9327a487b7d",
}
# The Kotlin 2.0.21 compiler that ships inside the Gradle 8.14.1 of the installer recipe.
KOTLIN = {
    "kotlin-stdlib-2.0.21.jar": "f31cc53f105a7e48c093683bbd5437561d1233920513774b470805641bedbc09",
    "kotlin-compiler-embeddable-2.0.21.jar": "9fa8cdd1de0dccffe154c997d423ec6b5f53cd6d9177e3a77a9b0de03fb1bc81",
    "kotlin-daemon-embeddable-2.0.21.jar": "b1a0a73c5022f8dd05a638c6b76b2bd7361818a1f3860ff2644133b1dd2bdb03",
    "kotlin-reflect-2.0.21.jar": "3ad2fcad0c09ddc0922debab4444d612144b7b465b75a8bb7587e20ddfafd799",
    "kotlin-script-runtime-2.0.21.jar": "9c111f8d08ade455566272d561921adc2b2cb6b7a4ccee38d9829c5e3a1ca6a3",
    "kotlinx-coroutines-core-jvm-1.6.4.jar": "c24c8bb27bb320c4a93871501a7e5e0c61607638907b197aef675513d4c820be",
    "annotations-24.0.1.jar": "61666dbce7e42e6c85b43c04fcfb8293a21dcb55b3c80e869270ce42c01a6b35",
    "trove4j-1.0.20200330.jar": "c5fd725bffab51846bf3c77db1383c60aaaebfe1b7fe2f00d23fe1b7df0a439d",
}
# device_config_service_flags_java and aconfig_new_storage_flags_lib.
FLAGS = {
    "com.android.providers.settings":
        "settings-source/src/com/android/providers/settings/device_config_service.aconfig",
    "com.android.aconfig_new_storage": "aconfigd/new_aconfig_storage.aconfig",
}


def downloads(cache, work):
    cache.mkdir(parents=True, exist_ok=True)
    for name, (url, digest) in DOWNLOADS.items():
        cached = cache / name
        data = cached.read_bytes() if cached.exists() else output(
            "curl", "--fail", "--silent", "--show-error", "--location", "--proto", "=https",
            "--proto-redir", "=https", "--max-time", "120", url)
        require(sha(data) == digest, f"download digest mismatch: {name}")
        (work / name).write_bytes(data)
        if not cached.exists():
            with tempfile.NamedTemporaryFile(dir=cache, delete=False) as f:
                f.write(data)
            os.replace(f.name, cached)


def copies(directories, expected, dest):
    """Copy the pinned files into dest, so what is checked is what is used."""
    dest.mkdir()
    for name, digest in expected.items():
        found = next((d / name for d in directories if (d / name).is_file()), None)
        require(found is not None, f"input not found: {name}")
        data = found.read_bytes()
        require(sha(data) == digest, f"input digest mismatch: {name}")
        (dest / name).write_bytes(data)


def link_classes(java, work, reference):
    """Class files of the reference DEX, for javac only."""
    with zipfile.ZipFile(work / "dex2jar.zip") as archive:
        archive.extractall(work / "dex2jar")
    libraries = work / "dex2jar/dex-tools-v2.4/lib"
    classes = work / "link"
    classes.mkdir()
    for source in sorted(reference.iterdir()):
        raw = work / "raw.jar"
        run(java, "-Xmx3g", "-cp", f"{libraries}/*", "com.googlecode.dex2jar.tools.Dex2jarCmd",
            "-n", "-f", "-o", raw, source)
        with zipfile.ZipFile(raw) as old, zipfile.ZipFile(classes / source.name, "w") as new:
            for name in old.namelist():
                data = old.read(name)
                if name.endswith(".class"):
                    # The tool writes class version 50, which predates the static
                    # interface methods these classes have. Version 52 allows them.
                    data = data[:4] + b"\0\0\0\x34" + data[8:]
                new.writestr(name, data)
    return classes


def flags(work, out):
    tool = work / "aconfig"
    tool.chmod(0o700)
    for package, declarations in FLAGS.items():
        declarations = work / declarations
        declared = set(re.findall(r'^\s*name:\s*"([^"]+)"', declarations.read_text(), re.M))
        cache = work / (package + ".pb")
        command = [tool, "create-cache", "--container", "system", "--package", package,
                   "--declarations", declarations, "--cache", cache]
        for release in ("root-flags", "ap3a-flags"):
            for entry in sorted((work / release).rglob("*.textproto")):
                data = entry.read_text()
                if f'package: "{package}"' in data and re.search(r'name:\s*"([^"]+)"', data)[1] in declared:
                    command.extend(["--values", entry])
        run(*command)
        run(tool, "create-java-lib", "--cache", cache, "--mode", "production", "--out", out)


def compile_apk(work, jdk):
    java, aapt, d8 = jdk / "bin/java", BASE["TOOLS"] / "aapt2", BASE["D8"]
    public = BASE["SDK"] / "platforms/android-35/android.jar"
    source, generated = work / "settings-source", work / "generated"
    provider = generated / "com/android/providers/settings"
    provider.mkdir(parents=True)
    flags(work, generated)
    (work / "protoc").chmod(0o700)
    run(work / "protoc", f"--java_out=lite:{generated}", "-I", work, work / "aconfig.proto")
    run(sys.executable, work / "java-event-log-tags.py", "-o", provider / "EventLogTags.java",
        source / "src/com/android/providers/settings/EventLogTags.logtags")
    apk = work / "settings.apk"
    run(aapt, "compile", "--dir", source / "res", "-o", work / "settings.zip")
    run(aapt, "link", "-I", BASE["framework"](work), "--manifest", source / "AndroidManifest.xml",
        "--java", generated, "--min-sdk-version", "35", "--target-sdk-version", "35",
        "--version-code", "35", "--version-name", "15", "--no-auto-version", "-o", apk,
        work / "settings.zip")
    links = link_classes(java, work, work / "reference")
    # framework.jar first: the modules' jars carry no class of it.
    jars = sorted(links.iterdir(), key=lambda jar: (jar.name != "framework.jar", jar.name))
    libraries = [work / "protobuf-javalite.jar", work / "kotlin/kotlin-stdlib-2.0.21.jar"]
    classpath = ":".join(str(jar) for jar in [*jars, *libraries, public])
    kotlin, classes = work / "kotlin-classes", work / "classes"
    rotation = work / "rotation-lock/src"
    run(java, "-cp", ":".join(str(jar) for jar in sorted((work / "kotlin").iterdir())),
        "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler", "-no-stdlib", "-no-reflect", "-jvm-target", "17",
        "-cp", classpath, "-d", kotlin, *sorted(rotation.rglob("*.kt")))
    roots = (source / "src", work / "aconfigd/srcs", rotation, work / "display-utils/src", generated)
    run(jdk / "bin/javac", "--release", "17", "-nowarn", "-proc:none", "-d", classes,
        "-cp", f"{kotlin}:{classpath}", *sorted(file for root in roots for file in root.rglob("*.java")),
        *sorted(work / name for name in INPUTS if name.endswith(".java")))
    run(java, "-cp", d8, "com.android.tools.r8.D8", "--release", "--min-api", "35", "--lib", public,
        "--classpath", links / "framework.jar", "--output", work / "dex.zip",
        *sorted([*classes.rglob("*.class"), *kotlin.rglob("*.class")]), *libraries)
    with zipfile.ZipFile(work / "dex.zip") as dex, zipfile.ZipFile(apk, "a") as archive:
        require(dex.namelist() == ["classes.dex"], "unexpected DEX set")
        archive.writestr(zipfile.ZipInfo("classes.dex"), dex.read("classes.dex"))
    return apk


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--jdk", required=True, type=Path, help="JDK 21 of Android Studio")
    p.add_argument("--gradle", required=True, type=Path, help="Gradle 8.14.1 executable")
    p.add_argument("--reference", required=True, type=Path, action="append",
                   help="directory with boot classpath jars of the reference image")
    p.add_argument("--cache", type=Path, default=BASE["BUILDS"] / "sources")
    args = p.parse_args()
    os.umask(0o077)
    for tool, digest in BASE["TOOLS_LOCK"].items():
        require(sha(tool.read_bytes()) == digest, f"toolchain digest mismatch: {tool.name}")
    parent = BASE["BUILDS"]
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=parent) as tmp:
        work = Path(tmp)
        BASE["sources"](args.cache.resolve(), work, INPUTS)
        downloads(args.cache.resolve(), work)
        copies(args.reference, REFERENCE, work / "reference")
        copies([args.gradle.resolve().parents[1] / "lib"], KOTLIN, work / "kotlin")
        apk = compile_apk(work, args.jdk.resolve())
        digest = sha(apk.read_bytes())
        print(f"settings_unsigned_sha256={digest}", flush=True)
        require(digest == BASE["SETTINGS_UNSIGNED"], "settings output differs from reviewed fixture")
        dest = parent / (digest + ".apk")
        if dest.exists():
            require(sha(dest.read_bytes()) == BASE["SETTINGS_UNSIGNED"], "cached APK differs from reviewed fixture")
        else:
            os.replace(apk, dest)
        print(dest)


if __name__ == "__main__":
    main()
