#!/usr/bin/env python3
"""Manage one really installed app through the window, in a private HOME.

usage: manage.py HOME CLI PACKAGE NAME OUTPUT_DIR

HOME must be a disposable folder where CLI installed PACKAGE and that holds
the environment "bench". The app is opened, closed, cleared and uninstalled.
"""
import json, os, subprocess, sys, time
from pathlib import Path
from gui import Window

home, cli, package, name, output = Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3], sys.argv[4], Path(sys.argv[5]).resolve()
assert (home / ".aether-disposable").exists(), "mark the HOME as disposable first"
output.mkdir(parents=True, exist_ok=True)


def installed():
    out = subprocess.run([cli, "list", "installed", "--json"], env=dict(os.environ, HOME=str(home)),
                         capture_output=True, text=True, check=True).stdout
    return {row["package"]: row for row in map(json.loads, out.splitlines())}


def wait(check, seconds=40):
    limit = time.monotonic() + seconds
    while not check():
        assert time.monotonic() < limit, "nothing changed"
        time.sleep(0.5)


before = installed()[package]
assert before["launcher"] and before["data"]["files"] and not before["open"]
window = Window(home, cli, f"aether-settings://app/{package}")
try:
    window.until(f"<Open {name}>", f"<Clear Data {name}>", f"<Uninstall {name}>", "Signed by")
    window.shot(output / "manage.png")

    # A cancelled question changes nothing.
    window.do(f"press Clear Data {name}")
    text = window.until(f"sheet: Clear the data of “{name}”?")
    assert f"in {before['data']['files']} files" in text, text
    window.shot(output / "clear.png")
    window.do("answer Cancel")
    time.sleep(1)
    assert installed()[package]["data"] == before["data"]

    # While the app is open, its data cannot go. The CLI refuses it as well.
    session = subprocess.Popen([cli, "open", package, "--regime", "quickcore"], env=dict(os.environ, HOME=str(home)),
                               stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    wait(lambda: installed()[package]["open"])
    wait(lambda: window.ask("reload") and f"<Close {name}>" in window.ask("text"))
    text = window.ask("text")
    assert f"<Clear Data {name} disabled>" in text and f"<Uninstall {name} disabled>" in text, text
    window.shot(output / "open.png")
    refused = subprocess.run([cli, "uninstall", "--yes", package], env=dict(os.environ, HOME=str(home)), capture_output=True, text=True)
    assert refused.returncode == 3, refused
    time.sleep(6)  # Let the first frame come before the orderly end.

    # Taking an access back while the app is open offers to close it, as Android ends the process.
    menu = f"Notifications for {name}"
    window.do(f"choose Allow|{menu}")
    time.sleep(2)
    assert "sheet:" not in window.ask("text")
    window.do(f"choose Don't allow|{menu}")
    window.until(f"sheet: Close “{name}” now?")
    window.do("answer Later")
    time.sleep(1)
    assert installed()[package]["open"] and session.poll() is None
    window.do(f"choose Allow|{menu}")
    time.sleep(2)
    window.do(f"choose Don't allow|{menu}")
    window.until(f"sheet: Close “{name}” now?")
    window.do("answer Close App")
    assert session.wait(60) == 0, session.returncode
    wait(lambda: f"<Open {name}>" in window.ask("text"))

    window.do(f"press Clear Data {name}")
    window.until("sheet: Clear the data")
    window.do("answer Clear Data")
    wait(lambda: installed()[package]["data"] != before["data"] and "sheet:" not in window.ask("text"))
    assert package in installed()

    window.do("side Developer Options")
    window.until("<Delete the environment bench>")
    window.shot(output / "developer.png")
    window.do("press Delete the environment bench")
    window.until("sheet: Delete the environment “bench”?")
    window.do("answer Delete")
    window.until("No environment exists")

    window.do("side Storage")
    window.until("Installed apps and their data take")
    window.shot(output / "storage.png")

    window.do(f"open {name}")  # The row in Storage leads to the app.
    window.until(f"<Uninstall {name}>")
    window.do(f"press Uninstall {name}")
    window.until(f"sheet: Uninstall “{name}”?")
    window.do("answer Uninstall")
    window.until(f"{package} is not installed in Aether.")
    assert package not in installed() and not Path(before["launcher"]).exists()
    window.close()
    print("manage: ok")
finally:
    window.process.kill()
