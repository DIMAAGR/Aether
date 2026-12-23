"""AET-182: open an installed app with the button of Aether Settings, through its real launcher, and close it there.

open_installed.py <package> <name shown by the window>
Uses the installation of the current user, because macOS opens a launcher with that HOME. It changes no setting and
no data of the app. Needs the release builds of aether and aether-settings. Nobody may use the Mac.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

root = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(root / "interfaces/settings/tests"))
from gui import Window

cli = root / "target/release/aether"
package, name = sys.argv[1:]


class Installed(Window):
    """The driven window over the installation of the user, with the driver library elsewhere."""
    def __init__(self, folder, page):
        library = Path(folder) / "drive.dylib"
        subprocess.run(["clang", "-fobjc-arc", "-dynamiclib", "-framework", "AppKit", "-o", library,
                        root / "interfaces/settings/tests/drive.m"], check=True)
        self.process = subprocess.Popen([root / "target/release/aether-settings", page], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        env=dict(os.environ, AETHER_CLI=str(cli), AETHER_SETTINGS_DRIVE="1",
                                                 DYLD_INSERT_LIBRARIES=str(library)), text=True)


def row():
    out = subprocess.run([cli, "list", "installed", "--json"], capture_output=True, text=True, check=True).stdout
    return next(r for r in map(json.loads, out.splitlines()) if r["package"] == package)


def commands():
    return subprocess.run(["ps", "-axo", "command="], capture_output=True, text=True, check=True).stdout.splitlines()


def wait(check, seconds=60):
    start = time.monotonic()
    while not check():
        assert time.monotonic() - start < seconds, "nothing changed"
        time.sleep(0.25)
    return time.monotonic() - start


before = row()
assert before["launcher"] and not before["open"]
with tempfile.TemporaryDirectory(prefix="aether-open-") as folder:
    window = Installed(folder, f"aether-settings://app/{package}")
    try:
        window.until(f"<Open {name}>")
        window.do(f"press Open {name}")
        print(f"open after {wait(lambda: row()['open']):.2f} s")
        presenter = wait(lambda: any(Path(line.split(' ')[0]).name == "aether-window" for line in commands()))
        time.sleep(6)
        assert row()["open"] and any(line.startswith(before["launcher"]) for line in commands())
        print(f"window process after {presenter:.2f} s")
        wait(lambda: window.ask("reload") and f"<Close {name}>" in window.ask("text"))
        window.do(f"press Close {name}")
        print(f"closed after {wait(lambda: not row()['open']):.2f} s")
        time.sleep(2)
        left = [line for line in commands() if line.startswith((f"{cli} ", before["launcher"]))]
        assert not left and row()["data"] == before["data"], left
        window.close()
        print("approved")
    finally:
        window.process.kill()
