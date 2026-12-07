#!/usr/bin/env python3
"""Exercise native Android visual fixtures on the locked emulator."""

import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
FIXTURES = ROOT / "tests/fixtures/visual-probes"
PROBES = ("hello", "counter", "input", "layout")
SDK = Path(os.environ.get("ANDROID_HOME", os.environ.get(
    "ANDROID_SDK_ROOT", Path.home() / "Library/Android/sdk")))
PACKAGE_PREFIX = "dev.aether.probes."
DUMP = "/data/local/tmp/aether-visual-reference.xml"


class Reference:
    def __init__(self, output):
        subprocess.run([HERE / "reference.sh", "check"], check=True)
        serial = subprocess.check_output([HERE / "reference.sh", "serial"], text=True).strip()
        if not re.fullmatch(r"emulator-\d+", serial):
            raise RuntimeError("locked emulator is required")
        self.adb = [SDK / "platform-tools/adb", "-s", serial]
        self.output = output

    def shell(self, *args):
        return subprocess.check_output([*self.adb, "shell", *args], timeout=40, text=True)

    def launch(self, probe, document):
        result = self.shell("am", "start", "-W", "-f", "0x08080000", "-a", "android.intent.action.VIEW",
                            "-d", f"aether-probe://visual/{document}",
                            "-n", f"{PACKAGE_PREFIX}{probe}/dev.aether.visualprobes.{probe.capitalize()}Activity")
        (self.output / f"{document}.start").write_text(result)
        if "Status: ok" not in result:
            raise RuntimeError(f"{probe}: start failed\n{result}")

    def ui(self, step):
        self.shell("uiautomator", "dump", DUMP)
        xml = subprocess.check_output([*self.adb, "exec-out", "cat", DUMP], timeout=30)
        (self.output / f"{step}.xml").write_bytes(xml)
        return list(ET.fromstring(xml).iter("node"))

    def observe(self, step, text):
        nodes = self.ui(step)
        if not any(node.get("text", "") == text for node in nodes):
            raise RuntimeError(f"{step}: {text!r} not visible")
        with (self.output / f"{step}.png").open("wb") as screenshot:
            subprocess.run([*self.adb, "exec-out", "screencap", "-p"], stdout=screenshot,
                           check=True, timeout=30)
        print(f"{step}: {text}", flush=True)

    def tap(self, nodes, key, value):
        node = next(node for node in nodes if node.get(key) == value)
        left, top, right, bottom = map(int, re.findall(r"\d+", node.attrib["bounds"]))
        self.shell("input", "tap", str((left + right) // 2), str((top + bottom) // 2))

    def increment(self, count, step):
        for i in range(count):
            nodes = self.ui(f"{step}-before-{i}")
            self.tap(nodes, "text", "INCREMENT")

    def back(self):
        self.shell("input", "keyevent", "KEYCODE_BACK")


def exercise(reference):
    reference.launch("hello", "hello")
    reference.observe("hello", "Hello, Android!")

    reference.launch("counter", "counter-one")
    reference.observe("counter-initial", "Count: 0")
    reference.increment(2, "counter-one")
    reference.observe("counter-one", "Count: 2")
    reference.launch("counter", "counter-two")
    reference.observe("counter-two-initial", "Count: 0")
    reference.increment(3, "counter-two")
    reference.observe("counter-two", "Count: 3")
    reference.back()
    reference.observe("counter-one-after-back", "Count: 2")

    reference.launch("hello", "hello-with-counter")
    reference.observe("hello-with-counter", "Hello, Android!")
    reference.back()
    reference.observe("counter-after-hello", "Count: 2")

    reference.launch("input", "input")
    reference.observe("input-unicode", "Olá 世界")
    reference.tap(reference.ui("input-before"), "content-desc", "Notes")
    reference.shell("input", "keyboard", "text", "android")
    reference.observe("input-typed", "android")
    nodes = reference.ui("input-focus")
    if not any(n.get("content-desc") == "Notes" and n.get("focused") == "true" for n in nodes):
        raise RuntimeError("Notes did not receive keyboard focus")

    reference.launch("layout", "layout")
    reference.observe("layout-initial", "Row 1")
    bounds = reference.ui("layout-viewport")[0].attrib["bounds"]
    _, top, right, bottom = map(int, re.findall(r"\d+", bounds))
    x = str(right // 2)
    for i in range(8):
        if any(node.get("text") == "Row 24" for node in reference.ui(f"layout-scroll-{i}")):
            break
        reference.shell("input", "swipe", x, str(top + (bottom - top) * 3 // 4),
                        x, str(top + (bottom - top) // 3), "300")
    reference.observe("layout-end", "Row 24")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    subprocess.run([FIXTURES / "build.sh"], check=True)
    reference = Reference(output)
    installed = []
    apksigner = SDK / "build-tools/36.1.0/apksigner"
    try:
        with tempfile.TemporaryDirectory() as tmp:
            key = Path(tmp) / "probe.p12"
            subprocess.run(["keytool", "-genkeypair", "-keystore", key, "-storetype", "PKCS12",
                            "-storepass", "aether-probe", "-keyalg", "EC", "-alias", "visual-probe",
                            "-dname", "CN=Aether Visual Test", "-validity", "2"], check=True)
            for probe in PROBES:
                package = PACKAGE_PREFIX + probe
                if f"package:{package}" in reference.shell("pm", "list", "packages", package).splitlines():
                    raise RuntimeError(f"reference package already exists: {package}")
                apk = output / f"{probe}.apk"
                subprocess.run([apksigner, "sign", "--ks", key, "--ks-pass", "pass:aether-probe",
                                "--out", apk, FIXTURES / "build" / f"{probe}-unsigned.apk"], check=True)
                subprocess.run([apksigner, "verify", "--min-sdk-version", "35", apk], check=True)
                print(f"{hashlib.sha256(apk.read_bytes()).hexdigest()}  {apk.name}", flush=True)
                subprocess.run([*reference.adb, "install", "--no-incremental", apk], check=True, timeout=60)
                installed.append(package)
        exercise(reference)
    finally:
        for package in reversed(installed):
            subprocess.run([*reference.adb, "uninstall", package], check=True, timeout=60)
        reference.shell("rm", "-f", DUMP)


if __name__ == "__main__":
    main()
