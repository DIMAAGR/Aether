#!/usr/bin/env python3
"""Runs graphics_bench over a matrix, Legacy and Zephyr in ABBA order.

usage: graphics_bench.py OUT.jsonl [--rounds N] [--only PREFIX] [--smoke]
       graphics_bench.py --report OUT.jsonl

It opens no window, but it loads the GPU. Do not run it while someone uses the Mac.
"""
import argparse, json, os, statistics, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "../../.."))
SDK = os.environ.get("ANDROID_HOME") or os.path.expanduser("~/Library/Android/sdk")
PHONE, TABLET, LARGEST = (1080, 2400), (2560, 1600), (4096, 4096)
# What each group asks: case, size, frames, frames per second (0 is no limit).
MATRIX = [
    # The bare cost of a frame, by size, paced as an app and at full speed.
    *[("clear", size, 300, pace) for size in ((360, 800), PHONE, TABLET, LARGEST) for pace in (60, 0)],
    # Commands: batching and state.
    *[(f"calls{n}", PHONE, 200, 60) for n in (10, 100, 1000)], ("calls5000", PHONE, 100, 0), ("calls20000", PHONE, 40, 0),
    # Questions, answered by the driver or by the provider.
    ("gets100", PHONE, 200, 60), ("gets2000", PHONE, 60, 0), ("errors100", PHONE, 200, 60), ("errors2000", PHONE, 60, 0),
    # Filling: when the GPU is the limit.
    *[(f"layers{n}", PHONE, 200, 60) for n in (4, 16)], ("layers64", PHONE, 100, 0), ("layers64", LARGEST, 40, 0),
    # Pictures that go from the app to the GPU.
    *[(f"upload{n}", PHONE, 200, 60) for n in (256, 1024)], ("upload2048", PHONE, 100, 0), ("upload4096", PHONE, 40, 0),
    # Programs built in the middle of an animation.
    ("programs1", PHONE, 60, 60), ("programs8", PHONE, 30, 0),
]


def said(*command):
    return subprocess.run(command, capture_output=True, text=True).stdout.strip()


def report(path):
    groups = {}
    failed = 0
    for line in open(path):
        row = json.loads(line)
        if "error" in row:
            failed += 1
            continue
        key = (row["case"], row["width"], row["height"], row["pace"])
        groups.setdefault(key, {}).setdefault(row["engine"], []).append(row)
    middle = lambda rows, name, at=None: statistics.median(r[name] if at is None else r[name][at] for r in rows)
    print("| Case | Size | Pace | n | Frame p50 L / Z (ms) | Frame p99 L / Z (ms) | Swap p50 L / Z (ms) | Provider CPU L / Z (ms) | Peak L / Z (MB) |")
    print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
    for (case, width, height, pace), engines in groups.items():
        if len(engines) < 2:
            continue
        pair = [engines["legacy"], engines["zephyr"]]
        cells = [
            " / ".join(f"{middle(rows, name, at):.{digits}f}" for rows in pair)
            for name, at, digits in (("total_ms", 0, 2), ("total_ms", 2, 2), ("swap_ms", 0, 2), ("provider_cpu_ms", None, 2), ("provider_peak_mb", None, 0))
        ]
        print(f"| {case} | {width}×{height} | {pace or 'max'} | {min(map(len, pair))} | " + " | ".join(cells) + " |")
    print(f"\nfailed runs: {failed}")
    return failed


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("path")
    parser.add_argument("--rounds", type=int, default=3, help="each one runs Legacy, Zephyr, Zephyr, Legacy")
    parser.add_argument("--only", default="")
    parser.add_argument("--smoke", action="store_true", help="a few small frames of every case, for the tool itself")
    parser.add_argument("--report", action="store_true")
    options = parser.parse_args()
    if options.report:
        return report(options.path) and 1
    provider, libraries = f"{ROOT}/essentials/graphics/angle_display", f"{SDK}/emulator/lib64/gles_angle"
    with tempfile.TemporaryDirectory() as work, open(options.path, "x") as out:
        binary = work + "/graphics_bench"
        subprocess.run(["sh", HERE + "/angle_display.sh", "bench", binary], check=True)
        cases = [m for m in MATRIX if m[0].startswith(options.only)]
        if options.smoke:
            cases = [(case, (64, 64), 5, 60) for case in dict.fromkeys(m[0] for m in cases)]
        for turn in range(1 if options.smoke else options.rounds):
            for case, (width, height), frames, pace in cases:
                for engine in ("legacy", "zephyr") if options.smoke else ("legacy", "zephyr", "zephyr", "legacy"):
                    command = [binary, provider, libraries, engine, case, *map(str, (width, height, frames, pace))]
                    state = {
                        "turn": turn,
                        "pressure": said("sysctl", "-n", "kern.memorystatus_vm_pressure_level"),
                        "load": said("sysctl", "-n", "vm.loadavg").split()[1],
                        "battery": "Battery" in said("pmset", "-g", "batt").split("\n")[0],
                    }
                    ran = subprocess.run(command, capture_output=True, text=True)
                    if ran.returncode:
                        row = {"error": ran.returncode, "engine": engine, "case": case, "width": width, "height": height,
                               "pace": pace, "says": ran.stderr[-400:]}
                    else:
                        row = json.loads(ran.stdout)
                    out.write(json.dumps(row | state) + "\n")
                    out.flush()
    return report(options.path) and 1


if __name__ == "__main__":
    sys.exit(main())
