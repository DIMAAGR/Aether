#!/usr/bin/env python3
"""Which Flutter engines can stand in for the one an app was built with?

usage: flutter_engine_swap.py COUNTER.apk WORK_DIR --serial SERIAL [--other libflutter.so ...]

Works on copies of the flutter-counter fixture only. "same" is the engine of
the same version with one log text changed, to show that it is the one in use.
"hash" changes the snapshot hash of the app. Each --other is another engine.
The exit code is 1 if a case does not end as expected.
"""
import argparse, os, re, subprocess, sys, time, zipfile

SDK = os.environ.get("ANDROID_HOME") or os.path.expanduser("~/Library/Android/sdk")
TOOLS = f"{SDK}/build-tools/36.1.0"
PACKAGE = "org.example.fluttercounter"
ENGINE, APP = "lib/arm64-v8a/libflutter.so", "lib/arm64-v8a/libapp.so"
MAGIC, TEXT, STAND_IN = b"\xf5\xf5\xdc\xdc", b"Using the Impeller", b"Using the STAND-IN"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("apk")
    parser.add_argument("work")
    parser.add_argument("--serial", required=True)
    parser.add_argument("--other", nargs="*", default=[])
    options = parser.parse_args()
    os.makedirs(options.work)
    path = lambda name: os.path.join(options.work, name)
    run = lambda *c, check=True: subprocess.run(c, capture_output=True, text=True, check=check, timeout=180).stdout
    adb = lambda *c, check=True: run(f"{SDK}/platform-tools/adb", "-s", options.serial, *c, check=check)
    run("keytool", "-genkeypair", "-keystore", path("key.p12"), "-storetype", "PKCS12", "-storepass", "fixture", "-alias", "fixture",
        "-keyalg", "EC", "-validity", "30", "-dname", "CN=Aether disposable Flutter fixture")
    with zipfile.ZipFile(options.apk) as apk:
        engine, app = apk.read(ENGINE), apk.read(APP)
    start = app.index(MAGIC) + 20
    snapshot = app[start:start + 32]
    assert re.fullmatch(rb"[0-9a-f]{32}", snapshot) and snapshot in engine and TEXT in engine
    wrong = bytes([ord("0") if snapshot[0] != ord("0") else ord("1")]) + snapshot[1:]
    cases = [("original", {}, "Using the Impeller", True), ("same", {ENGINE: engine.replace(TEXT, STAND_IN)}, STAND_IN.decode(), True),
             ("hash", {APP: app.replace(snapshot, wrong)}, "Wrong full snapshot version", False)]
    for at, other in enumerate(options.other):
        cases.append((f"other{at}", {ENGINE: open(other, "rb").read()}, "", False))
    failures = 0
    adb("uninstall", PACKAGE, check=False)
    for name, changes, said, works in cases:
        with zipfile.ZipFile(options.apk) as old, zipfile.ZipFile(path("raw.apk"), "w") as new:
            for item in old.infolist():
                if not item.filename.startswith("META-INF/"):
                    new.writestr(item, changes.get(item.filename, old.read(item)))
        run(f"{TOOLS}/zipalign", "-f", "-P", "16", "4", path("raw.apk"), path(f"{name}.apk"))
        run(f"{TOOLS}/apksigner", "sign", "--ks", path("key.p12"), "--ks-pass", "pass:fixture", "--min-sdk-version", "24", path(f"{name}.apk"))
        adb("install", "-r", path(f"{name}.apk"))
        adb("logcat", "-c")
        adb("shell", "am", "start", "-W", "-n", f"{PACKAGE}/.MainActivity")
        time.sleep(5)
        width, height = map(int, re.search(r"(\d+)x(\d+)", adb("shell", "wm", "size")).groups())
        adb("shell", "input", "tap", str(width * 86 // 100), str(height * 9 // 10))
        time.sleep(2)
        log = adb("logcat", "-d", "-v", "brief")
        lines = [line for line in log.splitlines() if re.match(r"[EFI]/(flutter|DEBUG|libc|AndroidRuntime)\b", line)]
        reached = any("counter=1" in line for line in lines)
        good = reached == works and any(said in line for line in lines)
        failures += not good
        why = next((line for line in lines if re.search("Wrong full|Could not locate|Failed to register|Check failed|UnsatisfiedLink", line)), "")
        print(f"{'ok' if good else 'UNEXPECTED'} {name}: {'works' if reached else 'does not work'} {why[:200]}", flush=True)
        adb("shell", "am", "force-stop", PACKAGE)
    adb("uninstall", PACKAGE, check=False)
    return failures > 0


if __name__ == "__main__":
    sys.exit(main())
