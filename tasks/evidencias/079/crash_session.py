"""A real guest crash seen through the production launcher.

crash_session.py <aether> <apk that crashes on launch> <expected exception>
Copy, report, reopen and close the panel in a disposable HOME. The second
launch only starts if the first crash released the installation.
"""
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile
import time

cli, apk, expected = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3]
mac = Path("src/platforms/macos")
here = Path(__file__).parent
with tempfile.TemporaryDirectory(prefix="aether-crash-") as temp:
    home = Path(temp).resolve()
    env = dict(os.environ, HOME=str(home))
    env.setdefault("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))
    subprocess.run([cli, "install", "--yes", apk], env=env, check=True, capture_output=True, timeout=45)
    [bundle] = home.glob("Applications/**/*.app")
    info = plistlib.loads((bundle / "Contents/Info.plist").read_bytes())
    executable = bundle / "Contents/MacOS" / info["CFBundleExecutable"]
    driver = home / "driver.o"
    subprocess.run(["xcrun", "clang", "-fobjc-arc", "-c", here / "crash_session.m", "-o", driver], check=True)
    subprocess.run(["xcrun", "swiftc", "-parse-as-library", mac / "app_launcher.swift", mac / "crash_report.swift",
                    mac / "dock_loading.swift", driver, "-o", executable], check=True)
    subprocess.run(["codesign", "--force", "--sign", "-", bundle], check=True, capture_output=True)
    start = time.monotonic()
    done = subprocess.run([executable], env=env, capture_output=True, text=True, timeout=60)
    print(done.stdout, done.stderr[-600:], f"exit={done.returncode} seconds={time.monotonic() - start:.1f}")
    left = subprocess.run(["pgrep", "-fl", str(home)], capture_output=True, text=True).stdout
    assert done.returncode == 0 and not left, left
    assert done.stdout.count("panel ") == 2 and done.stdout.count(expected) >= 2
    assert done.stdout.count(info["AetherPackage"]) >= 2
    assert "opened=https://github.com/DIMAAGR/Aether/issues/new\n" in done.stdout
print("Real crash: copy, report, reopen, close and release checked")
