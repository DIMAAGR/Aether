#!/usr/bin/env python3
"""Drive the real window against the real CLI and private copies of real APKs.

usage: gui.py [--hidden] OUTPUT_DIR APK...

Opens a window for a few seconds: run it when nobody is using the Mac. With
--hidden nothing appears on screen and the pictures lack the window material.
HOME is a new private directory, so no installed app is read or changed.
"""
import hashlib, json, os, shutil, subprocess, sys, tempfile, time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
TARGET = ROOT / "target"
EFFECT = "Open apps keep what they already have"


class Window:
    def __init__(self, home, cli, page=None):
        library = home / "drive.dylib"
        subprocess.run(["clang", "-fobjc-arc", "-dynamiclib", "-framework", "AppKit", "-o", library,
                        Path(__file__).with_name("drive.m")], check=True)
        environment = dict(os.environ, HOME=str(home), AETHER_CLI=str(cli),
                           AETHER_SETTINGS_DRIVE="1", DYLD_INSERT_LIBRARIES=str(library))
        self.process = subprocess.Popen([TARGET / "release/aether-settings", *([page] if page else [])],
                                        env=environment, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def ask(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()
        lines = []
        while (line := self.process.stdout.readline()) != ".\n":
            if not line:
                raise SystemExit("the application ended")
            lines.append(line)
        return "".join(lines).rstrip("\n")

    def do(self, command):
        answer = self.ask(command)
        assert answer.startswith("ok"), (command, answer)

    def until(self, *wanted):
        limit = time.monotonic() + 6
        while True:
            text = self.ask("text")
            if all(part in text for part in wanted):
                return text
            assert time.monotonic() < limit, (wanted, text)
            time.sleep(0.1)

    def shot(self, path):
        time.sleep(0.6)  # Let the selection and the theme settle.
        print(path.name, self.ask(f"shot {path}"))

    def close(self):
        self.process.stdin.close()
        assert self.process.wait(10) == 0


def install(home, apk):
    data = Path(apk).read_bytes()
    package = Path(apk).stem if Path(apk).stem != "base" else Path(apk).parents[1].stem
    code = home / f"Library/Application Support/Aether/Applications/{package}.aet/package"
    code.mkdir(parents=True, mode=0o700)
    receipt = {"schema": "1.0", "package": package, "sha256": hashlib.sha256(data).hexdigest(), "base": "package/base.apk"}
    for path, content in ((code / "base.apk", data),
                          (code.parent / "manifest.json", (json.dumps(receipt, separators=(",", ":")) + "\n").encode())):
        path.write_bytes(content)
        path.chmod(0o600)
    return code.parent


def main():
    if "--hidden" in sys.argv:
        sys.argv.remove("--hidden")
        os.environ["AETHER_SETTINGS_HIDDEN"] = "1"
    output = Path(sys.argv[1]).resolve()
    output.mkdir(parents=True, exist_ok=True)
    os.umask(0o077)
    home = Path(tempfile.mkdtemp(prefix="aether-settings-")).resolve()
    window = None
    try:
        apps = {}
        for apk in sys.argv[2:]:
            folder = install(home, apk)
            apps[folder.stem] = folder
        gallery = apps["org.fossify.gallery"]
        record = gallery / "permissions-v1"
        window = Window(home, TARGET / "release/aether")

        text = window.until("Privacy & Security", "Photos and Videos", EFFECT)
        assert not record.exists()
        window.shot(output / "privacy.png")

        # A choice reaches the record and returns to the window from there.
        window.do("open Photos and Videos")
        text = window.until("[Photos and Videos for Gallery: Not set]", EFFECT, "[switch off disabled]")
        assert "Last accessed" not in text and "Calculator" not in text
        assert window.ask("choose Limited access (not available yet)|Photos and Videos for Gallery") == "refused disabled"
        window.do("choose Allow all|Photos and Videos for Gallery")
        window.until("[Photos and Videos for Gallery: Allow all]", EFFECT)
        written = record.read_text()
        assert "READ_MEDIA_IMAGES allow" in written and "READ_MEDIA_VIDEO allow" in written
        assert "POST_NOTIFICATIONS" not in written
        for theme in ("light", "dark"):
            window.do(f"theme {theme}")
            window.shot(output / f"photos-{theme}.png")

        # A damaged record is an error on screen and never a choice.
        good = record.read_bytes()
        record.write_bytes(good + b"x\n")
        window.do("choose Don't allow|Photos and Videos for Gallery")
        text = window.until("Permissions unavailable")
        assert "for Gallery:" not in text and record.read_bytes() == good + b"x\n"
        record.write_bytes(good)

        window.close()
        # A new process reads the same choice, opened by the runtime's address.
        window = Window(home, TARGET / "release/aether", "aether-settings://app/org.fossify.gallery")
        text = window.until("[Photos and Videos for Gallery: Allow all]", "Version")
        assert text.startswith("Gallery\n") and "[Notifications for Gallery: Not set]" in text
        window.shot(output / "app-system.png")
        window.do("choose Not set|Photos and Videos for Gallery")
        window.until("[Photos and Videos for Gallery: Not set]")
        assert "READ_MEDIA" not in record.read_text()

        # Navigation.
        window.do("arrow back")
        window.until("Privacy & Security\n")
        assert window.ask("arrow back") == "refused disabled"
        window.do("arrow forward")
        window.until("Gallery\n")
        window.do("search calend")
        text = window.until("Calendar")
        assert "Storage" not in text
        window.do("search zzzz")
        window.until("No Results")
        window.do("search ")
        for section in ("Network", "Display", "Sound", "General", "Accounts"):
            window.do(f"side {section}")
            window.until("Not available yet")
        window.do("theme light")
        window.shot(output / "unavailable.png")
        for section, expected in (("Apps", "org.fossify.gallery"), ("Storage", "Installed apps and their data take"),
                                  ("Developer Options", "No environment exists"),
                                  ("Notifications", "[Notifications for Gallery: Not set]"),
                                  ("About", "android-15.0.0_r1")):
            window.do(f"side {section}")
            window.until(expected)
            window.shot(output / f"{section.lower()}.png")
        window.close()

        # Without a working CLI there is no list, and no invented one.
        window = Window(home, "/usr/bin/false")
        text = window.until("Aether could not read the installed apps")
        assert "Gallery" not in text
        window.close()
        window = None
        print("gui: ok")
    finally:
        if window:
            window.process.kill()
        shutil.rmtree(home)


if __name__ == "__main__":
    main()
