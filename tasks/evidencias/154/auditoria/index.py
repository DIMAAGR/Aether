import hashlib
import json
import re
import zipfile
from pathlib import Path

assert (
    hashlib.sha256(Path("index.jar").read_bytes()).hexdigest()
    == "3305124d046ece4ec8930f3be8530edda66c7990972f9271bf8b7d485a69c3a2"
)
j = json.loads(zipfile.ZipFile("index.jar").read("index-v1.json"))
apps = {a["packageName"]: a for a in j["apps"]}
rows = []
for l in (
    (Path(__file__).resolve().parents[4] / "docs/roadmap/coortes-pos-m06.md")
    .read_text()
    .splitlines()
):
    if not re.match(r"^\| \d+", l):
        continue
    _, n, title, pkg, v, abi, route, _ = l.split("|")
    rows.append(
        (
            int(n),
            title.split("[")[1].split("]")[0],
            pkg.strip(" `"),
            int(v.split("(")[-1].split(")")[0]),
            route.strip(),
        )
    )
assert len(rows) == 100
alternatives = {
    103: "org.fossify.keyboard",
    108: "org.sipdroid.sipua",
    109: "org.linphone",
    113: "org.documentfoundation.libreoffice",
    117: "org.fossify.phone",
    120: "org.ppsspp.ppsspp",
    124: "org.jitsi.meet",
    125: "org.briarproject.briar.android",
    132: "de.markusfisch.android.binaryeye",
    140: "org.woheller69.audiometry",
    145: "org.xbmc.kodi",
    151: "org.sufficientlysecure.keychain",
    156: "com.simplemobiletools.flashlight",
    161: "com.beemdevelopment.aegis",
    170: "io.github.kkoshin.muse",
    171: "io.github.benoitduffez.cupsprint",
    172: "com.kunzisoft.keepass.libre",
    173: "nodomain.freeyourgadget.gadgetbridge",
    174: "de.mw136.tonuino",
    175: "com.caniwebview.android",
    176: "moe.martini.midictrl",
    177: "com.github.olga_yakovleva.rhvoice.android",
    179: "im.nfc.nfsee",
    180: "uk.nktnet.webviewkiosk",
    181: "com.menny.android.anysoftkeyboard",
    182: "org.dmfs.tasks",
    183: "org.fedorahosted.freeotp",
    184: "com.android.gpstest.osmdroid",
    185: "com.trianguloy.urlchecker",
    186: "com.github.cvzi.screenshottile",
    187: "org.fdroid.nearby",
    188: "com.tachibana.downloader",
    189: "io.github.scovillo.playondlna",
    190: "com.byterdevs.rsswidget",
    191: "com.github.muellerma.nfcreader",
    192: "com.mendhak.gpslogger",
    193: "de.k3b.android.intentintercept",
    194: "com.eden.livewidget",
    195: "org.woheller69.gpscockpit",
    196: "org.billthefarmer.print",
    197: "org.savapage.android.print",
    198: "com.gnethomelinux.midistrum",
    199: "com.danefinlay.ttsutil",
    200: "com.vayunmathur.office",
    201: "com.vonglasow.michael.satstat",
    202: "com.nicobrailo.pianoli",
    203: "org.y20k.escapepod",
    204: "com.nic.roam",
    205: "eu.pretix.pretixprint",
    207: "net.youapps.transport",
    209: "com.github.mrrar.gps_locker",
}
for i, p in alternatives.items():
    if p not in apps or any(a[2] == p for a in rows):
        continue
    a = apps[p]
    rows.append(
        (
            i,
            a.get("name") or a.get("localized", {}).get("en-US", {}).get("name") or p,
            p,
            0,
            "",
        )
    )
result = {}
for n, title, pkg, v, route in rows:
    vs = [
        b
        for b in j["packages"][pkg]
        if (
            b["versionCode"] == v
            if v
            else b.get("minSdkVersion", 0) <= 35
            and ("arm64-v8a" in b.get("nativecode", ["arm64-v8a"]))
        )
        and b["apkName"].endswith(".apk")
    ]
    if not vs:
        print("missing", n, pkg)
        continue
    b = max(vs, key=lambda x: x["versionCode"])
    result[n] = dict(
        n=n,
        name=title,
        package=pkg,
        route=route,
        source=apps[pkg].get("sourceCode", ""),
        license=apps[pkg].get("license", ""),
        **{
            k: b.get(k)
            for k in [
                "apkName",
                "versionName",
                "versionCode",
                "size",
                "hash",
                "minSdkVersion",
                "targetSdkVersion",
                "nativecode",
                "uses-permission",
            ]
        },
    )
print(
    len(result),
    sum(x["size"] for x in result.values()) // 10**6,
    "MB",
    [(n, r["name"]) for n, r in result.items() if n > 100],
)
Path("index.json").write_text(json.dumps(result, ensure_ascii=False))
