#!/usr/bin/env python3
"""Runs the Graphics Lab on an Android device and keeps one line of JSON per case.

usage: graphics_lab.py OUT.jsonl --serial SERIAL [--apk APK] [--suite smoke|scale|all] [--cases a,b] [--cold]
       graphics_lab.py OUT.jsonl --aether BINARY --home HOME --engine legacy|zephyr [--suite ...] [--cases a,b]
       graphics_lab.py --report A.jsonl [B.jsonl]

In Aether the lab must be installed in HOME, and BINARY must have counter-audit.
HOME is never the personal one: the graphics engine of that profile is changed.

All cases run in one process of the app. The exit code is 1 if any case fails,
is missing, or if the app died. Cases that the app could not check, or that it
does not support, are counted apart and are never a pass.
"""
import argparse, json, os, re, subprocess, sys, tempfile, time, uuid

SDK = os.environ.get("ANDROID_HOME") or os.path.expanduser("~/Library/Android/sdk")
PACKAGE = "org.example.graphicslab"
SHARED = ["clear", "lines", "rects", "circles", "alpha", "gradient", "images", "transform", "damage", "still"]
CANVAS = [*SHARED, "text", "clip"]
GLES = ["gles", "glesbatch", "glesunder", "texture"]
# Drawn wrong on purpose: each one must fail, or the check does not work.
WRONG = ["badcolor", "badflip"]


def suite(name):
    if name == "smoke":
        return [f"canvas.{s}.10:30" for s in CANVAS] + [f"{b}.{s}.10:30" for b in GLES for s in SHARED] \
            + [f"{b}.{s}.1:5" for b in ("canvas", *GLES) for s in WRONG] + ["vulkan.clear.1"]
    growing = [(1, 120), (10, 120), (100, 120), (1000, 120), (10000, 30)]
    scale = [f"{b}.{s}.{n}:{f}" for s in ("lines", "rects", "circles", "images", "transform") for b in ("canvas", *GLES) for n, f in growing]
    scale += [f"{b}.{s}.{n}:120" for s in ("alpha", "gradient") for b in ("canvas", *GLES) for n in (1, 8, 64)]
    scale += [f"canvas.{s}.{n}:120" for s in ("text", "clip") for n in (1, 10, 100, 1000)]
    return scale if name == "scale" else suite("smoke") + scale


def run(options):
    adb = [f"{SDK}/platform-tools/adb", "-s", options.serial]

    def said(*command, check=True):
        return subprocess.run([*adb, *command], capture_output=True, text=True, check=check, timeout=120).stdout

    cases = options.cases.split(",") if options.cases else suite(options.suite)
    if not all(re.fullmatch(r"[a-z]+\.[a-z]+\.\d+(:\d+)?", case) for case in cases):
        sys.exit("a case is BACKEND.SCENE.LOAD[:FRAMES]")
    if options.apk:
        done = subprocess.run([*adb, "install", "-r", options.apk], capture_output=True, text=True, timeout=120)
        # Each build of the lab has a key of its own.
        if "UPDATE_INCOMPATIBLE" in done.stdout + done.stderr:
            said("uninstall", PACKAGE)
            said("install", options.apk)
        elif done.returncode:
            sys.exit(done.stderr)
    session = "s" + uuid.uuid4().hex[:12]
    said("shell", "am", "force-stop", PACKAGE)
    said("logcat", "-c")
    said("shell", "am", "start", "-W", "-n", f"{PACKAGE}/.LabActivity", "--es", "session", session,
         "--es", "cases", ",".join(cases), "--ez", "cold", str(options.cold).lower())
    kept = f"/sdcard/Android/data/{PACKAGE}/files/{session}.jsonl"
    seen, quiet = -1, time.monotonic()
    while True:
        rows = [json.loads(line) for line in said("shell", "cat", kept, check=False).splitlines() if line.startswith("{")]
        if rows and rows[-1].get("done"):
            break
        if len(rows) != seen:
            seen, quiet = len(rows), time.monotonic()
        if time.monotonic() - quiet > options.patience or not said("shell", "pidof", PACKAGE, check=False).strip():
            break
        time.sleep(1)
    with open(options.out, "x") as out:
        out.writelines(json.dumps(row) + "\n" for row in rows)
    results = [row for row in rows if "id" in row]
    missing = [case for case in cases[len(results):]]
    # A result does not count if the app or its drawing thread broke on the way.
    log = said("logcat", "-d", check=False)
    broken = [line for line in log.splitlines() if PACKAGE in line and ("FATAL EXCEPTION" in line or "Fatal signal" in line or "ANR in" in line)]
    if missing:
        said("shell", "am", "force-stop", PACKAGE, check=False)
    for case in missing:
        print("missing", case)
    for line in broken:
        print("broken", line)
    return report([options.out]) or bool(missing) or bool(broken)


def run_aether(options):
    home, binary = os.path.realpath(options.home), os.path.abspath(options.aether)
    if home == os.path.realpath(os.path.expanduser("~")):
        sys.exit("refused: this is the personal profile")
    cases = options.cases.split(",") if options.cases else suite(options.suite)
    session = "s" + uuid.uuid4().hex[:12]
    folder = f"{home}/Library/Application Support/Aether/Storage/0/Android/data/{PACKAGE}/files"
    os.makedirs(folder, exist_ok=True)
    env = {**os.environ, "HOME": home, "AETHER_SCRIPT_ASIDE": "1"}
    subprocess.run([binary, "display", "graphics", options.engine], env=env, check=True, capture_output=True, timeout=60)
    with open(f"{folder}/request.txt", "x") as request:
        request.write(f"{session}\n{','.join(cases)}\n")
    kept, rows, seen = f"{folder}/{session}.jsonl", [], -1
    with tempfile.TemporaryDirectory() as work:
        env["AETHER_APP_SCRIPT"] = f"{work}/wait.script"
        with open(env["AETHER_APP_SCRIPT"], "w") as script:
            script.write("wait 9000\n" * 100 + "close\n")
        with open(f"{work}/log", "w+") as log:
            app = subprocess.Popen([binary, "run", PACKAGE, "--regime", "quickcore", "--hold", "300", "-l"], env=env, stdout=log, stderr=log)
            quiet = time.monotonic()
            while app.poll() is None and time.monotonic() - quiet < options.patience:
                if os.path.exists(kept):
                    rows = [json.loads(line) for line in open(kept) if line.startswith("{") and line.endswith("\n")]
                if rows and rows[-1].get("done"):
                    break
                if len(rows) != seen:
                    seen, quiet = len(rows), time.monotonic()
                time.sleep(0.5)
            died = app.poll() is not None
            subprocess.run([binary, "stop", PACKAGE], env=env, capture_output=True, timeout=60)
            try:
                app.wait(30)
            except subprocess.TimeoutExpired:
                app.terminate()
                app.wait(30)
            log.seek(0)
            text = log.read()
    if os.path.exists(f"{folder}/request.txt"):
        os.remove(f"{folder}/request.txt")
    print(text)
    with open(options.out, "x") as out:
        out.writelines(json.dumps(row) + "\n" for row in rows)
    results = [row for row in rows if "id" in row]
    missing = cases[len(results):]
    broken = re.findall(r".*(?:FATAL EXCEPTION|Fatal signal|SIGABRT|JNI DETECTED).*", text)
    for case in missing:
        print("missing", case)
    for line in broken:
        print("broken", line)
    if died:
        print("the app closed before the end")
    return report([options.out]) or bool(missing) or bool(broken) or died


def report(paths):
    sets = [{row["id"]: row for row in map(json.loads, open(path)) if "id" in row} for path in paths]
    count = {}
    for row in sets[0].values():
        if row.get("scene") in WRONG:
            row["status"] = "pass" if row["status"] == "fail" and " expected " in (row.get("failure") or "") else "fail"
            row["failure"] = "a wrong picture was accepted"
        count[row["status"]] = count.get(row["status"], 0) + 1
        if row.get("cut"):
            print("cut", row["id"], row["frames"], "frames")
        if row["status"] in ("fail", "unverified"):
            print(row["status"], row["id"], row.get("failure"))
    number = lambda row, name, at: f"{row[name][at]:.2f}" if row and row.get(name) else "-"
    print("| Case | " + " | ".join("App p50 / p99 | Swap p50 / p99 | Interval p50 / p99" for _ in sets) + " |")
    print("| --- |" + " ---: | ---: | ---: |" * len(sets))
    for case in sets[0]:
        rows = [s.get(case) for s in sets]
        print(f"| {case} | " + " | ".join(f"{number(r, n, 0)} / {number(r, n, 2)}" for r in rows for n in ("app_ms", "swap_ms", "interval_ms")) + " |")
    print(count)
    return count.get("fail", 0) > 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out", nargs="?")
    parser.add_argument("--serial")
    parser.add_argument("--apk")
    parser.add_argument("--suite", choices=("smoke", "scale", "all"), default="smoke")
    parser.add_argument("--cases")
    parser.add_argument("--cold", action="store_true", help="a new graphics context for each case")
    parser.add_argument("--patience", type=float, default=60, help="seconds without a new result")
    parser.add_argument("--aether", help="the runtime, in place of a device")
    parser.add_argument("--home")
    parser.add_argument("--engine", choices=("legacy", "zephyr"))
    parser.add_argument("--report", nargs="+")
    options = parser.parse_args()
    if options.report:
        return report(options.report)
    if options.aether:
        if not (options.out and options.home and options.engine) or options.cold:
            parser.error("--aether needs OUT, --home and --engine, and has no --cold")
        return run_aether(options)
    if not options.out or not options.serial:
        parser.error("OUT and --serial are needed")
    return run(options)


if __name__ == "__main__":
    sys.exit(main())
