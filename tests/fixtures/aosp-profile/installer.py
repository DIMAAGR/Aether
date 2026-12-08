#!/usr/bin/env python3
"""Compile the reviewed privileged installer from Android 15 source without fixture keys."""
import argparse
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import tempfile
from xml.dom import minidom

HERE = Path(__file__).resolve().parent
BASE = runpy.run_path(str(HERE / "build.py"))
SDK = BASE["SDK"]
INPUTS = {
    "installer-source.tar.gz": BASE["INSTALLER_SOURCE"],
    "aconfig": ("platform/prebuilts/build-tools", "darwin-x86/bin/aconfig", "1d6b834f86351b17c8205a6b2d46212f8398ccf9d392be4f63ff240c027bfcfc"),
    "system-sdk.jar": ("platform/prebuilts/sdk", "35/system/android.jar", "ec648d55442d0a4b465c129ce124200a6ca7ce25351beacb96047739114058e4"),
    "pm.aconfig": ("platform/frameworks/base", "core/java/android/content/pm/flags.aconfig", "552f2224027fbb78c1d232359c6f257490f075b506569e572e8ee5c6d55b9060"),
    "os.aconfig": ("platform/frameworks/base", "core/java/android/os/flags.aconfig", "99b38a05e488b0bdd2e2019b454639636b86cc608a144884992f5bed6c6ade91"),
    "multiuser.aconfig": ("platform/frameworks/base", "core/java/android/content/pm/multiuser.aconfig", "923bb50c0f5d361ee3709e6e762feb38863aed4e7c2d51df4ceee0ae6d8000b8"),
    "UnsupportedAppUsage.java": ("tools/platform-compat", "java/android/compat/annotation/UnsupportedAppUsage.java", "80e83654d128662e4f93f2ad003d033fd4ff9bd13ef3bb805a28f1f898f8ecda"),
}
for annotation, digest in {
    "AconfigFlagAccessor": "b009aa23bf110cce79a14382ba8ab61f1ce7a1904afc1a91a150cfc06a8c4210",
    "AssumeTrueForR8": "5bf12b3a165dc1e50135d061b1b85531624ad4c5ef11afd83b1e22809fa01721",
    "AssumeFalseForR8": "f668daf547e2d4f2fb8d37f6500ce9bd840b9b365578eecdb06ec1586e4a719c",
}.items():
    filename = annotation + ".java"
    INPUTS[filename] = ("platform/frameworks/libs/modules-utils",
                        "java/com/android/aconfig/annotations/" + filename, digest)
for name in ("ap3a-flags.tar.gz", "root-flags.tar.gz"):
    INPUTS[name] = BASE["SOURCES"][name]


def select_resources(src, dest):
    # AGP merges product variants before aapt2. Select the upstream default
    # for this phone product, retaining locales, format specifiers and markup.
    shutil.copytree(src, dest)
    for path in dest.glob("values*/*.xml"):
        contents = path.read_bytes()
        if b"product=" not in contents:
            continue
        doc = minidom.parseString(contents)
        for entry in list(doc.documentElement.childNodes):
            if entry.nodeType == entry.ELEMENT_NODE and entry.hasAttribute("product"):
                if entry.getAttribute("product") == "default":
                    entry.removeAttribute("product")
                else:
                    doc.documentElement.removeChild(entry)
        path.write_bytes(doc.toxml(encoding="utf-8"))


def generate_flags(work, out):
    tool = work / "aconfig"
    tool.chmod(0o700)
    for name, package in (("pm", "android.content.pm"), ("os", "android.os"),
                          ("multiuser", "android.multiuser")):
        declarations = work / (name + ".aconfig")
        declared = set(re.findall(r'name:\s*"([^"]+)"', declarations.read_text()))
        cache = work / (name + ".pb")
        command = [tool, "create-cache", "--container", "system", "--package", package,
                   "--declarations", declarations, "--cache", cache]
        for release in ("root-flags", "ap3a-flags"):
            for entry in sorted((work / release).rglob("*.textproto")):
                data = entry.read_text()
                if f'package: "{package}"' in data and re.search(r'name:\s*"([^"]+)"', data)[1] in declared:
                    command.extend(["--values", entry])
        BASE["run"](*command)
        BASE["run"](tool, "create-java-lib", "--cache", cache, "--mode", "production", "--out", out)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--gradle", required=True, type=Path, help="Gradle 8.14.1 executable")
    p.add_argument("--jdk", required=True, type=Path, help="JDK 21 for the Android Gradle plugin")
    p.add_argument("--gradle-home", type=Path, default=BASE["BUILDS"] / "gradle-home")
    p.add_argument("--cache", type=Path, default=BASE["BUILDS"] / "sources")
    args = p.parse_args()
    parent = BASE["BUILDS"]
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=parent) as tmp:
        work = Path(tmp)
        BASE["sources"](args.cache.resolve(), work, INPUTS)
        layout = work / "installer-work"
        layout.mkdir()
        (work / "installer-source").rename(work / "installer-src")
        select_resources(work / "installer-src/res", layout / "installer-res")
        generate_flags(work, layout / "flags")
        annotations = layout / "annotations"
        annotations.mkdir()
        for name in INPUTS:
            if name.endswith(".java"):
                shutil.copyfile(work / name, annotations / name)
        # The app needs the official system SDK surface. Keep the installed public SDK intact.
        sdk = layout / "sdk"
        platform = sdk / "platforms/android-35"
        platform.mkdir(parents=True)
        for name in ("build-tools", "platform-tools", "licenses"):
            (sdk / name).symlink_to(SDK / name)
        for entry in (SDK / "platforms/android-35").iterdir():
            (platform / entry.name).symlink_to(work / "system-sdk.jar" if entry.name == "android.jar" else entry)
        project = layout / "gradle"
        shutil.copytree(HERE / "installer", project)
        env = dict(os.environ, JAVA_HOME=str(args.jdk.resolve()), ANDROID_HOME=str(sdk),
                   ANDROID_SDK_ROOT=str(sdk), GRADLE_USER_HOME=str(args.gradle_home.resolve()))
        command = [args.gradle.resolve(), "--console=plain", "--no-daemon"]
        subprocess.run([*command, "--dependency-verification", "strict", "packageRelease"], cwd=project,
                       env=env, check=True)
        apk, = (project / "build/outputs/apk/release").glob("*-unsigned.apk")
        digest = BASE["sha"](apk.read_bytes())
        print(f"installer_unsigned_sha256={digest}", flush=True)
        BASE["require"](digest == BASE["INSTALLER_UNSIGNED"], "installer output differs from reviewed fixture")
        dest = parent / (digest + ".apk")
        os.replace(apk, dest)
        print(dest)


if __name__ == "__main__":
    main()
