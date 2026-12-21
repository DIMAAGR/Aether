"""Exercise LaunchServices reopen and Quit on the production Swift launcher.

Use a disposable command receiver in place of Android. It records the launcher's
PID, control bytes and EOF without needing accessibility or sending keystrokes.
"""
from pathlib import Path
import plistlib
import sys
import subprocess
import tempfile
import time
import uuid

mac = Path("src/platforms/macos")
close = Path(__file__).with_name("launcher_close.swift")


def run(*args):
    subprocess.run(args, check=True, timeout=45)


def wait_for(path):
    deadline = time.monotonic() + 10
    while not path.exists() or not path.stat().st_size:
        if time.monotonic() >= deadline:
            raise TimeoutError(path.name)
        time.sleep(0.05)
    return path.read_bytes()


with tempfile.TemporaryDirectory(dir=Path("target").resolve(), prefix="dock-") as temp:
    root = Path(temp)
    bundle = root / "DockCheck.app"
    contents = bundle / "Contents"
    executable = contents / "MacOS/AetherLauncher"
    executable.parent.mkdir(parents=True)
    receiver = root / "receiver"
    header = """#!/bin/sh
set -eu
cd "$(dirname "$0")"
printf '%s\\n' "$PPID" >> launches
printf '%s\\n' AETHER_FIRST_FRAME
"""
    body = """dd bs=1 of=commands 2>/dev/null
printf '%s\\n' closed > eof
"""
    window = sys.argv[1:] == ["--window"]
    if window:
        source = root / "window.swift"
        source.write_bytes((mac / "android_window.swift").read_bytes() +
                           close.with_name("dock_window.swift").read_bytes())
        run("xcrun", "swiftc", "-parse-as-library", "-D", "AETHER_WINDOW_CHECKS",
            "-D", "AETHER_HOSTED_PRESENTATION", "-import-objc-header",
            mac / "frame_reader.h", source, mac / "dock_loading.swift", "-o", root / "window")
        body = """
export AETHER_DOCK_CONTROL=1
./window -1 1 Dock 0 launcher || printf 'window failed' > failure
"""
    receiver.write_text(header + body)
    receiver.chmod(0o700)
    info = dict(CFBundlePackageType="APPL", CFBundleExecutable=executable.name,
                CFBundleIdentifier="dev.aether.dockcheck.x" + uuid.uuid4().hex,
                CFBundleName="DockCheck", CFBundleVersion="1",
                AetherPackage="dev.aether.dockcheck", AetherCLI=str(receiver))
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    run("xcrun", "swiftc", "-parse-as-library", mac / "app_launcher.swift", mac / "crash_report.swift",
        mac / "dock_loading.swift", "-o", executable)
    run("xcrun", "swiftc", close, "-o", root / "close")
    run("codesign", "--sign", "-", bundle)
    run("open", bundle)
    pid = wait_for(root / "launches").splitlines()[0].decode()
    try:
        if window:
            wait_for(root / "minimized")
        run("open", bundle)
        assert wait_for(root / ("restored" if window else "commands")) == bytes([1])
    finally:
        run(root / "close", bundle, pid)
    assert not (root / "failure").exists()
    assert wait_for(root / "eof") == (bytes([1]) if window else b"closed\n")
    assert (root / "launches").read_text().splitlines() == [pid]
    if not window:
        assert (root / "commands").read_bytes() == bytes([1])
    print("Two LaunchServices opens, one receiver, one reopen and orderly EOF")
