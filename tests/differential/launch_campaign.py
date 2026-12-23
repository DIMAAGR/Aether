"""AET-078 and AET-079: opening a .aet and its launcher through Launch Services, in a disposable HOME.

The bundles are registered under their own identifiers and unregistered at the end. No default
application is changed, and the installed Aether Installer is never touched.
"""
import contextlib
import os
from pathlib import Path
import plistlib
import shutil
import signal
import subprocess
import sys
import time
import uuid

import environment_campaign as base
from environment_campaign import CLI, ROOT, Session, checked, probe, run, suite_store
from batch import Case

SDK = os.environ.get("ANDROID_HOME") or Path.home() / "Library/Android/sdk"
REGISTER = ("/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework"
            "/Support/lsregister")
WINDOWS = """
import AppKit
import UniformTypeIdentifiers
let args = CommandLine.arguments
if args[1] == "type" {
    let type = try URL(fileURLWithPath: args[2]).resourceValues(forKeys: [.contentTypeKey]).contentType!
    print(type.identifier, type.conforms(to: UTType("com.apple.package")!),
          NSWorkspace.shared.isFilePackage(atPath: args[2]),
          NSWorkspace.shared.urlForApplication(toOpen: URL(fileURLWithPath: args[2]))?.path ?? "-")
} else if args[1] == "front" {
    print(NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0)
} else if args[1] == "icon" {
    // What the Dock draws for the process, and what the bundle carries.
    func drawn(_ image: NSImage?) -> Data? {
        guard let image, let map = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 64, pixelsHigh: 64,
            bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
            bytesPerRow: 0, bitsPerPixel: 0) else { return nil }
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: map)
        image.draw(in: NSRect(x: 0, y: 0, width: 64, height: 64))
        return map.representation(using: .png, properties: [:])
    }
    let shown = drawn(NSRunningApplication(processIdentifier: Int32(args[2])!)?.icon)
    print(shown != nil && shown == drawn(NSWorkspace.shared.icon(forFile: args[3])),
          shown != drawn(NSWorkspace.shared.icon(forFile: args[4])))
} else if args[1] == "dock" {
    let app = NSRunningApplication(processIdentifier: Int32(args[2])!)
    print(app?.activationPolicy == .regular, app?.localizedName ?? "-")
} else {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
    let pid = Int(args[2])!
    print(all.filter { $0["kCGWindowOwnerPID"] as? Int == pid && $0["kCGWindowLayer"] as? Int ?? -1 < 20 }.count)
}
"""


def processes(*words):
    rows = subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines()
    return [int(r.split(None, 1)[0]) for r in rows if all(str(w) in r for w in words)]


def until(what, seen, limit=30):
    end = time.monotonic() + limit
    while time.monotonic() < end:
        value = seen()
        if value:
            return value
        time.sleep(0.05)
    raise ValueError(f"never happened: {what}")


class Desk:
    def __init__(self, out, user):
        self.user, self.registered, self.reason = user, [], out / "reason.txt"
        self.tool = out / "windows"
        source = out / "windows.swift"
        source.write_text(WINDOWS)
        subprocess.run(["xcrun", "swiftc", source, "-o", self.tool], check=True)
        self.place = ROOT / "target/launchers.noindex" / f"aet078-{uuid.uuid4().hex}"
        self.place.mkdir(parents=True)
        self.identifier = f"dev.aether.installer.test-{uuid.uuid4().hex}"
        self.handler = self.place / "Aether Installer.app"
        subprocess.run([sys.executable, ROOT / "tools/installer/bundle.py", "--identifier", self.identifier,
                        self.handler], check=True, capture_output=True)
        self.register(self.handler)

    def register(self, app):
        subprocess.run([REGISTER, "-f", app], check=True)
        self.registered.append(app)

    def forget(self, app):
        subprocess.run([REGISTER, "-u", app], capture_output=True)
        self.registered.remove(app)

    def close(self):
        for place in (self.place, self.user.env["HOME"]):
            for pid in processes(place, "/Contents/MacOS/"):
                with contextlib.suppress(ProcessLookupError):
                    os.kill(pid, signal.SIGTERM)
        for app in list(self.registered):
            self.forget(app)
        shutil.rmtree(self.place)

    def ask(self, *args):
        return subprocess.run([self.tool, *map(str, args)], check=True, capture_output=True, text=True).stdout.strip()

    def open(self, *args):
        # Launch Services passes none of our variables, and the SDK is not in this HOME.
        self.reason.write_text("")
        done = subprocess.run(["open", "--env", f"HOME={self.user.env['HOME']}", "--env", f"ANDROID_HOME={SDK}",
                               "--stderr", self.reason, *map(str, args)],
                              capture_output=True, text=True)
        self.user.log += f"$ open {args} -> {done.returncode} {done.stderr}\n"
        checked(done.returncode == 0, done.stderr)

    def handlers(self):
        return processes(self.handler, "/Contents/MacOS/Installer")

    def explained(self, pids, reason):
        """A window that says why, and no app behind it."""
        until("a window with the reason", lambda: [p for p in pids() if int(self.ask("windows", p)) > 0])
        text = self.reason.read_text()
        self.user.log += text
        checked(reason in text, f"expected {reason!r}: {text}")
        checked(not shown(), "the app opened")


def shown(package=probe.NAME):
    return processes("/aether-window ", f" {package} ")


def settled():
    """The app window, once it has had time to draw."""
    pids = until("the app window", shown)
    time.sleep(1.5)
    return pids


@contextlib.contextmanager
def desk(out, apk):
    with base.home(out) as user:
        user("install", "--yes", apk)
        space = Desk(out, user)
        try:
            yield user, space, user.apps / (probe.NAME + ".aet")
        finally:
            if shown():
                subprocess.run([CLI, "stop", probe.NAME], env=user.env, capture_output=True)
            space.close()


def closed(user, space):
    user("stop", probe.NAME)
    until("the end of the app", lambda: not shown())
    until("the end of the handler", lambda: not space.handlers())


def count(user, expected):
    session = Session(user, probe.NAME, hold=1)
    checked(session.opened() == expected, f"expected opening {expected}")
    session.ends()


def container(out, keys):
    with desk(out, keys / "one.apk") as (user, space, app):
        kind = space.ask("type", app)
        (out / "type.txt").write_text(kind)
        checked(kind == f"dev.aether.container true true {space.handler}", kind)
        space.open(app)
        first = settled()
        checked(len(first) == 1, f"{first}")
        # The window belongs to the app. Its handler has none and waits.
        checked(all(space.ask("windows", p) == "0" for p in space.handlers()), "the handler shows a window")
        dock = [space.ask("dock", p) for p in space.handlers() + first]
        checked(dock[0].startswith("false") and dock[1].startswith("true"), f"Dock: {dock}")
        # Reading a title needs the permission to record the screen. This is what the window shows.
        given = subprocess.run(["ps", "-Ewwo", "command=", "-p", str(first[0])], capture_output=True, text=True).stdout
        checked("AETHER_PRESENTER_NAME=State Probe" in given, "the window does not get the name of the app")
        (out / "dock.txt").write_text(repr(dock))
        space.open(app)
        space.open(app)
        time.sleep(2)
        checked(shown() == first, "a second session")
        user("open", probe.NAME, "--regime", "quickcore")
        checked(shown() == first, "a second session by name")
        closed(user, space)
        count(user, 2)

        # Finder moves and renames it. Then everything still finds it.
        moved = Path(user.env["HOME"]) / "Mesa de trabalho" / "Meu app.aet"
        moved.parent.mkdir()
        app.rename(moved)
        space.open(moved)
        settled()
        closed(user, space)
        count(user, 4)
        checked(probe.NAME in user("list", "apps"), "a moved app is not listed")
        checked("cópia" not in user("install", "--yes", keys / "one.apk"), "reinstall")
        checked(not app.exists(), "a second container")

        copy = moved.with_name("Cópia.aet")
        subprocess.run(["cp", "-cR", moved, copy], check=True)
        checked("cópia de" in user("open", copy, "--regime", "quickcore", code=3), "copy")
        space.open(copy)
        space.explained(space.handlers, "cópia de")


def broken(out, keys):
    with desk(out, keys / "one.apk") as (user, space, app):
        apk = next((app / "package").rglob("base.apk"))
        good = apk.read_bytes()
        apk.write_bytes((keys / "broken.apk").read_bytes())
        checked("hash" in user("open", app, "--regime", "quickcore", code=3), "altered APK")
        space.open(app)
        space.explained(space.handlers, "hash")
        apk.write_bytes(good)
        strange = Path(user.env["HOME"]) / "vazio.aet"
        strange.mkdir(mode=0o700)
        checked("não tem manifesto" in user("open", strange, "--regime", "quickcore", code=3), "no manifest")
        user("uninstall", "--yes", probe.NAME)


def launcher(out, keys):
    with desk(out, keys / "one.apk") as (user, space, app):
        [icon] = (Path(user.env["HOME"]) / "Applications").glob("*.app")
        def edit(**values):
            info = icon / "Contents/Info.plist"
            info.write_bytes(plistlib.dumps(plistlib.loads(info.read_bytes()) | values))
            subprocess.run(["codesign", "--force", "--sign", "-", "--timestamp=none", icon], check=True,
                           capture_output=True)

        subprocess.run(["codesign", "--verify", "--strict", icon], check=True)
        info = plistlib.loads((icon / "Contents/Info.plist").read_bytes())
        checked(info["AetherPackage"] == probe.NAME, "package")
        stubs = lambda: processes(icon, "/Contents/MacOS/AetherLauncher")
        space.registered.append(icon)
        space.open(icon)
        settled()
        dock = [space.ask("dock", p) for p in stubs() + shown()]
        checked(dock[0] == "true State Probe" and dock[1].startswith("false"), f"Dock: {dock}")
        # Its icon is the one in the bundle, and not the one of Aether.
        checked(space.ask("icon", stubs()[0], icon, space.handler) == "true true", "Dock icon")
        # A .aet opened meanwhile brings the same window forward.
        space.open(app)
        time.sleep(1.5)
        checked(len(shown()) == 1 and len(stubs()) == 1, "a second session")
        user("stop", probe.NAME)
        until("the end of the launcher", lambda: not stubs())
        count(user, 2)

        # The CLI path of the launcher is stale and the Aether app has moved.
        edit(AetherCLI="/nonexistent/aether", AetherInstaller=space.identifier)
        there = space.place / "Outra pasta"
        there.mkdir()
        space.forget(space.handler)
        space.handler = space.handler.rename(there / space.handler.name)
        space.register(space.handler)
        space.open(icon)
        settled()
        user("stop", probe.NAME)
        until("the end of the launcher", lambda: not stubs())
        count(user, 4)

        # A click on the Dock icon of an open app sends this same event.
        space.open(icon)
        [pid] = settled()
        subprocess.run(["open", "-a", "Finder"], check=True)
        until("another app in front", lambda: space.ask("front") != str(pid))
        space.open(icon)
        until("the window in front again", lambda: space.ask("front") == str(pid))
        checked(shown() == [pid] and len(stubs()) == 1, "a second session")
        # macOS kills the app. The launcher stays to say so, and nothing else does.
        family = base.tree(stubs()[0])
        [app_pid] = [p for p, c in family.items() if base.WORKER.search(c)]
        os.kill(app_pid, signal.SIGKILL)
        until("the end of the window", lambda: not shown())
        space.explained(stubs, "encerrado pelo macOS")
        checked(not base.alive({p: c for p, c in family.items() if p not in stubs()}), "processes left behind")
        for stub in stubs():
            os.kill(stub, signal.SIGTERM)
        until("the end of the launcher", lambda: not stubs())

        # Without the container it explains itself and starts nothing.
        trash = Path(user.env["HOME"]) / ".Trash"
        trash.mkdir()
        app.rename(trash / app.name)
        space.open(icon)
        space.explained(stubs, "não instalado")
        for pid in stubs():
            os.kill(pid, signal.SIGTERM)
        (trash / app.name).rename(app)

        # Deleting the launcher touches nothing else.
        until("the end of the launcher", lambda: not stubs())
        shutil.rmtree(icon)
        space.open(app)
        settled()
        closed(user, space)
        count(user, 7)
        user("install", "--yes", keys / "one.apk")
        checked(len(list(icon.parent.glob("*.app"))) == 1, "launcher not recreated")


def guest(out, keys):
    """AET-062: the launcher of an app Aether did not build, from the icon to the end."""
    package = "org.fossify.math"
    with desk(out, ROOT / f"essentials/apps/installed-{package}/{package}.apk") as (user, space, _):
        [icon] = (Path(user.env["HOME"]) / "Applications").glob("*.app")
        subprocess.run(["codesign", "--verify", "--strict", icon], check=True)
        images = lambda: sorted(p for p in Path(user.env["HOME"]).rglob("*") if p.suffix in (".art", ".oat", ".odex", ".vdex"))
        checked(not images(), "the installation compiled something")
        stubs = lambda: processes(icon, "/Contents/MacOS/AetherLauncher")
        space.registered.append(icon)
        start = time.monotonic()
        space.open(icon)
        [pid] = until("the app window", lambda: shown(package))
        # A window exists for macOS only once it has a frame.
        until("the first frame", lambda: int(space.ask("windows", pid)) > 0)
        user.log += f"first frame {time.monotonic() - start:.2f} s\n"
        checked(space.ask("icon", stubs()[0], icon, space.handler) == "true true", "Dock icon")
        family = base.tree(stubs()[0])
        user("stop", package)
        until("the end of the launcher", lambda: not stubs())
        checked(not base.alive(family), "processes left behind")
        # Every opening reads the boot image of Aether: none of its own appears in the HOME.
        user.log += f"compiled files in the HOME: {[p.name for p in images()]}\n"

        space.open(icon)
        [pid] = until("the app window", lambda: shown(package))
        until("the first frame", lambda: int(space.ask("windows", pid)) > 0)
        family = base.tree(stubs()[0])
        [app_pid] = [p for p, c in family.items() if base.WORKER.search(c)]
        os.kill(app_pid, signal.SIGKILL)
        until("the end of the window", lambda: not shown(package))
        space.explained(stubs, "encerrado pelo macOS")
        checked(not base.alive({p: c for p, c in family.items() if p not in stubs()}), "processes left behind")
        for stub in stubs():
            os.kill(stub, signal.SIGTERM)
        until("the end of the launcher", lambda: not stubs())


if __name__ == "__main__":
    root = suite_store.destination(base.WORK, "aet078", uuid.uuid4().hex[:10])
    keys = root / "keys"
    plan = [[Case("keys", "AET-078", "Fixtures próprias", base.fixtures)]]
    for label, title, action in (
            ("container", "Abrir, repetir, mover e copiar um .aet", container),
            ("broken", "Pasta .aet alterada ou estranha", broken),
            ("launcher", "Launcher, Aether movido e container ausente", launcher),
            ("guest", "App de terceiro pelo launcher: ícone, quadro, morte e fim", guest)):
        plan.append([Case(label, "Launch Services", title, lambda p, a=action: a(p, keys), ("keys",))])
    if len(sys.argv) > 1:
        plan = [stage for stage in plan if stage[0].name in ("keys", *sys.argv[1:])]
    sys.exit(run(plan, root, workers=1))
