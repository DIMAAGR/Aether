"""Uses the real Studio window: clicks, types and reads the screen with OCR.

    python3 interfaces/studio/tests/gui.py [test names] [-v]

Needs a logged-in macOS desktop, and Accessibility and Screen Recording for the
terminal. Leave the Mac alone while it runs: keys reach only the active app and
a covered window does not draw. Events go only to the Studio process. Captures
of failures stay in target/studio/gui. `cargo test` covers the same paths
without a screen."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import fixture

ROOT = fixture.REPOSITORY
APP = Path(os.environ.get("AETHER_STUDIO_BIN", ROOT / "target/release/aether-studio"))
OUT = ROOT / "target/studio/gui"
DRIVE = ROOT / "target/studio/drive"
KEYS = {"return": 36, "escape": 53, "down": 125, "up": 126, "k": 40, "q": 12, "\\": 42, "r": 15,
        ",": 43, "f": 3, "[": 33, "1": 18, "2": 19, "3": 20, "4": 21, "5": 23, "6": 22, "7": 26,
        "8": 28, "9": 25}
PAGES = ["Overview", "Applications", "Runtime", "Environments", "Compatibility", "Tests", "Performance",
         "Benchmarks", "QGK Inspector", "Logs", "Roadmap", "Tasks", "Releases", "Documentation", "Settings"]


def plain(text):
    return re.sub(r"[^a-z0-9]+", "", text.lower())


def keep(path=OUT / "screen.png", count=[0]):
    """The screen a failure saw, before the next step replaces it."""
    if path.exists():
        count[0] += 1
        shutil.copy(path, OUT / f"failed-{count[0]}.png")
        return f" (failed-{count[0]}.png)"
    return ""


def wait(check, message, seconds=8.0):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if value := check():
            return value
        time.sleep(0.1)
    raise AssertionError(message + keep())


class Studio:
    def __init__(self, root, *args, size="1440x1024"):
        self.settings = root / "settings.json"
        self.size = [int(n) for n in size.split("x")]
        env = os.environ | {"AETHER_STUDIO_SETTINGS": str(self.settings)}
        self.errors = open(root / "studio.err", "a+")
        self.process = subprocess.Popen(
            [str(APP), "--workspace", root, "--appearance", "dark", "--size", size, *args],
            cwd="/", env=env, stderr=self.errors, stdout=subprocess.DEVNULL)
        wait(lambda: self.drive("window", check=False), "the window did not open", 20)
        time.sleep(0.8)

    def drive(self, action, *args, check=True):
        out = subprocess.run([DRIVE, action, str(self.process.pid), *map(str, args)], capture_output=True, text=True)
        if check and out.returncode:
            raise AssertionError(f"{action}: {out.stderr.strip()}")
        return out.stdout if not out.returncode else ""

    def shot(self, name="screen"):
        OUT.mkdir(parents=True, exist_ok=True)
        path = OUT / f"{name}.png"
        self.drive("shot", path)
        return path

    def lines(self):
        path = self.shot()
        for _ in range(3):  # The system text recogniser fails now and then.
            out = subprocess.run([DRIVE, "read", path], capture_output=True, text=True)
            if not out.returncode:
                return json.loads(out.stdout)
        raise AssertionError(out.stderr)

    def has(self, text, lines=None):
        want = plain(text)
        return any(want in plain(l["text"]) for l in lines or self.lines())

    def see(self, *texts, seconds=8):
        for text in texts:
            wait(lambda: self.has(text), f"{text!r} is not on screen", seconds)

    def gone(self, *texts, seconds=5):
        for text in texts:
            wait(lambda: not self.has(text), f"{text!r} is still on screen", seconds)

    def title(self):
        top = [l for l in self.lines() if l["y"] * self.size[1] < 48 and l["x"] * self.size[0] > 82]
        return " ".join(l["text"] for l in sorted(top, key=lambda l: l["x"]))

    def on(self, page):
        wait(lambda: plain(page) in plain(self.title()), f"page {page} did not open")

    def click(self, text, area=(0, 0, 1, 1)):
        def find():
            x0, y0, x1, y1 = area
            hits = [l for l in self.lines() if plain(text) in plain(l["text"]) and x0 <= l["x"] <= x1 and y0 <= l["y"] <= y1]
            return sorted(hits, key=lambda l: (len(l["text"]), l["y"]))
        hit = wait(find, f"nothing to click named {text!r}")[0]
        # Neighbours can be read as one line. Aim at the words asked for.
        at = max(hit["text"].lower().find(text.lower()), 0)
        middle = (at + len(text) / 2) / len(hit["text"]) if len(hit["text"]) > len(text) else 0.5
        self.point((hit["x"] + (middle - 0.5) * hit["w"]) * self.size[0], hit["y"] * self.size[1])

    def point(self, x, y):
        self.drive("click", round(x, 1), round(y, 1))
        time.sleep(0.35)

    def key(self, name, cmd=False):
        self.drive("key", KEYS[name], *(["cmd"] if cmd else []))
        time.sleep(0.25)

    def type(self, text):
        self.drive("type", text)
        time.sleep(0.25)

    def go(self, page):
        self.key("k", cmd=True)
        self.type(page)
        self.key("return")
        self.on(page)

    def saved(self):
        return json.loads(self.settings.read_text()) if self.settings.exists() else {}

    def quit(self):
        self.key("q", cmd=True)
        self.process.wait(10)

    def close(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait()
        self.errors.close()


class Gui(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        DRIVE.parent.mkdir(parents=True, exist_ok=True)
        source = HERE / "drive.swift"
        if not DRIVE.exists() or DRIVE.stat().st_mtime < source.stat().st_mtime:
            subprocess.run(["swiftc", "-O", source, "-o", DRIVE], check=True)

    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix="aether-studio-")
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()
        fixture.build(self.root)
        self.studios = []
        self.addCleanup(lambda: (self.root / "stop").touch())

    def start(self, *args, **more):
        studio = Studio(self.root, *args, **more)
        self.studios.append(studio)
        self.addCleanup(studio.close)
        return studio

    def calls(self, first=None):
        path = self.root / "calls.jsonl"
        all = [json.loads(l) for l in path.read_text().splitlines()] if path.exists() else []
        return [c for c in all if first is None or c[0] == first]

    def alive(self, pid):
        try:
            os.kill(pid, 0)
            return True
        except ProcessLookupError:
            return False

    def test_every_page_opens_with_data_of_the_checkout(self):
        s = self.start()
        facts = {
            "Overview": ["Aether 0.6.2", "Idle", "v6-public"], "Applications": ["Counter", "dev.aether.probes.counter"],
            "Runtime": ["Runtime idle"], "Environments": ["Counter", "persistent"],
            "Compatibility": ["Pixels match the Android reference"], "Tests": ["v6-temporary", "FAILED", "BLOCKED"],
            "Performance": ["Startup"], "Benchmarks": ["Macrobenchmarks"], "QGK Inspector": ["gate"],
            "Logs": ["batch ended with exit 1"], "Roadmap": ["Native Execution"], "Tasks": ["In progress", "Done"],
            "Releases": ["Fixture commit"], "Documentation": ["Getting started"], "Settings": ["Mode", "Appearance"]}
        for page in PAGES:
            with self.subTest(page):
                s.go(page)
                s.see(*facts[page])
        s.errors.seek(0)
        self.assertEqual(s.errors.read(), "")

    def test_navigation_by_mouse_keyboard_and_history(self):
        s = self.start()
        s.on("Overview")
        s.click("Roadmap", area=(0, 0, 0.16, 1))
        s.on("Roadmap")
        s.key("3", cmd=True)
        s.on("Runtime")
        s.key("[", cmd=True)
        s.on("Roadmap")
        s.key(",", cmd=True)
        s.on("Settings")

    def test_modes_and_sidebar_are_remembered(self):
        s = self.start()
        s.see("ENGINEERING", "Benchmarks")
        s.click("User", area=(0, 0.95, 0.16, 1))
        s.gone("ENGINEERING", "Benchmarks")
        s.see("Your apps")
        s.key("\\", cmd=True)
        s.gone("WORKSPACE")
        wait(lambda: s.saved().get("developer") is False, f"mode not saved: {s.saved()}")
        s.quit()
        again = self.start()
        again.gone("WORKSPACE", "ENGINEERING")
        again.key("\\", cmd=True)
        again.see("WORKSPACE")
        again.click("Developer", area=(0, 0.95, 0.16, 1))
        again.see("ENGINEERING")

    def test_filters_and_repeat_of_a_test(self):
        s = self.start("--page", "tests")
        s.see("v6-build", "v6-public", "v6-temporary")
        s.click("FAILED 1")
        s.gone("v6-build")
        s.see("v6-public", "window never appeared")
        row = wait(lambda: next((l for l in s.lines() if plain(l["text"]) == "v6public" and l["x"] < 0.4), None), "no row")
        s.point(303, row["y"] * s.size[1])
        s.click("Re-run selected")
        s.see("Cancel")
        self.assertEqual(self.calls("request"), [], "the confirmation came after the request")
        s.click("Cancel")
        s.gone("Cancel")
        self.assertEqual(self.calls("request"), [])
        s.click("Re-run selected")
        s.see("Cancel")
        s.key("return")
        wait(lambda: self.calls("request") == [["request", "v6-public"]], f"wrong request: {self.calls()}")

    def test_open_observe_and_leave_a_session_running(self):
        s = self.start("--page", "applications")
        s.see("Installed 1")
        s.click("Open", area=(0.74, 0.15, 0.8, 0.25))
        wait(lambda: self.calls("run") == [["run", fixture.PACKAGE, "-l"]], f"wrong request: {self.calls()}")
        s.go("Runtime")
        s.see("Runtime running", "activity-probe", "Counter", "RUNNING")
        journal = wait(lambda: next(self.root.glob("target/differential/activity-*.scratch/session/activation.jsonl"), None), "no journal")
        worker = next(r["pid"] for r in map(json.loads, journal.read_text().splitlines()) if "pid" in r)
        wait(lambda: any(re.search(r"[1-9]\d?\.\d ?%", l["text"]) for l in s.lines()), "the processor time is not measured")
        # There is no contract to stop a session, so the control does nothing.
        s.click("Request stop")
        self.assertTrue(self.alive(worker))
        s.go("QGK Inspector")
        s.see("app.process", "Running")
        s.quit()
        time.sleep(0.5)
        self.assertTrue(self.alive(worker), "closing Studio stopped the session")
        again = self.start("--page", "runtime")
        again.see("Runtime running", str(worker))
        (self.root / "stop").touch()
        again.see("Runtime idle", "ENDED")
        self.assertFalse(self.alive(worker))

    def test_logs_follow_files_and_pause(self):
        s = self.start("--page", "logs")
        s.see("batch ended with exit 1")
        journal = self.root / "target/dashboard/tasks.jsonl"
        journal.parent.mkdir(parents=True, exist_ok=True)

        def say(message):
            with open(journal, "a") as f:
                f.write(json.dumps({"task": "AET-148", "at": int(time.time()), "event": "progress",
                                    "agent": "gui", "message": message}) + "\n")
        say("first message")
        s.see("first message")
        s.click("Pause view")
        s.see("Resume")
        say("second message")
        time.sleep(1.5)
        self.assertFalse(s.has("second message"))
        s.click("Resume")
        s.see("second message")
        s.click("Executor")
        s.gone("second message")
        s.see("v6-public")

    def test_a_refused_apk_is_only_inspected(self):
        s = self.start("--page", "applications", "--state", f"inspect={self.root / 'refused.apk'}")
        s.see("Not admitted", "APK fora do perfil visual assinado", "org.example.refused")
        self.assertFalse(s.has("Install", [l for l in s.lines() if 0.3 < l["x"] < 0.73 and l["y"] > 0.55]))
        s.key("escape")
        s.gone("Not admitted")
        self.assertEqual({c[0] for c in self.calls()} & {"run"}, set())
        self.assertTrue(all("--check" in c for c in self.calls("install")))

    def test_unavailable_contracts_request_nothing(self):
        s = self.start("--page", "applications")
        s.see("Uninstall")
        s.click("Uninstall")
        s.go("Benchmarks")
        s.click("Run selected")
        s.go("Environments")
        s.click("Reset")
        self.assertEqual([c for c in self.calls() if c[0] not in ("--version", "test")], [])

    def test_light_theme_and_small_window(self):
        s = self.start("--page", "settings", size="820x560")
        s.see("Appearance")
        s.click("Light")
        wait(lambda: s.saved().get("appearance") == "light", f"not saved: {s.saved()}")
        for page in PAGES:
            with self.subTest(page):
                s.go(page)

    def test_without_a_checkout(self):
        (self.root / "MARCOS.md").unlink()
        s = self.start()
        s.see("no checkout")
        for page in PAGES[:-1]:
            s.go(page)


if __name__ == "__main__":
    unittest.main()
