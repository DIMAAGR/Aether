"""Locked public inputs only. No installer, worker, emulator or user data."""
from pathlib import Path
import hashlib
import json
import os
import re
import shutil
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / "target/compat"
SDK = Path(os.getenv("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
TOOLS = SDK / "build-tools/36.1.0"
REPO = "https://f-droid.org/repo"
KEY = "43238d512c1e5eb2d6569f4a3afbf5523418b82e0a3ed1552770abb9a9c9ccab"
ENTRY = "41e4f74ac37600cc0be9612425c01e0237d48a1950147e4b9baa2aaca45e25ea"
AOSP = "https://dl.google.com/android/repository/sys-img/android/arm64-v8a-35_r02.zip"
IMAGE = "794b4c44ed71c18399fdc20027212e2cdbb2cb9c8616daf2996983d79bccf1ff"
ARCHIVE = "1e6ae4fca6449c07278a333311f0ef29c5101d1e3e18ba48fbe9bd2dc5006926"
FOSS = """com.darkempire78.opencalculator org.fossify.notes org.fossify.clock net.gsantner.markor
org.fossify.calendar me.zhanghai.android.files org.fossify.filemanager org.fossify.gallery
org.fossify.contacts org.wikipedia de.danoeh.antennapod org.schabi.newpipe org.videolan.vlc
net.sourceforge.opencamera org.localsend.localsend_app""".split()
APPS = """ExactCalculator DeskClock Calendar Gallery2 DocumentsUI Contacts Music SoundRecorder
Settings Camera2 LatinIME Launcher3 Dialer Messaging""".split()
PARTS = [(3145728, "/system"), (909115392, ""), (1113587712, "")]


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def checked(ok, reason):
    if not ok:
        raise ValueError(reason)


def space(size):
    checked(shutil.disk_usage(CACHE).free > size + 2 * 1024**3, "disk reserve")


def fetch(url, path, size, expected):
    if path.exists():
        checked(not path.is_symlink() and digest(path) == expected, f"cache mismatch {path.name}")
        return
    space(size)
    stage = path.with_suffix(".part")
    try:
        subprocess.run(["curl", "--proto", "=https", "-fsS", "--max-filesize", str(size),
                        "--max-time", "420", "--retry", "1", "-o", stage, url], check=True, timeout=880)
        checked(stage.stat().st_size == size and digest(stage) == expected, "download hash/size")
        stage.replace(path)
    finally:
        stage.unlink(missing_ok=True)


def catalog():
    jar = CACHE / "entry.jar"
    fetch(REPO + "/entry.jar", jar, 2600, "e58e5eca88b28d266b0353a2d0c4396c561eb5f23a7892c8be1b6c97699a925b")
    verify = subprocess.check_output(["jarsigner", "-J-Duser.language=en", "-verify", "-verbose", jar],
                                     timeout=25, text=True)
    checked(re.search(r"^sm\s+\d+ .* entry.json$", verify, re.M) and "jar verified." in verify,
            "unsigned entry")
    key = subprocess.check_output(["keytool", "-J-Duser.language=en", "-printcert", "-jarfile", jar],
                                  timeout=25, text=True)
    checked(re.findall(r"SHA256: ([A-F0-9:]+)", key.replace("\r", "")) == [":".join(
        re.findall("..", KEY.upper()))], "unexpected repository signer")
    with zipfile.ZipFile(jar) as z:
        checked(z.namelist().count("entry.json") == 1, "duplicate entry")
        entry = json.loads(z.read("entry.json"))["index"]
    checked(entry["sha256"] == ENTRY and entry["name"] == "/index-v2.json", "unreviewed snapshot")
    path = CACHE / "index-v2.json"
    fetch(REPO + entry["name"], path, entry["size"], ENTRY)
    packages = json.loads(path.read_bytes())["packages"]
    return {name: packages.get(name) for name in FOSS}


def choose(package):
    checked(package, "absent from signed snapshot")
    for v in sorted(package["versions"].values(), key=lambda v: -v["manifest"]["versionCode"]):
        m = v["manifest"]
        sdk = m.get("usesSdk", {})
        if not 0 < sdk.get("minSdkVersion", 1) <= 35 <= sdk.get("maxSdkVersion", 1000):
            continue
        if m.get("nativecode") and "arm64-v8a" not in m["nativecode"]:
            continue
        if v.get("antiFeatures", {}).keys() & {"KnownVuln", "DisabledAlgorithm"}:
            continue
        if re.fullmatch(r"/[\w.\-]+\.apk", v["file"]["name"]):
            return v
    raise ValueError("no compatible candidate")


def fdroid(name, packages):
    package = packages[name]
    version = choose(package)
    item = version["file"]
    path = CACHE / (name + ".apk")
    url = REPO + item["name"]
    fetch(url, path, item["size"], item["sha256"])
    return path, dict(origin=url, license=package["metadata"].get("license"), sha256=item["sha256"],
                      cert=version["manifest"]["signer"]["sha256"], privileged=False,
                      versionCode=version["manifest"]["versionCode"])


def system():
    image = CACHE / "system.img"
    if not image.exists():
        archive = CACHE / "android.zip"
        fetch(AOSP, archive, 769099654, ARCHIVE)
        space(1622147072)
        with zipfile.ZipFile(archive) as z, z.open("arm64-v8a/system.img") as src, image.open("xb") as out:
            shutil.copyfileobj(src, out, 1024**2)
    checked(digest(image) == IMAGE, "unrecognized Android 15 image")
    return image


def aosp(name, image):
    checked(name in APPS, "outside plan")
    module = {"Launcher3": "Launcher3QuickStep", "Messaging": "messaging"}.get(name, name)
    path = CACHE / (name + ".apk")
    for offset, prefix in PARTS:
        for folder in ("app", "priv-app"):
            source = f"{prefix}/{folder}/{module}/{module}.apk"
            cmd = ["/opt/homebrew/opt/e2fsprogs/sbin/debugfs", "-R"]
            device = f"{image}?offset={offset}"
            stat = subprocess.check_output([*cmd, "stat " + source, device], text=True, timeout=10)
            if "Type: regular" not in stat:
                continue
            size = int(re.search(r"Size:\s+(\d+)", stat)[1])
            space(size)
            temp = path.with_suffix(".part")
            with temp.open("wb") as stream:
                subprocess.run([*cmd, "cat " + source, device], stdout=stream, check=True, timeout=30)
            checked(temp.stat().st_size == size, "short extraction")
            if path.exists():
                checked(digest(temp) == digest(path), "cached artifact mismatch")
                temp.unlink()
            else:
                temp.replace(path)
            return path, dict(origin=AOSP, source=source, offset=offset, sha256=digest(path),
                              privileged=folder == "priv-app", license="SDK android-sdk-license; module NOTICE pending")
    raise FileNotFoundError(f"{module} absent from pinned app and priv-app partitions")
