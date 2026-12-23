"""AET-072 and AET-074: install, list and remove in a disposable HOME. No guest launch."""
import contextlib
import fcntl
import json
import os
from pathlib import Path
import pty
import subprocess
import sys
import tempfile
import time
import uuid

from compat_sources import ROOT, SDK, TOOLS, checked, digest
sys.path.insert(0, str(ROOT / "tests/support"))
import suite_store
sys.path.insert(0, str(ROOT / "tasks/evidencias/172"))
from idle import window
from batch import Case, run

CLI = Path(os.environ.get("AETHER_CAMPAIGN_CLI") or ROOT / "target/release/aether")
COUNTER = ROOT / "essentials/probes/visual/ref-m05-close4/counter.apk"
COUNTER_NAME = "dev.aether.probes.counter"
NAME = "org.example.container"


class Home:
    """A Mac user with nothing installed."""

    def __init__(self, path):
        self.path = path.resolve()
        self.apps = self.path / "Library/Application Support/Aether/Applications"
        self.launchers = self.path / "Applications"
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
        # An audit build would open the volume of the laboratory instead of this one.
        self.env.update(HOME=str(self.path), ANDROID_HOME=str(SDK), AETHER_AUDIT_OWN_VOLUME="1")
        self.log = ""

    def __call__(self, *args, code=0, **options):
        options.setdefault("stdin", subprocess.DEVNULL)
        done = subprocess.run([CLI, *args], env=self.env, capture_output=True, text=True, timeout=60, **options)
        self.log += f"$ {args} -> {done.returncode}\n{done.stdout}{done.stderr}"
        checked(done.returncode == code, f"{args}: exit {done.returncode}\n{done.stdout}{done.stderr}")
        return done.stdout + done.stderr

    def left(self):
        """Every name in the managed folder and among the launchers. The index of an app that is there is part of it."""
        names = {p.name for d in (self.apps, self.launchers) if d.is_dir() for p in d.iterdir()}
        return sorted(n for n in names if not (n.endswith(".place") and n[:-6] + ".aet" in names))

    def listed(self):
        rows = map(json.loads, self("list", "apps", "--json").splitlines())
        return {r["package"] for r in rows if r["state"] in ("container-only", "installed")}


@contextlib.contextmanager
def home(out):
    out.mkdir()
    with tempfile.TemporaryDirectory(prefix="aether-aet-") as temp:
        user = Home(Path(temp))
        try:
            yield user
        finally:
            (out / "cli.log").write_text(user.log)


def fixtures(out):
    """The same package twice, with other bytes and another signer."""
    out.mkdir()
    manifest = out / "AndroidManifest.xml"
    manifest.write_text(
        '<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="' + NAME + '" '
        'android:versionCode="1" android:versionName="1.0"><uses-sdk android:minSdkVersion="35" '
        'android:targetSdkVersion="35"/><application android:hasCode="false"/></manifest>')
    plain = out / "plain.apk"
    subprocess.run([TOOLS / "aapt2", "link", "-I", SDK / "platforms/android-35/android.jar", "--manifest", manifest,
                    "-o", plain], check=True, timeout=30)
    for n in (1, 2):
        store = out / f"{n}.p12"
        subprocess.run(["keytool", "-genkeypair", "-alias", "fixture", "-keyalg", "EC", "-keystore", store, "-storepass",
                        "fixture", "-validity", "30", "-dname", f"CN=Aether disposable fixture {n}"],
                       check=True, timeout=30, capture_output=True)
        subprocess.run([TOOLS / "apksigner", "sign", "--ks", store, "--ks-pass", "pass:fixture", "--out",
                        out / f"{n}.apk", plain], check=True, timeout=30)


def lifecycle(out, apk, name, version):
    with home(out) as user:
        text = user("install", "--yes", apk)
        checked("Pasta instalada" in text, text)
        app = user.apps / (name + ".aet")
        report = user("inspect", app)
        for line in ("resultado: verificado", "schema: 1.1", "pacote: " + name, "versão: " + version, "geração: 1",
                     f"sha256: {digest(apk)} (conferido)"):
            checked(line in report, f"missing {line!r}")
        record = json.loads((app / "manifest.json").read_text())
        checked(len(record["signers"]) == 1 and record["instance_id"] == record["instance_id"].lower(), "identity")
        checked(user.listed() == {name}, "list")
        checked(len(list(user.launchers.glob("*.app"))) == 1, "launcher")
        user("install", "--yes", apk)
        checked(json.loads((app / "manifest.json").read_text()) == record, "a repeated installation changed the container")
        checked("removido" in user("uninstall", "--yes", name), "removal")
        checked(user.left() == [] and user.listed() == set(), f"left {user.left()}")
        checked("não está instalado" in user("uninstall", "--yes", name, code=3), "second removal")


def consent(out, apk):
    with home(out) as user:
        checked("--yes" in user("install", apk, code=3) and user.left() == [], "silent installation")

        def answer(text, *args):
            control, terminal = pty.openpty()
            with os.fdopen(control, "wb", buffering=0) as writer:
                writer.write(text.encode() + b"\n")
                shown = user(*args, stdin=terminal)
                os.close(terminal)
            return shown

        shown = answer("n", "install", apk)
        for line in ("pacote: " + NAME, "versão: 1.0 (1)", "signatário ", "ABIs: nenhuma", "compatibilidade: "):
            checked(line in shown, f"missing {line!r}")
        checked(user.left() == [], "installed after a refusal")
        answer("s", "install", apk)
        checked(user.listed() == {NAME}, "consent")
        checked("--yes" in user("uninstall", NAME, code=3), "silent removal")
        answer("", "uninstall", NAME)
        checked(user.listed() == {NAME}, "removed after a refusal")
        answer("s", "uninstall", NAME)
        checked(user.left() == [], "removal")


def conflict(out, first, second):
    with home(out) as user:
        user("install", "--yes", first)
        before = {p: p.read_bytes() for p in user.apps.rglob("*") if p.is_file()}
        text = user("install", "--yes", second, code=3)
        checked("já está instalado" in text and "atualização" in text, text)
        checked(before == {p: p.read_bytes() for p in user.apps.rglob("*") if p.is_file()}, "container changed")


def full(out, apk):
    with home(out) as user:
        image, mount = user.path / "small.dmg", user.path / "mount"
        subprocess.run(["hdiutil", "create", "-size", "24m", "-fs", "APFS", "-volname", "aether-full", image],
                       check=True, capture_output=True, timeout=60)
        mount.mkdir()
        subprocess.run(["hdiutil", "attach", "-nobrowse", "-mountpoint", mount, image], check=True, capture_output=True,
                       timeout=60)
        try:
            small = Home(mount / "user")
            small.path.mkdir()
            small.apps.mkdir(parents=True)
            with (mount / "filler").open("wb", buffering=0) as filler, contextlib.suppress(OSError):
                while True:
                    filler.write(os.urandom(4096))
            text = small("install", "--yes", apk, code=3)
            user.log += small.log
            checked("disco cheio" in text and small.left() == [], f"{text} {small.left()}")
            (mount / "filler").unlink()
            small("install", "--yes", apk)
            checked(len(small.left()) == 2, f"after freeing space {small.left()}")
        finally:
            subprocess.run(["hdiutil", "detach", "-force", mount], check=True, capture_output=True, timeout=60)


def permission(out, apk):
    with home(out) as user:
        user.apps.mkdir(parents=True)
        user.apps.chmod(0o500)
        try:
            text = user("install", "--yes", apk, code=3)
        finally:
            user.apps.chmod(0o700)
        checked("sem permissão" in text and user.left() == [], text)
        user("install", "--yes", apk)


def killed(out, apk):
    """SIGKILL while the folder is written. The unit tests kill at every named step."""
    with home(out) as user:
        user("install", "--yes", apk)
        user("uninstall", "--yes", NAME)
        seen = {"staged": 0, "installed": 0, "launcher": 0}
        rounds = 30
        for i in range(rounds):
            child = subprocess.Popen([CLI, "install", "--yes", apk], env=user.env, stdin=subprocess.DEVNULL,
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            # The first name in the folder starts the clock. Signing the launcher takes the longest.
            while child.poll() is None and not os.listdir(user.apps):
                pass
            time.sleep(0 if i < 10 else (i - 10) * 0.004)
            child.kill()
            child.wait()
            names = user.left()
            if any(n.startswith(".install-") for n in names):
                seen["staged"] += 1
            if NAME + ".aet" in names:
                user("inspect", user.apps / (NAME + ".aet"))
                seen["installed"] += 1
            if any(n.startswith(".aether-") for n in names):
                seen["launcher"] += 1
            user("install", "--yes", apk)
            checked(len(user.left()) == 2 and not any(n.startswith(".") for n in user.left()), f"left {user.left()}")
            user("uninstall", "--yes", NAME)
            checked(user.left() == [], f"left {user.left()}")
        (out / "seen.json").write_text(json.dumps(seen))
        checked(all(seen.values()), f"an instant was never reached: {seen}")


def busy(out, apk):
    with home(out) as user:
        user("install", "--yes", apk)
        app = user.apps / (NAME + ".aet")
        (app / "runtime/volume").mkdir(parents=True, mode=0o700)
        for place, mode in ((app, fcntl.LOCK_SH), (app / "runtime", fcntl.LOCK_EX), (app / "runtime/volume", fcntl.LOCK_EX)):
            fd = os.open(place, os.O_RDONLY)
            fcntl.flock(fd, mode)
            checked("aberto" in user("uninstall", "--yes", NAME, code=3), str(place))
            checked(len(user.left()) == 2, "partial removal")
            os.close(fd)
        user("uninstall", "--yes", NAME)
        checked(user.left() == [], "removal")


def pair(out, first, second):
    """Two installers of one package. Exactly one container, whole."""
    with home(out) as user:
        for _ in range(6):
            children = [subprocess.Popen([CLI, "install", "--yes", apk], env=user.env, stdin=subprocess.DEVNULL,
                                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
                        for apk in (first, second)]
            texts = [c.communicate(timeout=60)[0] for c in children]
            user.log += "".join(texts)
            codes = sorted(c.returncode for c in children)
            checked(codes == [0, 3], f"exits {codes}\n{texts}")
            user("inspect", user.apps / (NAME + ".aet"))
            checked(len(user.left()) == 2, f"left {user.left()}")
            user("uninstall", "--yes", NAME)


def sampled(user, *args):
    """What ran below one command, by PID, sampled without pause."""
    # A pipe nobody drains stops the session once its logs fill it.
    output = tempfile.TemporaryFile("w+", errors="replace")
    child = subprocess.Popen([CLI, *args], env=user.env, stdin=subprocess.DEVNULL, stdout=output,
                             stderr=subprocess.STDOUT)
    seen, samples = {}, 0
    while child.poll() is None:
        rows = [r.split(None, 2) for r in subprocess.run(["ps", "-axo", "pid=,ppid=,command="], capture_output=True,
                                                         text=True).stdout.splitlines()]
        family = {str(child.pid)}
        for _ in range(6):
            family |= {r[0] for r in rows if r[1] in family}
        seen |= {(r[0], r[2]): None for r in rows if r[0] in family and len(r) == 3}
        samples += 1
    output.seek(0)
    text = output.read()
    user.log += text
    checked(child.returncode == 0, f"{args}: {text[-600:]}")
    return {"samples": samples, "commands": sorted(seen)}


def regime(out, apk):
    """A volume of one regime is refused by the others before any process."""
    with home(out) as user:
        user("install", "--yes", apk)
        for other in ("systemserver", "hybrid"):
            text = user("run", COUNTER_NAME, "--regime", other, code=3)
            checked("preparados pelo QuickCore" in text and "Binder" not in text, f"{other}: {text[-400:]}")
        with window(3, 900):
            user("run", COUNTER_NAME, "--regime", "quickcore", "--hold", "1")


def processes(out, apk):
    """Installing runs no guest. Opening runs one ART, which is the app."""
    with home(out) as user:
        install = sampled(user, "install", "--yes", apk)
        with window(3, 900):
            launch = sampled(user, "run", COUNTER_NAME, "--regime", "quickcore", "--hold", "1")
        (out / "commands.json").write_text(json.dumps({"install": install, "launch": launch}, indent=1))
        guests = [c for _, c in install["commands"]
                  if "__hosted" in c and "installd" not in c or "__runner" in c or "__worker" in c]
        checked(not guests, f"guest process {guests}")
        art = [(p, c) for p, c in launch["commands"] if "dex-high-heap" in c]
        checked(len({p for p, _ in art}) == 1 and "activity-thread" in art[0][1], f"ART processes: {art}")


if __name__ == "__main__":
    root = suite_store.destination(ROOT / "target/differential", "aet074", uuid.uuid4().hex[:10])
    one, two = root / "keys/1.apk", root / "keys/2.apk"
    plan = [[Case("keys", "AET-074", "Fixtures independentes", fixtures)]]
    for label, title, action in (
            ("counter", "Fixture admitida instala, lista e sai", lambda p: lifecycle(p, COUNTER, COUNTER_NAME, "1 (1.0)")),
            ("external", "APK externo instala, lista e sai", lambda p: lifecycle(p, one, NAME, "1 (1.0)")),
            ("consent", "Sem resposta não instala nem remove", lambda p: consent(p, one)),
            ("conflict", "Outro APK do mesmo pacote", lambda p: conflict(p, one, two)),
            ("full", "Disco cheio", lambda p: full(p, one)),
            ("permission", "Pasta sem permissão", lambda p: permission(p, one)),
            ("busy", "Trava ocupada recusa a remoção", lambda p: busy(p, one)),
            ("pair", "Dois instaladores ao mesmo tempo", lambda p: pair(p, one, two)),
            ("killed", "SIGKILL durante a instalação", lambda p: killed(p, one)),
            ("regime", "Volume do QuickCore recusado pelo SystemServer sem abrir nada", lambda p: regime(p, COUNTER)),
            ("processes", "Instalar não executa o app e abrir usa um só ART", lambda p: processes(p, COUNTER))):
        plan.append([Case(label, "Container", title, action, ("keys",))])
    if len(sys.argv) > 1:
        plan = [stage for stage in plan if stage[0].name in ("keys", *sys.argv[1:])]
    sys.exit(run(plan, root, workers=1))
