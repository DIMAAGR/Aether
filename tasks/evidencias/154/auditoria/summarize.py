"""Run in a disposable work directory after scan.sh. Never loads guest code."""

import gzip
import hashlib
import json
import os
import re
import struct
import subprocess
import sys
import zipfile
from collections import defaultdict
from pathlib import Path as P

root = P(__file__).resolve().parent
out = P("proof")
out.mkdir(exist_ok=True)
db = json.loads(P("index.json").read_text())


def sha(f):
    with open(f, "rb") as h:
        return hashlib.file_digest(h, "sha256").hexdigest()


def native(b):
    if b[:6] != b"\x7fELF\x02\x01" or struct.unpack_from("<H", b, 18)[0] != 183:
        return {"status": "não ELF64 AArch64"}
    off = struct.unpack_from("<Q", b, 32)[0]
    width, num = struct.unpack_from("<HH", b, 54)
    loads = []
    dyn = []
    needed = []
    names = None
    for i in range(num):
        typ, _flags, pos, va, _pa, size, _mem, align = struct.unpack_from(
            "<IIQQQQQQ", b, off + i * width
        )
        if typ == 1:
            loads.append((pos, va, size, align))
        if typ == 2:
            dyn.append((pos, size))
    for pos, size in dyn:
        for i in range(pos, pos + size, 16):
            t, v = struct.unpack_from("<QQ", b, i)
            if t == 0:
                break
            if t == 1:
                needed.append(v)
            if t == 5:
                names = next(
                    (o + v - a for o, a, s, _ in loads if a <= v < a + s), None
                )
    if needed and names is None:
        raise ValueError("no strtab")
    return {
        "load16k": bool(loads)
        and all(k >= 16384 and (o - a) % 16384 == 0 for o, a, s, k in loads),
        "needed": sorted(
            {
                b[names + i : names + i + 300].split(b"\0")[0].decode("utf8", "replace")
                for i in needed
            }
        ),
    }


def compact(m):
    c, n = m.split(";->", 1)
    return c[1:].replace("/", ".") + "." + n.split("(")[0]


def edges():
    by = defaultdict(set)
    proxies = set()
    for jar in sorted(P().glob("*.jar.calls")):
        for l in jar.open():
            if l.startswith("!"):
                proxies.add(l[1:].strip())
            elif not l.startswith("#"):
                src, dst = l.strip().split(" ", 1)
                by[dst].add(src)
    paths = {p: {p: [p]} for p in sorted(proxies)}
    frontier = list(proxies)
    for hop in range(3):
        nexts = set()
        for t in sorted(frontier):
            for s in sorted(by[t]):
                if s in proxies:
                    continue
                for p, chain in list(paths[t].items()):
                    if len(chain) > hop + 1 or p in paths.setdefault(s, {}):
                        continue
                    paths[s][p] = [s] + chain
                    nexts.add(s)
        frontier = nexts
    return paths


libs = {
    "Support Library": "android/support/",
    "Arc": "arc/",
    "Kotlin": "kotlin/",
    "Coroutines": "kotlinx/coroutines/",
    "AndroidX": "androidx/",
    "AppCompat": "androidx/appcompat/",
    "Compose": "androidx/compose/",
    "Material Components": "com/google/android/material/",
    "Material 3": "androidx/compose/material3/",
    "Room": "androidx/room/",
    "WorkManager": "androidx/work/",
    "Navigation": "androidx/navigation/",
    "DataStore": "androidx/datastore/",
    "CameraX": "androidx/camera/",
    "Media3": "androidx/media3/",
    "ExoPlayer": "com/google/android/exoplayer2/",
    "Flutter": "io/flutter/",
    "React Native": "com/facebook/react/",
    "Hermes": "com/facebook/hermes/",
    "Qt": "org/qtproject/",
    "SDL": "org/libsdl/",
    "libGDX": "com/badlogic/gdx/",
    "Godot": "org/godotengine/",
    "Unity": "com/unity3d/",
    "GeckoView": "org/mozilla/geckoview/",
    "Chromium": "org/chromium/",
    "WebKit AndroidX": "androidx/webkit/",
    "OkHttp": "okhttp3/",
    "Retrofit": "retrofit2/",
    "Ktor": "io/ktor/",
    "Volley": "com/android/volley/",
    "Glide": "com/bumptech/glide/",
    "Coil": "coil/|coil3/",
    "Picasso": "com/squareup/picasso/",
    "Fresco": "com/facebook/drawee/",
    "RxJava": "io/reactivex/",
    "Dagger": "dagger/",
    "Hilt": "dagger/hilt/",
    "Koin": "org/koin/",
    "Gson": "com/google/gson/",
    "Moshi": "com/squareup/moshi/",
    "ZXing": "com/google/zxing/",
    "SQLCipher": "net/sqlcipher/|net/zetetic/",
    "OpenCV": "org/opencv/",
    "Mapsforge": "org/mapsforge/",
    "osmdroid": "org/osmdroid/",
    "MapLibre": "org/maplibre/",
    "Mapbox": "com/mapbox/",
    "VLC": "org/videolan/libvlc/",
    "MuPDF": "com/artifex/mupdf/",
    "PDFium": "com/shockwave/pdfium/|io/legere/pdfium/",
    "Jitsi": "org/jitsi/",
    "WebRTC": "org/webrtc/",
    "Bouncy Castle": "org/bouncycastle/",
    "Tomcat": "org/apache/catalina/",
    "Fossify Commons": "org/fossify/commons/",
    "Simple Commons": "com/simplemobiletools/commons/",
    "Matrix SDK": "org/matrix/android/sdk/",
    "JavaMail": "javax/mail/|jakarta/mail/",
    "Lottie": "com/airbnb/lottie/",
    "NewPipeExtractor": "org/schabi/newpipe/extractor/",
    "GMS namespace": "com/google/android/gms/",
    "Firebase namespace": "com/google/firebase/",
    "Apache HTTP": "org/apache/http/",
    "Markwon": "io/noties/markwon/",
    "Zip4j": "net/lingala/zip4j/",
    "AndroidX Browser": "androidx/browser/",
    "AndroidX Biometric": "androidx/biometric/",
    "AndroidX Lifecycle": "androidx/lifecycle/",
    "AndroidX Fragment": "androidx/fragment/",
    "ConstraintLayout": "androidx/constraintlayout/",
    "AndroidX RecyclerView": "androidx/recyclerview/",
}


def audit(i):
    apk = P(i + ".apk")
    meta = db[i]
    assert sha(apk) == meta["hash"]
    aapt = P(os.environ["SDK"]) / "build-tools/35.0.0/aapt"
    xml = subprocess.check_output(
        [aapt, "dump", "xmltree", apk, "AndroidManifest.xml"], stderr=subprocess.DEVNULL
    ).decode("utf8", "replace")
    assert 'package="' + meta["package"] + '"' in xml
    v = re.search(r"android:versionCode\(.*?\)=\(type 0x\w+\)(0x\w+)", xml)
    assert v and int(v[1], 16) == meta["versionCode"], (i, v)
    manifest = sorted(
        set(
            re.findall(
                r'android:name\(.*?\)="(android\.(?:intent|hardware|permission|service|software|appwidget|net|view|telecom|accessibilityservice|printservice|media)\.[\w.]+)"',
                xml,
            )
        )
    )
    calls = P(i + ".apk.calls").read_text()
    assert "@L" in calls or "#0" in calls
    methods = sorted({l[1:] for l in calls.splitlines() if l.startswith("@")})
    frameworks = {
        name: matches[1][1:-1].replace("/", ".")
        for name, items in libs.items()
        if (matches := re.search("^(L(?:" + items + ")[^;\n]+;)", calls, re.MULTILINE))
    }
    native_libs = {
        "Support Library": "android/support/",
        "Arc": "arc/",
    }
    arm = {}
    assets = []
    with zipfile.ZipFile(apk) as z:
        for e in z.infolist():
            if re.match("^lib/[^/]+/[^/]+[.]so$", e.filename):
                _, abi, soname = e.filename.split("/")
                native_libs.setdefault(abi, []).append(soname)
                if abi == "arm64-v8a":
                    if e.file_size > 256 * 1024**2:
                        raise ValueError("large ELF")
                    arm[soname] = native(z.read(e))
            elif e.filename.startswith("assets/") and (
                e.filename.endswith(
                    (".so", ".wasm", ".bundle", ".dex", ".lua", ".jsbundle")
                )
                or "flutter_assets/AssetManifest." in e.filename
            ):
                assets.append(e.filename)
    links = {m: list(platform[m].values()) for m in methods if m in platform}
    result = {
        "meta": meta,
        "manifest": manifest,
        "frameworks": frameworks,
        "native": native_libs,
        "elf": arm,
        "assets": assets,
        "dex": int(calls.strip().split("#")[-1]),
        "methods": methods,
        "links": links,
    }
    with gzip.GzipFile(out / (i + ".json.gz"), "wb", mtime=0) as file:
        file.write(json.dumps(result, ensure_ascii=False, sort_keys=True).encode())
    print(i, len(methods), len(links), len(arm), flush=True)


if __name__ == "__main__":
    platform = edges()
    for n in sys.argv[1:] or db:
        if not P(n + ".apk.calls").exists():
            continue
        audit(n)
