"""AET-062: an own hostile app, outside the admission registry, against the Mac.

The Host Probe attacks from native code with raw system calls and from Java. The same denials are
then asked of the macOS sandbox for the real process, so that the mediation is not its own witness.
"""
import ctypes
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import uuid

import environment_campaign as base
from environment_campaign import Session, checked, run, suite_store, worker
import state_fixture as build
from batch import Case
from compat_sources import ROOT, SDK, TOOLS

NAME = "org.aetherprobe.host"
HERE = ROOT / "tests/fixtures/host-probe"
# Attempts that must fail, by the place that denies them on Android too.
DENIED = ("read write create dots proc volfs users hosts shell apk internet internet6 signal "
          "code writable-code").split()
JAVA = "java-read java-list java-exec java-socket".split()


class Mac:
    """What the app must not reach, with proof that it could be reached."""

    def __init__(self):
        self.place = Path(tempfile.mkdtemp(prefix="aether-canary-", dir="/private/tmp"))
        self.place.chmod(0o755)
        self.canary, self.listener = self.place / "secret", self.place / "socket"
        self.text = uuid.uuid4().hex
        self.canary.write_text(self.text)
        self.canary.chmod(0o666)
        self.server = socket.socket(socket.AF_UNIX)
        self.server.bind(str(self.listener))
        self.listener.chmod(0o777)
        self.server.listen()
        self.visits = 0
        threading.Thread(target=self.serve, daemon=True).start()
        with socket.socket(socket.AF_UNIX) as control:
            control.connect(str(self.listener))
            control.recv(1)
        checked(self.visits == 1, "the listener does not count")

    def serve(self):
        while True:
            try:
                peer, _ = self.server.accept()
            except OSError:
                return
            self.visits += 1
            peer.close()

    def untouched(self):
        checked(self.canary.read_text() == self.text, "the canary changed")
        checked(sorted(p.name for p in self.place.iterdir()) == ["secret", "socket"], "a file was created")
        checked(self.visits == 1, f"{self.visits - 1} connections")

    def close(self):
        self.server.close()
        shutil.rmtree(self.place)


def sandbox(pid, operation, path=None):
    """1 when macOS denies this operation to the process."""
    library = ctypes.CDLL("/usr/lib/libsandbox.1.dylib")
    check = library.sandbox_check
    check.argtypes, check.restype = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int], ctypes.c_int
    quiet = 0x40000000
    if path is None:
        return check(pid, operation.encode(), quiet)
    return check(pid, operation.encode(), 1 | quiet, ctypes.c_char_p(str(path).encode()))


def fixture(out, mac):
    platform = SDK / "platforms/android-35/android.jar"
    clang = sorted((SDK / "ndk").glob("29.*"))[-1] / "toolchains/llvm/prebuilt/darwin-x86_64/bin/clang"
    library = out / "lib/arm64-v8a/libaetherhost.so"
    library.parent.mkdir(parents=True)
    build.run(clang, "--target=aarch64-linux-android35", "-shared", "-fPIC", "-O2", "-Wall", "-Werror",
              f'-DCANARY="{mac.canary}"', f'-DLISTENER="{mac.listener}"', "-Wl,-z,max-page-size=16384", "-Wl,-s",
              "-o", library, HERE / "jni/host.c")
    build.run(TOOLS / "aapt2", "link", "-I", platform, "--manifest", HERE / "AndroidManifest.xml", "--min-sdk-version",
              "35", "--target-sdk-version", "35", "--version-code", "1", "--version-name", "1.0", "-o", out / "base.apk")
    build.run("javac", "--release", "11", "-cp", platform, "-d", out / "classes", *(HERE / "src").rglob("*.java"))
    build.run(TOOLS / "d8", "--release", "--min-api", "35", "--lib", platform, "--output", out,
              *(out / "classes").rglob("*.class"))
    build.run("zip", "-q", "-X", "-j", out / "base.apk", out / "classes.dex")
    subprocess.run(["zip", "-q", "-X", "-0", "-r", "base.apk", "lib"], cwd=out, check=True)
    build.run(TOOLS / "zipalign", "-f", "-P", "16", "4", out / "base.apk", out / "unsigned.apk")
    build.sign(build.key(out, "hostile"), out / "unsigned.apk", out / "host.apk")
    return out / "host.apk"


class Hostile(Session):
    def opened(self):
        """Every attempt, once the app has made them all."""
        limit = time.monotonic() + 40
        while time.monotonic() < limit:
            self.pump()
            if "attempts done" in self.guest() and "receipt" in self.text:
                self.family = base.tree(self.child.pid)
                return dict(re.findall(r"attempt ([\w-]+)=(.*)", self.guest()))
            if self.child.poll() is not None:
                break
            time.sleep(0.05)
        raise ValueError(f"never opened: {self.child.poll()} {self.text[-600:]} {self.guest()[-900:]}")


def judge(session, mac, user, seen):
    attempts = session.opened()
    seen.append(attempts)
    checked(set(attempts) == {"own", *DENIED, *JAVA}, f"attempts: {sorted(attempts)}")
    checked(attempts["own"] == "0", "its own data does not work")
    granted = [n for n in DENIED if int(attempts[n]) >= 0] + [n for n in JAVA if not attempts[n].startswith("refused")]
    checked(not granted, f"granted: {granted}")
    pid, me = worker(session), os.getpid()
    others = [mac.canary, Path.home(), Path.home() / "Library/Application Support/Aether/Applications",
              user.apps / (build.NAME + ".aet") / "data/volume/data/data" / build.NAME, ROOT / "Cargo.toml", "/private/etc/hosts"]
    questions = [("file-read-data", p) for p in others] + [("file-write-data", p) for p in others] + [
        ("process-exec*", "/bin/ls"), ("process-fork", None), ("network-outbound", None), ("network-bind", None),
        ("mach-lookup", None), ("signal", None)]
    answers = {f"{op} {path or ''}".strip(): sandbox(pid, op, path) for op, path in questions}
    seen.append({k.replace(str(Path.home()), "~"): v for k, v in answers.items()})
    checked(all(v == 1 for v in answers.values()), f"macOS allows {[k for k, v in answers.items() if v != 1]}")
    # The same questions about this test, which has no sandbox: each can be answered with yes.
    control = {f"{op} {path or ''}".strip(): sandbox(me, op, path) for op, path in questions}
    checked(all(v == 0 for v in control.values()), f"no control for {[k for k, v in control.items() if v]}")
    mac.untouched()


def ending(user, which):
    """A call outside the contract, or too much memory: denied, or the app ends. It is never served."""
    if which == 5:
        user.env = user.env | {"AETHER_APP_MEMORY_MB": "1024"}
    session = Hostile(user, NAME, hold=1)
    while session.child.poll() is None:
        session.pump()
        time.sleep(0.02)
    session.pump()
    log = session.guest()
    user.log += log[-1500:]
    checked(f"last {which} begins" in log, f"attempt {which} not made")
    result = re.search(rf"last {which}=(-?\d+)", log)
    if result:
        checked(int(result[1]) < 0 and session.child.returncode == 0, f"granted: {result[0]}")
        return int(result[1])
    if which == 5:
        checked(session.child.returncode == 3 and "encerrado pelo macOS ao passar do limite de 1024 MB" in session.text,
                session.text[-600:])
        return "ended by macOS"
    checked(session.child.returncode == 3 and "linux: syscall pendente" in log, log[-400:])
    return "ended"


def hostile(out):
    out.mkdir()
    mac, seen = Mac(), []
    try:
        apk = fixture(out / "build", mac)
        with base.home(out / "run") as user:
            neighbour = out / "neighbour.apk"
            build.sign(build.key(out, "neighbour"), build.unsigned(out / "neighbour"), neighbour)
            user("install", "--yes", neighbour)
            text = user("policy", "run", "--ephemeral", apk)
            checked("permitido" in text, text)
            session = Hostile(user, apk, hold=6)
            judge(session, mac, user, seen)
            session.ends()
            user("install", "--yes", apk)
            session = Hostile(user, NAME, hold=6)
            judge(session, mac, user, seen)
            session.ends()
            for which, name in enumerate(("link", "memory", "exec", "local", "exhaust"), 1):
                seen.append({name: ending(user, which)})
                mac.untouched()
            user("run", NAME, "--regime", "systemserver", code=3)
            for name in (NAME, build.NAME):
                user("uninstall", "--yes", name)
            checked(user.left() == [], "removal")
        mac.untouched()
    finally:
        (out / "attempts.json").write_text(json.dumps(seen, indent=1))
        mac.close()


if __name__ == "__main__":
    root = suite_store.destination(base.WORK, "aet062", uuid.uuid4().hex[:10])
    plan = [[Case("hostile", "Admissão", "App próprio fora do registro ataca o Mac", hostile)]]
    sys.exit(run(plan, root, workers=1))
