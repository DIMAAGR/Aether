"""The same scenario of each M07 app on Android and on Aether, in turns.

app_campaign.py <audit aether> <apk directory> <shared storage> <output directory> [--rounds N] [--only PACKAGE]
Each round opens every app once on the reference emulator and once on Aether,
with nothing kept from the round before. The reference uses a screen whose
area between the system bars is the window of Aether, 1080x2400. After each
session no process of Aether may be left. The result is one JSON line per
session and a sheet per app with Android above Aether.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import time

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent / "172"))
parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("apks", type=Path)
parser.add_argument("storage", type=Path)
parser.add_argument("out", type=Path)
parser.add_argument("--rounds", type=int, default=3)
parser.add_argument("--only", action="append")
parser.add_argument("--serial", default="emulator-5576")
args = parser.parse_args()
for name in ("cli", "apks", "storage", "out"):
    setattr(args, name, getattr(args, name).resolve())
STATUS, NAVIGATION = 128, 63
ADB = [str(Path.home() / "Library/Android/sdk/platform-tools/adb"), "-s", args.serial]
AAPT = Path.home() / "Library/Android/sdk/build-tools/36.1.0/aapt2"
ALL_FILES = "android.permission.MANAGE_EXTERNAL_STORAGE"
FATAL = re.compile(r"FATAL EXCEPTION|Fatal signal|JNI DETECTED ERROR|ANR in ")


def adb(*words, text=True):
    return subprocess.run([*ADB, *map(str, words)], capture_output=True, text=text, timeout=120).stdout


def android(package, script, out):
    apk = args.apks / f"{package}.apk"
    adb("uninstall", package)
    adb("shell", "rm", "-rf", "/sdcard/DCIM/*", "/sdcard/Pictures/*", "/sdcard/Download/*", "/sdcard/Documents/*")
    adb("push", f"{args.storage}/.", "/sdcard/")
    adb("shell", "content", "call", "--uri", "content://media", "--method", "scan_volume", "--arg", "external_primary")
    done = adb("install", "-g", apk)
    adb("shell", "appops", "set", package, "MANAGE_EXTERNAL_STORAGE", "allow")
    adb("shell", "cmd", "statusbar", "collapse")
    adb("logcat", "-c")
    # An app may declare several. The first is the one Aether opens too.
    launcher = next(l.strip() for l in adb("shell", "cmd", "package", "query-activities", "--brief", "-a", "android.intent.action.MAIN",
                                           "-c", "android.intent.category.LAUNCHER").splitlines() if l.strip().startswith(package + "/"))
    started = adb("shell", "am", "start", "-W", "-n", launcher)
    first = re.search(r"TotalTime: (\d+)", started)
    time.sleep(3)
    shots = []
    for line in script.read_text().splitlines():
        word, *rest = line.split()
        # A full screen takes the area of the bars too, so its bottom is lower on Android.
        BAR = STATUS
        if word == "fullscreen-tap":
            word, BAR = "tap", STATUS + NAVIGATION
        if word == "wait":
            time.sleep(int(rest[0]) / 1000 * 1.3)
        elif word == "tap":
            adb("shell", "input", "tap", rest[0], int(rest[1]) + BAR)
        elif word == "drag":
            # The script of Aether holds for the time and then moves in 0.2 s, another gesture. Without a move they are the same.
            x, y, to_x, to_y, ms = map(int, rest)
            if (x, y) != (to_x, to_y):
                raise SystemExit("a drag that moves is another gesture on Android: use press, move and release")
            adb("shell", "input", "swipe", x, y + BAR, x, y + BAR, ms)
        elif word in ("press", "move", "release"):
            point = rest or point
            adb("shell", "input", "motionevent", {"press": "DOWN", "move": "MOVE", "release": "UP"}[word], point[0], int(point[1]) + BAR)
        elif word == "type":
            adb("shell", "input", "text", "'" + rest[0] + "'")
        elif word == "key":
            adb("shell", "input", "keyevent", {"back": 4, "enter": 66}[rest[0]])
        elif word == "snapshot":
            shot = out / f"android-{rest[0]}.png"
            shot.write_bytes(adb("exec-out", "screencap", "-p", text=False))
            shots.append(shot.name)
        elif word != "close":
            raise SystemExit(f"step {word} has no Android form")
    log = adb("logcat", "-d")
    alive = bool(adb("shell", "pidof", package).strip())
    memory = re.search(r"TOTAL PSS:\s+(\d+)", adb("shell", "dumpsys", "meminfo", package))
    adb("uninstall", package)
    return dict(installed="Success" in done, first_ms=first and int(first[1]), alive=alive, pss_mib=memory and int(memory[1]) // 1024,
                fatal=[l[:200] for l in log.splitlines() if FATAL.search(l) and package in log][:4], shots=shots)


def left():
    """Processes started from this binary. A shell or a wrapper that only names it in an argument does not count."""
    listed = subprocess.run(["ps", "-axo", "command="], capture_output=True, text=True, check=True).stdout.splitlines()
    return sum(line.startswith(f"{args.cli} ") for line in listed)


def aether(package, script, out):
    own = out / "aether.script"
    own.write_text(script.read_text().replace("fullscreen-tap", "tap"))
    script = own
    asked = subprocess.run([AAPT, "dump", "permissions", args.apks / f"{package}.apk"], capture_output=True, text=True, check=True).stdout
    storage = ["--decide", "allow", ALL_FILES] if ALL_FILES in asked else []
    subprocess.run([sys.executable, here.parent / "172/app_flow.py", args.cli, args.apks / f"{package}.apk", script, out, "--hold", "120",
                    "--permission", "allow", "--launcher", "--idle", "5", "--storage", args.storage, *storage],
                   cwd=here.parents[2], stdout=(out / "aether.json").open("w"), stderr=subprocess.STDOUT)
    text = (out / "aether.json").read_text()
    for _ in range(50):
        if not left():
            break
        time.sleep(0.1)
    try:
        result = json.loads(text[text.index("{"):])
    except ValueError:
        return dict(exit=None, error=text[-300:], left=left())
    return {k: result[k] for k in ("exit", "complete", "evidence", "fatal", "error", "refused", "seconds")} | dict(left=left(), shots=result["snapshots"])


def sheet(folder, names):
    """Android above, Aether below, and the mean difference of each pair."""
    inputs, chain, differences = [], [], {}
    for index, name in enumerate(names):
        reference, own = folder / f"android-{name}.png", next(folder.glob(f"0-*-{name}.png"), None)
        if not reference.exists() or own is None:
            differences[name] = None
            continue
        crop = f"crop=1080:2400:0:{STATUS}"
        measured = subprocess.run(["ffmpeg", "-i", reference, "-i", own, "-filter_complex",
                                   f"[0]{crop},format=gray[a];[1]scale=1080:2400,format=gray[b];[a][b]blend=all_mode=difference,signalstats,metadata=print:key=lavfi.signalstats.YAVG",
                                   "-f", "null", "-"], capture_output=True, text=True).stderr
        value = re.search(r"YAVG=([\d.]+)", measured)
        differences[name] = value and round(float(value[1]), 2)
        pair = len(chain)
        inputs += ["-i", reference, "-i", own]
        chain.append(f"[{2 * pair}]{crop},scale=360:800[r{pair}];[{2 * pair + 1}]scale=360:800[o{pair}];[r{pair}][o{pair}]vstack,pad=iw+8:ih[c{pair}]")
    if chain:
        joined = "".join(f"[c{i}]" for i in range(len(chain)))
        end = f"{joined}hstack=inputs={len(chain)}[all]" if len(chain) > 1 else "[c0]null[all]"
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *inputs, "-filter_complex", ";".join(chain) + ";" + end, "-map", "[all]", folder / "sheet.png"])
    return differences


# MediaProvider makes these once in a new storage. Aether does the same, but not in one that a test copied.
for name in ("Alarms", "Audiobooks", "DCIM", "Documents", "Download", "Movies", "Music", "Notifications", "Pictures", "Podcasts", "Recordings", "Ringtones"):
    (args.storage / name).mkdir(exist_ok=True)
args.out.mkdir(parents=True, exist_ok=True)
adb("shell", "wm", "size", f"1080x{2400 + STATUS + NAVIGATION}")
# The hint of the first full screen does not exist in a window of the Mac.
adb("shell", "settings", "put", "secure", "immersive_mode_confirmations", "confirmed")
time.sleep(3)
failed = False
try:
    for turn in range(args.rounds):
        for script in sorted((here / "roteiros").glob("*.script")):
            package = script.stem
            if args.only and package not in args.only:
                continue
            folder = args.out / f"{turn}-{package}"
            folder.mkdir(exist_ok=True)
            names = [l.split()[1] for l in script.read_text().splitlines() if l.startswith("snapshot")]
            runs = {"android": android, "aether": aether}
            # The side that opens first changes each round.
            order = list(runs) if turn % 2 == 0 else list(runs)[::-1]
            found = {side: runs[side](package, script, folder) for side in order}
            own = found["aether"]
            passed = own.get("exit") == 0 and own.get("complete") and not own.get("fatal") and not own["left"] and found["android"]["alive"]
            failed |= not passed
            print(json.dumps(dict(round=turn, package=package, passed=bool(passed), difference=sheet(folder, names), **found), ensure_ascii=False), flush=True)
finally:
    adb("shell", "wm", "size", "reset")
sys.exit(failed)
