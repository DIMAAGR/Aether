"""Reproduce the r1 resource APK without requiring the reference device or Google APK."""
from pathlib import Path
import runpy
import tempfile

PROFILE = runpy.run_path(str(Path(__file__).with_name("build.py")))
REPO = "platform/packages/modules/Connectivity"
BASE = "service/ServiceConnectivityResources/"
INPUTS = {
    "AndroidManifest.xml": (REPO, BASE + "AndroidManifest.xml",
                             "164e981a393f913688e3c898717b904ccd5cc9144439ceefacfee2ba276e367f"),
    "res.tar.gz": (REPO, BASE + "res", "fc3d1e76b69f783646a974e47fc89a07af91690241d85c195b19ec4f4e959fe8"),
}
UNSIGNED = "254c5a5d8b7d4e526e60538b25605114bf6bcbbaaeecf3180f9f08683b892818"
PACKAGE = "com.android.connectivity.resources"
CACHE = PROFILE["BUILDS"] / "sources/connectivity"


def build():
    sha, require, run = (PROFILE[k] for k in ("sha", "require", "run"))
    aapt = PROFILE["TOOLS"] / "aapt2"
    platform = PROFILE["SDK"] / "platforms/android-35/android.jar"
    for path in (aapt, platform):
        require(sha(path.read_bytes()) == PROFILE["TOOLS_LOCK"][path], f"unexpected input {path}")
    store = PROFILE["ARTIFACTS"]["Store"]()
    apk = store.object_path(UNSIGNED)
    if not apk.exists():
        with tempfile.TemporaryDirectory(dir=PROFILE["ROOT"] / "target") as tmp:
            work = Path(tmp)
            # r1 shares carrier settings through exactly these five relative links.
            links = {f"values-mcc{mcc}-mnc{mnc}/config.xml": "../values-mcc310-mnc004/config.xml"
                     for mcc, mnc in ((310, 590), (310, 599), (311, 270), (311, 280), (311, 480))}
            PROFILE["sources"](CACHE, work, INPUTS, resource_links=links)
            run(aapt, "compile", "--dir", work / "res", "-o", work / "compiled.zip")
            run(aapt, "link", "-I", platform, "--manifest", work / "AndroidManifest.xml",
                "--min-sdk-version", "30", "--target-sdk-version", "35",
                "--no-resource-deduping", "--no-resource-removal", "-o", work / "resources.apk",
                work / "compiled.zip")
            store.put(work / "resources.apk", UNSIGNED)
    require(sha(apk.read_bytes()) == UNSIGNED, "resource APK digest mismatch")
    return apk


if __name__ == "__main__":
    print(build())
