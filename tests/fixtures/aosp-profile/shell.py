#!/usr/bin/env python3
"""Compile the Android 15 Shell package from pinned source, without fixture keys."""
import argparse
import os
from pathlib import Path
import runpy
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
SETTINGS = runpy.run_path(str(HERE / "settings.py"))
BASE = SETTINGS["BASE"]
run, require, sha = BASE["run"], BASE["require"], BASE["sha"]
INPUTS = {
    "shell-source.tar.gz": BASE["SHELL_SOURCE"],
    "framework-res-src.tar.gz": BASE["SOURCES"]["framework-res-src.tar.gz"],
    # Upstream links androidx.legacy_legacy-support-v4. The sources only use the
    # FileProvider of androidx.core, and R8 drops the rest as upstream does.
    "androidx-core.aar": ("platform/prebuilts/sdk",
                          "current/androidx/m2repository/androidx/core/core/1.14.0-alpha01/core-1.14.0-alpha01.aar",
                          "bd6ffe1d2ed575639cf3b0b076a1330a68cc3ae5afc7884d57e488c825f73f62"),
}
# Dex2jar exposes twelve unused synthetic framework constructor parameters.
# AndroidX Core adds nine compile-time annotations to the retained code.
# Any other missing type fails the R8 build.
RULES = """-dontobfuscate
-dontoptimize
-dontwarn android.app.Notification$Action-IA
-dontwarn android.content.ClipData$Item-IA
-dontwarn android.content.ContentValues-IA
-dontwarn android.content.pm.ApplicationInfo-IA
-dontwarn android.content.pm.ProviderInfo-IA
-dontwarn android.content.pm.ResolveInfo-IA
-dontwarn android.content.res.Configuration-IA
-dontwarn android.content.res.Resources$Theme-IA
-dontwarn android.graphics.drawable.Icon-IA
-dontwarn android.net.Uri-IA
-dontwarn android.window.ScreenCapture$CaptureArgs-IA
-dontwarn android.window.ScreenCapture$ScreenCaptureListener-IA
-dontwarn androidx.annotation.CallSuper
-dontwarn androidx.annotation.DoNotInline
-dontwarn androidx.annotation.GuardedBy
-dontwarn androidx.annotation.NonNull
-dontwarn androidx.annotation.Nullable
-dontwarn androidx.annotation.ReplaceWith
-dontwarn androidx.annotation.RequiresApi
-dontwarn androidx.annotation.VisibleForTesting
-dontwarn androidx.annotation.XmlRes
"""


def compile_apk(work, jdk):
    java, aapt, d8 = jdk / "bin/java", BASE["TOOLS"] / "aapt2", BASE["D8"]
    public = BASE["SDK"] / "platforms/android-35/android.jar"
    source, generated = work / "shell-source", work / "generated"
    apk, rules = work / "shell.apk", work / "rules.pro"
    run(aapt, "compile", "--dir", source / "res", "-o", work / "shell.zip")
    run(aapt, "link", "-I", BASE["framework"](work), "--manifest", source / "AndroidManifest.xml",
        "--java", generated, "--proguard", rules, "--min-sdk-version", "35",
        "--target-sdk-version", "35", "--version-code", "35", "--version-name", "15",
        "--no-auto-version", "-o", apk, work / "shell.zip")
    rules.write_text(rules.read_text() + RULES)
    with zipfile.ZipFile(work / "androidx-core.aar") as archive:
        (work / "core.jar").write_bytes(archive.read("classes.jar"))
    links = SETTINGS["link_classes"](java, work, work / "reference")
    # framework.jar first: the modules' jars carry no class of it.
    jars = sorted(links.iterdir(), key=lambda jar: (jar.name != "framework.jar", jar.name))
    classes = work / "classes"
    run(jdk / "bin/javac", "--release", "17", "-nowarn", "-proc:none", "-d", classes,
        "-cp", ":".join(str(jar) for jar in [*jars, work / "core.jar", public]),
        *sorted(file for root in (source / "src", generated) for file in root.rglob("*.java")))
    run(java, "-cp", d8, "com.android.tools.r8.R8", "--release", "--min-api", "35",
        *(part for jar in [*jars, public] for part in ("--lib", jar)),
        "--pg-conf", rules, "--output", work / "dex.zip",
        *sorted(classes.rglob("*.class")), work / "core.jar")
    with zipfile.ZipFile(work / "dex.zip") as dex, zipfile.ZipFile(apk, "a") as archive:
        require("classes2.dex" not in dex.namelist(), "unexpected DEX set")
        archive.writestr(zipfile.ZipInfo("classes.dex"), dex.read("classes.dex"))
    return apk


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--jdk", required=True, type=Path, help="JDK 21 of Android Studio")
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
        SETTINGS["downloads"](args.cache.resolve(), work)
        SETTINGS["copies"](args.reference, SETTINGS["REFERENCE"], work / "reference")
        apk = compile_apk(work, args.jdk.resolve())
        digest = sha(apk.read_bytes())
        print(f"shell_unsigned_sha256={digest}", flush=True)
        require(digest == BASE["SHELL_UNSIGNED"], "shell output differs from reviewed fixture")
        dest = parent / (digest + ".apk")
        if dest.exists():
            require(sha(dest.read_bytes()) == BASE["SHELL_UNSIGNED"], "cached APK differs from reviewed fixture")
        else:
            os.replace(apk, dest)
        print(dest)


if __name__ == "__main__":
    main()
