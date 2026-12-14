"""Build the privileged r1 FusedLocation package for the hosted system profile."""
import argparse
from pathlib import Path
import runpy
import tempfile
import zipfile

SETTINGS = runpy.run_path(str(Path(__file__).with_name("settings.py")))
BASE = SETTINGS["BASE"]
run, require, sha = BASE["run"], BASE["require"], BASE["sha"]
SIGNED = "b13abf2fbe3d7c382fb08f7f4b9ee6112d152072808053b25f77c46518250808"
UNSIGNED = "1d8b29b98d18a3b9401d32bf008c82b029878e1b55ce49099abe5305889bbc7f"
PACKAGE = "com.android.location.fused"
DEST = "system/priv-app/FusedLocation/FusedLocation.apk"
LIB = "com.android.location.provider"
LIBRARIES = {
    f"system/framework/{LIB}.jar": "72127cc4f0afcc1e99453ab79f618e81cf5e80e922f1d01009d17478bc25bb1e",
    f"system/etc/permissions/{LIB}.xml": "4ec4ab50c51a27a1be9d2dbe9209f35e86a0af73716aef89ff48158c5a6e338d",
}
INPUTS = {
    "Android.bp": ("platform/frameworks/base", "packages/FusedLocation/Android.bp",
        "1d5960277f6b7b9aadec6928bb3ba799373259d6ac48a45aae81a05636382681"),
    "AndroidManifest.xml": ("platform/frameworks/base", "packages/FusedLocation/AndroidManifest.xml",
        "b1241d651f35f46a6fa1125e41df2cc99686153688d31b1a1828dbe30d122af2"),
    "FusedLocationProvider.java": ("platform/frameworks/base", "packages/FusedLocation/src/com/android/location/fused/FusedLocationProvider.java",
        "5c3da4b79b05ca920e41136879eac8ec2791fb2a1bedd5d018d9d7c2a2140c98"),
    "FusedLocationService.java": ("platform/frameworks/base", "packages/FusedLocation/src/com/android/location/fused/FusedLocationService.java",
        "384a41e7421a7fc4fca7ae1348002d0f180f80b56a4d80ff954cf7b99a8b188f"),
    "GnssOverlayLocationProvider.java": ("platform/frameworks/base", "packages/FusedLocation/src/com/android/location/gnss/GnssOverlayLocationProvider.java",
        "12f6ac279891134346be1c3197ebfd69af9b73ea4707436da302b8f93daac9a2"),
    "GnssOverlayLocationService.java": ("platform/frameworks/base", "packages/FusedLocation/src/com/android/location/gnss/GnssOverlayLocationService.java",
        "9b0f5576ceda296e4008e06d892ed3c5c343eae9f59e5a8e523b3e148df001ba"),
    "strings.xml": ("platform/frameworks/base", "packages/FusedLocation/res/values/strings.xml",
        "581169e7711f4c0bc44c9f4fa604aebb5d0b5ced4eada17e6ccdcd499d2ef311"),
}


def build(work, jdk, framework, reference):
    java = jdk / "bin/java"
    aapt = BASE["TOOLS"] / "aapt2"
    public = BASE["SDK"] / "platforms/android-35/android.jar"
    cache = BASE["BUILDS"] / "sources"
    BASE["sources"](cache / "fused", work, INPUTS)
    tools = cache / "dex2jar.zip"
    require(sha(tools.read_bytes()) == SETTINGS["DOWNLOADS"][tools.name][1], "unexpected dex2jar")
    BASE["ARTIFACTS"]["clone"](tools, work / tools.name)
    jars = {name: SETTINGS["REFERENCE"][name] for name in ("framework.jar", "framework-location.jar")}
    jars[f"{LIB}.jar"] = LIBRARIES[f"system/framework/{LIB}.jar"]
    SETTINGS["copies"]([framework, reference], jars, work / "reference")
    links = SETTINGS["link_classes"](java, work, work / "reference")
    classpath = [links / name for name in jars]
    classes = work / "classes"
    run(jdk / "bin/javac", "--release", "17", "-nowarn", "-proc:none", "-d", classes,
        "-cp", ":".join(map(str, [*classpath, public])), *sorted(work.glob("*.java")))
    run(java, "-cp", BASE["D8"], "com.android.tools.r8.D8", "--release", "--min-api", "35",
        "--lib", public, *(item for jar in classpath for item in ("--classpath", jar)), "--output", work / "dex.zip",
        *sorted(classes.rglob("*.class")))
    (work / "res/values").mkdir(parents=True)
    (work / "strings.xml").rename(work / "res/values/strings.xml")
    run(aapt, "compile", "--dir", work / "res", "-o", work / "resources.zip")
    apk = work / "unsigned.apk"
    run(aapt, "link", "-I", public, "--manifest", work / "AndroidManifest.xml",
        "--min-sdk-version", "35", "--target-sdk-version", "35", "--version-code", "35",
        "--version-name", "15", "-o", apk, work / "resources.zip")
    with zipfile.ZipFile(work / "dex.zip") as dex, zipfile.ZipFile(apk, "a") as archive:
        require(dex.namelist() == ["classes.dex"], "unexpected DEX set")
        archive.writestr(zipfile.ZipInfo("classes.dex"), dex.read("classes.dex"))
    print("unsigned", sha(apk.read_bytes()), flush=True)
    return apk


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("jdk", "framework", "reference"):
        parser.add_argument("--" + arg, type=Path, required=True)
    args = parser.parse_args()
    for tool in (BASE["TOOLS"] / "aapt2", BASE["SDK"] / "platforms/android-35/android.jar",
                  BASE["D8"], BASE["TOOLS"] / "zipalign", BASE["TOOLS"] / "lib/apksigner.jar"):
        require(sha(tool.read_bytes()) == BASE["TOOLS_LOCK"][tool], f"toolchain mismatch: {tool}")
    with tempfile.TemporaryDirectory(dir=BASE["BUILDS"]) as tmp:
        work = Path(tmp)
        store = BASE["ARTIFACTS"]["Store"]()
        for name, digest in LIBRARIES.items():
            store.put(args.reference / Path(name).name, digest)
        if store.object_path(UNSIGNED).exists():
            store.materialize(UNSIGNED, work / "unsigned.apk")
            apk = work / "unsigned.apk"
        else:
            apk = build(work, args.jdk.resolve(), args.framework.resolve(), args.reference.resolve())
            store.put(apk, UNSIGNED)
        require(sha(apk.read_bytes()) == UNSIGNED, "unexpected privileged payload")
        signed = work / "FusedLocation.apk"
        BASE["sign"](BASE["check_authority"](), "platform", apk, signed, work)
        print("signed", store.put(signed, SIGNED))


if __name__ == "__main__":
    main()
