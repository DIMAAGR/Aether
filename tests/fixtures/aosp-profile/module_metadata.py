"""Build Android 15 r1 ModuleMetadata, a product APK with no source code."""
from pathlib import Path
import runpy
import sys
import tempfile
import zipfile

PROFILE = runpy.run_path(str(Path(__file__).with_name("build.py")))
MODULE = "platform/packages/modules/ModuleMetadata"
SOONG = "platform/build/soong"
PACKAGE = "com.android.modulemetadata"
INPUTS = {
    "Android.bp": (MODULE, "Android.bp", "6cdc8785285442b5ec70e6b1d5d150bae6cd99d8cc49d0c6763b25bac206fc31"),
    "AndroidManifest.xml": (MODULE, "AndroidManifest.xml", "19d1d8b3727cd8cc416477a9e41846dc048db837240faacebef6e3a7ce500093"),
    "module_metadata.xml": (MODULE, "res/xml/module_metadata.xml", "29216ab4a4680c2539bd5c5cd7cdfb3be1351b78430132a192899949a7196ba1"),
    "strings.xml": (MODULE, "res/values/strings.xml", "df9716a4228f0b2fdc2675be00c3fa336e37f0563cb957d499205df6d0009ae7"),
    "manifest_fixer.py": (SOONG, "scripts/manifest_fixer.py", "6b66c0926fdff0e83dbd82f38d33ea1466f1efdd161fc8c86e68f687adb88923"),
    "manifest.py": (SOONG, "scripts/manifest.py", "2cb629cb1e4d7f71e5dcc75e5ac5686cd5e887b031d8fe70232c647c1a3be31b"),
}
UNSIGNED = "1f2e1985dd795ff8cc439ae1462e44782e094d35a909044c272c1eada90d6a05"
SIGNED = "e427b8accb17e86459b72d79ecbfddf287a91d0b1f60c50894c5a0aff5145187"
DEST = "product/app/ModuleMetadata/ModuleMetadata.apk"
CACHE = PROFILE["BUILDS"] / "sources/module_metadata"


def build():
    sha, require, run = (PROFILE[k] for k in ("sha", "require", "run"))
    tools = PROFILE["TOOLS"]
    platform = PROFILE["SDK"] / "platforms/android-35/android.jar"
    aapt = tools / "aapt2"
    for path in (aapt, platform, tools / "zipalign", tools / "lib/apksigner.jar"):
        require(sha(path.read_bytes()) == PROFILE["TOOLS_LOCK"][path], f"unexpected input {path}")
    store = PROFILE["ARTIFACTS"]["Store"]()
    with tempfile.TemporaryDirectory(dir=PROFILE["ROOT"] / "target") as tmp:
        work = Path(tmp)
        PROFILE["sources"](CACHE, work, INPUTS)
        for folder, source in (("values", "strings.xml"), ("xml", "module_metadata.xml")):
            dest = work / "res" / folder
            dest.mkdir(parents=True)
            (work / source).rename(dest / source)
        run(sys.executable, "-Es", work / "manifest_fixer.py", "--has-no-code", "--raise-min-sdk-version",
            "--minSdkVersion", "35", "--targetSdkVersion", "35",
            work / "AndroidManifest.xml", work / "fixed.xml")
        run(aapt, "compile", "--dir", work / "res", "-o", work / "compiled.zip")
        unsigned = work / "resources.apk"
        run(aapt, "link", "-I", platform, "--manifest", work / "fixed.xml",
            "--min-sdk-version", "35", "--target-sdk-version", "35",
            "--version-code", "35", "--version-name", "15", "-o", unsigned, work / "compiled.zip")
        require(PROFILE["output"](aapt, "dump", "packagename", unsigned).strip() == PACKAGE.encode(),
                "unexpected module metadata package")
        with zipfile.ZipFile(unsigned) as archive:
            require(sorted(archive.namelist()) == ["AndroidManifest.xml", "res/xml/module_metadata.xml",
                                                  "resources.arsc"], "unexpected product payload")
        badging = PROFILE["output"](aapt, "dump", "badging", unsigned)
        print(badging.decode())
        require(b"minSdkVersion:'35'" in badging and b"targetSdkVersion:'35'" in badging
                and b"uses-permission" not in badging and b"uses-implied-permission" not in badging,
                "unexpected SDK or permissions")
        require(sha(unsigned.read_bytes()) == UNSIGNED, "unexpected unsigned digest")
        signed = work / "ModuleMetadata.apk"
        auth = PROFILE["check_authority"](apps=True)
        PROFILE["sign"](auth, "testkey", unsigned, signed, work)
        print("signer", PROFILE["certificate"](auth, "testkey"))
        print("signed", store.put(signed, SIGNED))


if __name__ == "__main__":
    build()
