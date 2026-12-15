"""Run only on a fresh disposable API 35 emulator. Never change the default HOME."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
HOME = "dev.aether.home"
APP = "dev.aether.activityprobe"
PROBE_SHA = "6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("serial")
    parser.add_argument("home", type=Path)
    parser.add_argument("probe", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    require(re.fullmatch("emulator-[0-9]+", args.serial), "expected emulator")
    require(hashlib.sha256(args.probe.read_bytes()).hexdigest() == PROBE_SHA, "different probe")
    args.out.mkdir()
    adb = ["adb", "-s", args.serial]

    def device(*cmd):
        return subprocess.check_output([*adb, *cmd], text=True, timeout=40).strip()

    def shell(*cmd):
        return device("shell", *cmd)

    def default():
        return shell("cmd package resolve-activity --brief -a android.intent.action.MAIN "
                     "-c android.intent.category.HOME").splitlines()[-1]

    def timestamp():
        return shell("date '+%m-%d %H:%M:%S.%N'")

    def events(tag, start, last):
        deadline = time.monotonic() + 6
        while True:
            result = device("logcat", "-d", "-v", "raw", "-T", start, tag + ":I", "*:S")
            lines = [x for x in result.splitlines() if not x.startswith("--------- beginning of ")]
            if last in lines:
                return lines
            require(time.monotonic() < deadline, str(lines))
            time.sleep(0.1)

    require(shell("getprop ro.build.version.sdk") == "35" and shell("getconf PAGE_SIZE") == "16384"
            and shell("getprop ro.product.cpu.abi") == "arm64-v8a"
            and shell("getprop sys.boot_completed") == "1", "expected booted reference")
    original = default()
    print("reference", shell("getprop ro.build.id"), original)
    print("system HOME", shell("cmd package resolve-activity --brief -n "
                               "android/com.android.internal.app.SystemUserHomeActivity"))
    for package in (APP, HOME):
        require(not shell("pm list packages " + package), "fixture already installed")
    for apk in (args.probe, args.home):
        require(device("install", "--no-incremental", str(apk)).endswith("Success"), "install")
    require(default() == original, "default changed")
    identity = shell("pm list packages -U " + HOME)
    print(identity)
    match = re.fullmatch(r"package:dev\.aether\.home uid:(\d+)", identity)
    require(match and int(match[1]) >= 10000, "expected own app UID")
    component = HOME + "/.HomeActivity"
    action = " -a android.intent.action.MAIN -c android.intent.category.HOME"
    require(component in shell("cmd package query-activities --brief" + action), "not a HOME candidate")
    print("HOME SHA256", hashlib.sha256(args.home.read_bytes()).hexdigest())

    for case in ("control", "minimal"):
        if case == "minimal":
            start = timestamp()
            shell("atrace --async_start -b 16384 sched am wm")
            try:
                result = shell("am start -W -n " + component + action)
                print(result, flush=True)
                lines = events("AetherHomeProbe", start, "destroy finishing=true")
                print(lines, flush=True)
            finally:
                (args.out / "trace.txt").write_text(shell("atrace --async_stop sched am wm"))
            require(lines == [f"create uid={match[1]} unlocked=true", "start", "resume",
                              "pause", "stop", "destroy finishing=true"], "unexpected HOME")
            require("Error:" not in result, "launch error")
            pid = shell("pidof " + HOME)
            require(pid.isdecimal(), "no cached process for sample")
            print(shell("ps -T -p " + pid + " -o PID,TID,RSS,NAME"))
            print(shell("dumpsys meminfo " + pid + " | grep -E 'TOTAL PSS|Views:|Activities:|EGL mtrack|GL mtrack'"))
            for query in ("dumpsys window windows", "dumpsys SurfaceFlinger --list"):
                require(HOME not in shell(query), "residual window or layer")
        start = timestamp()
        result = shell("am start -W -n " + APP + "/.ProbeActivity -a " + APP +
                       ".RUN -d aether-probe://activity/open --es probe first")
        print(case, result)
        lines = events("AetherActivityProbe", start, "destroy finishing=true")
        actual = ("\n".join(lines) + "\n").encode()
        (args.out / (case + ".txt")).write_bytes(actual)
        require(actual == (ROOT / "tests/fixtures/activity-probe/events.expected").read_bytes(),
                "different application lifecycle")
        print(case, "seven events", hashlib.sha256(actual).hexdigest())
        shell("am force-stop " + APP)
    start = timestamp()
    print(shell("am start -n " + component + " -a android.intent.action.VIEW"))
    require(events("AetherHomeProbe", start, "destroy finishing=true") ==
            ["rejected", "destroy finishing=true"], "unexpected invalid intent")
    require(default() == original, "default changed after launch")
    print("invalid intent rejected, default retained")


if __name__ == "__main__":
    main()
