"""AET-082 and AET-083: environments, endings and the policy of modes, in a disposable HOME."""
import contextlib
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import uuid

from compat_sources import ROOT, checked
sys.path[:0] = [str(ROOT / "tests/support"), str(ROOT / "tasks/evidencias/172")]
import state_fixture as probe
import suite_store
from batch import Case, run
from container_campaign import Home
from idle import window

CLI = Path(os.environ.get("AETHER_CAMPAIGN_CLI") or ROOT / "target/release/aether")
WORK = ROOT / "target/differential"
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR|Exception in thread|^Caused by:", re.M)
WORKER = re.compile(r"linux-launch dex-high-heap ")
LEFT = re.compile(r"temporary-[0-9a-f]{32}|activity-[0-9a-f]{32}\.scratch")


def left():
    return {n for n in os.listdir(WORK) if LEFT.fullmatch(n)}


def tree(pid):
    rows = [r.split(None, 2) for r in subprocess.run(["ps", "-axo", "pid=,ppid=,command="], capture_output=True,
                                                    text=True).stdout.splitlines()]
    family = {str(pid)}
    for _ in range(6):
        family |= {r[0] for r in rows if r[1] in family}
    return {int(r[0]): r[2] for r in rows if r[0] in family and len(r) == 3}


def alive(family):
    rows = subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines()
    now = {int(p): c for p, c in (r.split(None, 1) for r in rows if len(r.split(None, 1)) == 2)}
    return {p: c for p, c in family.items() if now.get(p, "")[:60] == c[:60]}


class Session:
    """One `aether run`, followed until the app writes its result."""

    def __init__(self, user, *args, hold=20):
        self.user, self.args = user, args
        self.child = subprocess.Popen([CLI, "run", *args, "--regime", "quickcore", "-l", "--hold", str(hold)],
                                      env=user.env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                      stderr=subprocess.STDOUT)
        os.set_blocking(self.child.stdout.fileno(), False)
        self.text, self.logs, self.number = "", None, None

    def pump(self):
        with contextlib.suppress(BlockingIOError):
            self.text += (os.read(self.child.stdout.fileno(), 1 << 20)).decode(errors="replace")
        found = re.search(r"^evidência (\S*activity-[0-9a-f]{32})$", self.text, re.M)
        if found:
            self.logs = Path(found[1])

    def guest(self):
        log = self.logs and self.logs / "activity-probe.stderr"
        return log.read_text(errors="replace") if log and log.exists() else ""

    def opened(self):
        """The number of this opening, once its frame is on screen."""
        limit = time.monotonic() + 40
        while time.monotonic() < limit:
            # A short session may end between the read and the question: read once more after the end.
            over = self.child.poll() is not None
            self.pump()
            found = re.search(r"launches=(\d+) stored=true", self.guest())
            if found and "receipt" in self.text:
                self.family = tree(self.child.pid)
                return int(found[1])
            if over:
                break
            time.sleep(0.05)
        raise ValueError(f"never opened: {self.child.poll()} {self.text[-600:]}")

    def ends(self, code=0, limit=40):
        end = time.monotonic() + limit
        while self.child.poll() is None and time.monotonic() < end:
            self.pump()
            time.sleep(0.02)
        self.pump()
        self.user.log += f"$ run {self.args} -> {self.child.poll()}\n{self.text[-3000:]}\n"
        checked(self.child.poll() == code, f"exit {self.child.poll()}: {self.text[-600:]}")
        if code == 0:
            fatal = FATAL.findall(self.guest() + self.text)
            checked(not fatal, f"fatal {fatal[:3]}")
        return self.text


def worker(session):
    found = [p for p, c in session.family.items() if WORKER.search(c)]
    checked(len(found) == 1, f"app process not found in {list(session.family.values())}")
    return found[0]


@contextlib.contextmanager
def home(out):
    out.mkdir()
    with tempfile.TemporaryDirectory(prefix="aether-env-") as temp:
        user = Home(Path(temp))
        try:
            with window(3, 900):
                yield user
        finally:
            (out / "cli.log").write_text(user.log)


def fixtures(out):
    out.mkdir()
    plain, debug = probe.unsigned(out / "plain"), probe.unsigned(out / "debug-build", debuggable=True)
    one, two = probe.key(out, "one"), probe.key(out, "two")
    probe.sign(one, plain, out / "one.apk")
    probe.sign(two, plain, out / "two.apk")
    probe.sign(one, debug, out / "debug.apk")
    # API 35 still accepts v1 alone below target 30.
    old = probe.unsigned(out / "old", target=29)
    probe.sign(one, old, out / "legacy.apk", "--min-sdk-version", "23", "--v1-signing-enabled", "true",
               "--v2-signing-enabled", "false", "--v3-signing-enabled", "false")
    broken = bytearray((out / "one.apk").read_bytes())
    broken[broken.index(b"classes.dex") + 200] ^= 1
    (out / "broken.apk").write_bytes(broken)


def disposable(out, apk):
    """Nothing survives a normal end, a signal, a crash or a session that hangs."""
    with home(out) as user:
        before, seen = left(), {}
        def one(name, act, code):
            session = Session(user, apk)
            checked(session.opened() == 1, "a disposable environment had data")
            checked(len(left() - before) >= 1, "no disposable volume was used")
            start = time.monotonic()
            act(session)
            session.ends(code)
            seen[name] = round(time.monotonic() - start, 2)
            time.sleep(0.5)
            checked(left() == before, f"{name} left {left() - before}")
            checked(not alive(session.family), f"{name} left {alive(session.family)}")

        one("sigterm", lambda s: s.child.send_signal(signal.SIGTERM), 0)
        one("sigint", lambda s: s.child.send_signal(signal.SIGINT), 0)
        one("crash", lambda s: os.kill(worker(s), signal.SIGKILL), 3)

        def hang(session):
            os.kill(worker(session), signal.SIGSTOP)
            session.child.send_signal(signal.SIGTERM)

        one("timeout", hang, 3)
        (out / "seconds.json").write_text(json.dumps(seen))
        # Killed, the supervisor cleans nothing. The next session does.
        session = Session(user, apk)
        session.opened()
        session.child.kill()
        session.child.wait()
        time.sleep(1)
        checked(not alive(session.family), f"SIGKILL left {alive(session.family)}")
        abandoned = left() - before
        checked(abandoned, "SIGKILL left nothing to recover")
        time.sleep(5)
        session = Session(user, apk, hold=1)
        session.opened()
        session.ends()
        checked(left() == before, f"not recovered: {left() - before}")


def named(out, first, second):
    with home(out) as user:
        for expected in (1, 2):
            session = Session(user, first, "--env", "dev")
            checked(session.opened() == expected, f"expected opening {expected}")
            if expected == 2:
                checked("em uso" in user("env", "reset", "--yes", "dev", code=3), "reset under an open session")
                checked("já aberto" in user("run", first, "--env", "dev", "--regime", "quickcore", code=3), "second session")
            checked("encerrado" in user("stop", first, "--env", "dev"), "stop")
            session.ends()
        checked("outro APK" in user("run", second, "--env", "dev", "--regime", "quickcore", code=3), "another signer")
        checked(user("env", "list") == "dev\n", "list")
        checked("--yes" in user("env", "reset", "dev", code=3), "silent reset")
        checked("não está aberto" in user("stop", first, "--env", "dev", code=3), "stop without a session")
        user("env", "reset", "--yes", "dev")
        place = user.apps.parent / "Environments"
        checked(list(place.iterdir()) == [] and user("env", "list") == "", "reset")
        checked("não existe" in user("env", "reset", "--yes", "dev", code=3), "second reset")
        session = Session(user, first, "--env", "dev", hold=1)
        checked(session.opened() == 1, "data survived the reset")
        session.ends()


def installed(out, apk):
    """AET-076: the container keeps the data of the app, and only that must be kept."""
    with home(out) as user:
        user("install", "--yes", apk)
        app = user.apps / (probe.NAME + ".aet")
        count = 0

        def opened(target=probe.NAME, hold=20):
            nonlocal count
            count += 1
            session = Session(user, target, hold=hold)
            checked(session.opened() == count, f"expected opening {count}")
            return session

        session = opened()
        checked("já aberto" in user("run", probe.NAME, "--regime", "quickcore", code=3), "second session")
        checked("aberto" in user("uninstall", "--yes", probe.NAME, code=3), "removal under an open session")
        user("stop", probe.NAME)
        session.ends()
        checked("não está aberto" in user("stop", probe.NAME, code=3), "stop without a session")
        opened(app, hold=1).ends()
        checked((app / "data/volume").is_dir() and not (app / "runtime/volume").exists(), "layout")
        shutil.rmtree(app / "runtime")
        opened(hold=1).ends()
        # Half deleted, as by an interrupted cleaning.
        (app / "runtime/launcher-v1").unlink()
        opened(hold=1).ends()
        session = opened()
        os.kill(worker(session), signal.SIGKILL)
        session.ends(3)
        session = opened()
        session.child.kill()
        session.child.wait()
        time.sleep(1)
        checked(not alive(session.family), f"left {alive(session.family)}")
        opened(hold=1).ends()
        # A container prepared before the split.
        (app / "data/volume").rename(app / "runtime/volume")
        (app / "data/native-settings-v1").rename(app / "runtime/native-settings-v1")
        (app / "data").rmdir()
        opened(hold=1).ends()
        checked(not (app / "data").exists(), "an older container was changed")
        (out / "openings.json").write_text(json.dumps(count))
        user("uninstall", "--yes", probe.NAME)
        checked(user.left() == [], "removal")


def reset(out, apk):
    """AET-163: what an interface administers, without walking folders."""
    with home(out) as user:
        def app():
            rows = [json.loads(r) for r in user("list", "installed", "--json").splitlines()]
            checked(len(rows) == 1 and rows[0]["schema"] == "1.0", f"{rows}")
            return rows[0]

        user("install", "--yes", apk)
        first = app()
        digest = hashlib.sha256(apk.read_bytes()).hexdigest()
        checked((first["package"], first["sha256"], first["open"], first["opened_at"]) ==
                (probe.NAME, digest, False, None) and len(first["signers"]) == 1, f"{first}")
        session = Session(user, probe.NAME)
        checked(session.opened() == 1, "first opening")
        checked(app()["open"] and abs(app()["opened_at"] - time.time()) < 60, "open state")
        checked("aberto" in user("reset", "--yes", probe.NAME, code=3), "reset of an open app")
        checked(json.loads(user("reset", "--preview", probe.NAME))["open"], "preview of an open app")
        user("stop", probe.NAME)
        session.ends()
        checked("--yes" in user("reset", probe.NAME, code=3), "reset without an answer")
        loses = json.loads(user("reset", "--preview", probe.NAME))["loses"]
        checked(loses["app"] is None and loses["data"]["files"] > 0, f"{loses}")
        whole = json.loads(user("uninstall", "--preview", probe.NAME))["loses"]
        checked(whole["data"] == loses["data"] and whole["app"]["bytes"] >= apk.stat().st_size, f"{whole}")
        session = Session(user, probe.NAME, hold=1)
        checked(session.opened() == 2, "a preview or a refusal lost data")
        session.ends()
        user("reset", "--yes", probe.NAME)
        checked(app()["data"]["files"] == 0 and app()["sha256"] == digest, "reset")
        session = Session(user, probe.NAME, hold=1)
        checked(session.opened() == 1, "data survived the reset")
        session.ends()

        # Two at once: each does all of it or refuses. None breaks the app.
        pair = [subprocess.Popen([CLI, "reset", "--yes", probe.NAME], env=user.env, stdin=subprocess.DEVNULL,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) for _ in range(2)]
        codes = sorted(p.wait(30) for p in pair)
        checked(codes in ([0, 0], [0, 3]), f"{codes}")
        partial = 0
        place = user.apps / (probe.NAME + ".aet")
        for i in range(12):
            session = Session(user, probe.NAME, hold=1)
            session.opened()
            session.ends()
            child = subprocess.Popen([CLI, "reset", "--yes", probe.NAME], env=user.env, stdin=subprocess.DEVNULL,
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            # The first rename starts the clock.
            while child.poll() is None and not any(n.startswith(".remove-") for n in os.listdir(place)):
                pass
            time.sleep(i * 0.0015)
            child.kill()
            child.wait()
            partial += any(n.startswith(".remove-") for n in os.listdir(place))
        session = Session(user, probe.NAME, hold=1)
        session.opened()
        session.ends()
        checked(not any(n.startswith(".") for n in os.listdir(place)), f"left {os.listdir(place)}")
        (out / "killed.json").write_text(json.dumps({"rounds": 12, "partial": partial}))
        checked(partial > 0, "no reset was interrupted")
        for operation in ("reset", "uninstall"):
            for flag in ("--yes", "--preview"):
                checked("não está instalado" in user(operation, flag, "org.example.gone", code=3), "absent")
        user("uninstall", "--yes", probe.NAME)
        checked(user("list", "installed", "--json").strip() == "" and user.left() == [], "removal")


def refused(out, keys):
    """Neither a changed APK nor an unadmitted app reaches a guest process."""
    with home(out) as user:
        def denied(target, reason):
            before = set(os.listdir(WORK))
            text = user("run", target, "--regime", "quickcore", "-l", code=3)
            checked(reason in text, text)
            new = {n for n in set(os.listdir(WORK)) - before if n.startswith(("activity-", "temporary-"))}
            checked(not new, f"a session was created: {new}")

        user("install", "--yes", keys / "one.apk")
        app = user.apps / (probe.NAME + ".aet")
        base = next((app / "package").rglob("base.apk"))
        good = base.read_bytes()
        for place in (base, app / "runtime" / (probe.NAME + ".apk")):
            place.write_bytes((keys / "broken.apk").read_bytes())
            text = user("run", probe.NAME, "--regime", "quickcore", code=3)
            user.log += text
            checked("AetherStateProbe" not in text, "guest code ran")
            place.write_bytes(good)
        base.write_bytes((keys / "broken.apk").read_bytes())
        denied(probe.NAME, "hash")
        base.write_bytes((keys / "two.apk").read_bytes())
        denied(app, "hash")
        base.write_bytes(good)
        user("uninstall", "--yes", probe.NAME)
        user("install", "--yes", keys / "legacy.apk")
        denied(probe.NAME, "v1")


def together(out, apk):
    with home(out) as user:
        def both(expected):
            open_ = [Session(user, apk, "--env", name) for name in ("one", "two")]
            numbers = [s.opened() for s in open_]
            checked(numbers == expected, f"{numbers} instead of {expected}")
            checked(all(s.child.poll() is None for s in open_), "they were not open together")
            user("stop", apk, "--env", "one")
            open_[0].ends()
            checked(open_[1].child.poll() is None, "closing one closed the other")
            user("stop", apk, "--env", "two")
            open_[1].ends()

        both([1, 1])
        session = Session(user, apk, "--env", "one", hold=1)
        checked(session.opened() == 2, "one")
        session.ends()
        both([3, 2])


def debug_install(out, debug):
    with home(out) as user:
        text = user("install", "--yes", debug, code=3)
        checked("build de debug" in text and "--env" in text and user.left() == [], text)


def debug_run(out, debug):
    """Needs Activity.getDlWarning, which r1 calls only for a debug build."""
    with home(out) as user:
        session = Session(user, debug, "--env", "dev", hold=1)
        checked(session.opened() == 1, "debug build")
        session.ends()


def automation(out, keys):
    one, two = keys / "one.apk", keys / "two.apk"
    with home(out) as user:
        def run_(*args, code=3):
            return user("run", *args, "--automation", "--regime", "quickcore", code=code)

        checked("policy.json" in run_(one, "--ephemeral"), "undeclared")
        place = user.apps.parent
        place.mkdir(parents=True, exist_ok=True)
        file = place / "policy.json"
        file.write_text(json.dumps({"schema": "1.0", "automation": {
            "disposable": True, "environments": ["ci"], "signers": [probe.signer(one)]}}))
        file.chmod(0o644)
        checked("600" in run_(one, "--ephemeral"), "file open to others")
        file.chmod(0o600)
        checked("não foi autorizada" in run_(two, "--ephemeral"), "another signer")
        checked("não foi autorizada" in run_(one, "--env", "dev"), "another environment")
        for args in (("--ephemeral",), ("--env", "ci")):
            session = Session(user, one, *args, "--automation", hold=1)
            checked(session.opened() == 1, "automation")
            session.ends()


def table(out, keys):
    """The answers the unit table gives, with APKs signed by different keys."""
    with home(out) as user:
        place = user.apps.parent
        place.mkdir(parents=True)
        one, two, debug, legacy, broken = (keys / f"{n}.apk" for n in ("one", "two", "debug", "legacy", "broken"))
        tool = "c" * 64
        (place / "policy.json").write_text(json.dumps({"schema": "1.0", "automation": {
            "environments": ["ci"], "signers": [probe.signer(one)]}, "tools": {"dev": [tool]}}))
        (place / "policy.json").chmod(0o600)
        env, both = ("--env", "dev"), ("--env", "dev", "--tool", tool)
        rows = [
            ("install", one, (), None), ("run", one, (), None), ("run", one, env, None), ("run", one, ("--ephemeral",), None),
            ("install", debug, (), "build de debug"), ("run", debug, (), "build de debug"), ("run", debug, env, None),
            ("run", legacy, (), "v1"), ("run", legacy, env, "v1"), ("install", legacy, (), None),
            ("install", broken, (), "não confere"), ("run", broken, env, "não confere"),
            ("debug", debug, both, None), ("debug", debug, env, "chave desta ferramenta"),
            ("debug", debug, ("--env", "ci", "--tool", tool), "chave desta ferramenta"),
            ("debug", debug, ("--env", "dev", "--tool", "d" * 64), "chave desta ferramenta"),
            ("debug", one, both, "não é um build de debug"), ("debug", debug, ("--tool", tool), "build de debug"),
            ("run", one, ("--env", "ci", "--automation"), None), ("run", two, ("--env", "ci", "--automation"), "não foi autorizada"),
            ("run", one, ("--ephemeral", "--automation"), "não foi autorizada"),
            ("install", one, ("--automation",), "descartáveis ou nomeados"),
            ("run", one, ("--automation",), "descartáveis ou nomeados"),
        ]
        for operation, apk, options, denial in rows:
            text = user("policy", operation, *options, apk, code=3 if denial else 0)
            checked((denial or "permitido") in text, f"{operation} {apk.name} {options}: {text}")
            checked(not denial or re.search(r"\. [A-Z]", text), f"no remedy: {text}")
        checked(user.left() == [] and not (place / "Environments").exists(), "a question wrote something")
        (out / "rows.json").write_text(json.dumps(len(rows)))


if __name__ == "__main__":
    root = suite_store.destination(WORK, "aet082", uuid.uuid4().hex[:10])
    keys = root / "keys"
    plan = [[Case("keys", "AET-082", "Fixtures próprias", fixtures)]]
    for label, title, action in (
            ("table", "Política: modo, origem, assinatura e operação", lambda p: table(p, keys)),
            ("named", "Ambiente nomeado persiste e é redefinido", lambda p: named(p, keys / "one.apk", keys / "two.apk")),
            ("together", "Dois ambientes do mesmo app", lambda p: together(p, keys / "one.apk")),
            ("debug-install", "Build de debug recusado no container", lambda p: debug_install(p, keys / "debug.apk")),
            ("debug-run", "Build de debug abre no ambiente", lambda p: debug_run(p, keys / "debug.apk")),
            ("automation", "Automação declarada", lambda p: automation(p, keys)),
            ("installed", "Container guarda os dados, runtime é descartável", lambda p: installed(p, keys / "one.apk")),
            ("reset", "Listar, prever perdas e redefinir", lambda p: reset(p, keys / "one.apk")),
            ("refused", "APK adulterado e app sem admissão", lambda p: refused(p, keys)),
            ("disposable", "Encerramentos do descartável", lambda p: disposable(p, keys / "one.apk"))):
        plan.append([Case(label, "Ambientes", title, action, ("keys",))])
    if len(sys.argv) > 1:
        plan = [stage for stage in plan if stage[0].name in ("keys", *sys.argv[1:])]
    sys.exit(run(plan, root, workers=1))
