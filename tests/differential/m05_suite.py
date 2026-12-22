"""M05 on a prepared Mac. Keep raw results and continue independent cases."""
from concurrent.futures import ThreadPoolExecutor
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
import uuid

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "tests/support"))
import suite_store
from batch import Case, Group, identifiers, run, rust_results

WORK = ROOT / "target/differential"
ESSENTIALS = ROOT / "essentials"
APK = WORK / "activity-installer-qgk-030"
DIGEST = "6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826"
BOUNDARY = "D SystemServerTiming: UpdateWatchdogTimeout"
CHECK = runpy.run_path(str(HERE / "activity-shutdown.py"))["check"]
FLAGS = ("MEDIA_JNI", "ACTIVATION_TRACE", "NO_WALLPAPER", "PREPARE_AUDIO",
         "NO_MEDIA_METRICS", "LOCAL_CODECS")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def command(path, args, flags=(), expected=0):
    path.mkdir()
    (path / "expected.txt").write_text(f"{expected}\n")
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_TEST_")}
    env.update({"AETHER_TEST_" + key: "1" for key in flags})
    (path / "argv.txt").write_text(repr(list(map(str, args))))
    with (path / "stdout.log").open("wb") as out, (path / "stderr.log").open("wb") as err:
        if path.name == "unit":
            with subprocess.Popen(args, env=env, cwd=ROOT, stdout=subprocess.PIPE, stderr=err) as proc:
                rust_results(proc.stdout, out, path)
                code = proc.wait()
        else:
            code = subprocess.run(args, env=env, cwd=ROOT, stdout=out, stderr=err).returncode
    (path / "exit.txt").write_text(f"{code}\n")
    if code != expected:
        for line in (path / "stdout.log").read_text(errors="replace").splitlines():
            if re.fullmatch(r"target/differential/aet-030-window-manager-verified-[a-f0-9]{8}", line):
                worker = ROOT / line / "activity-probe.stderr"
                if worker.is_file():
                    (path / "worker.txt").write_text(str(worker))
                    for record in worker.read_text(errors="replace").splitlines():
                        if record.startswith("erro: entrada M03:"):
                            raise RuntimeError(f"{record} ({worker})")
        raise RuntimeError(f"{path.name} exit {code}, expected {expected}, see {path}")
    return (path / "stdout.log").read_text()


def session(path, store, mode="reopen", *flags, launch=True, expected=0):
    output = command(path, ["sh", HERE / "session-companions.sh", store, BOUNDARY, mode,
                            APK, DIGEST, *(["direct"] if launch else [])], FLAGS + flags, expected)
    name, = re.findall(r"^target/differential/aet-030-window-manager-verified-[0-9a-f]+$", output, re.M)
    return ROOT / name


def reset(path, store, restore):
    flags = ("RESTORE_RESET",) if restore else ()
    logs = session(path, store, "reopen", "LATE_RESET", *flags, expected=0 if restore else 1)
    if not restore:
        require("late reset control is never a valid session" in (path / "stderr.log").read_text(),
                "unexpected reset failure")
    CHECK(logs / "activation.jsonl", "restore" if restore else "reset", True, "direct")


def sandbox(path, store):
    logs = session(path, store, "reopen", "SANDBOX_APP")
    require("hosted sandbox: bundle allowed, direct/link/network EPERM, excluded EBADF"
            in (logs / "activity-probe.stderr").read_text(), "missing confinement proof")
    CHECK(logs / "activation.jsonl", "normal", True, "direct")


def custody(store):
    return tuple((store / name).read_bytes() for name in ("identity", "keystore/owner"))


def interrupt(path, store):
    logs = session(path, store, "provision", "INTERRUPT_IMPORT", launch=False, expected=1)
    require("keystore at shutdown: expected exit -15, observed 42" in (path / "stderr.log").read_text()
            and "interrupted after sync before protector publication" in (logs / "keystore.stderr").read_text()
            and "Failed to import secret key" in (logs / "managed.stderr").read_text()
            and not (logs / "activity-probe.stderr").exists(), "wrong interruption boundary")
    items = set((store / "keystore").iterdir())
    items.remove(store / "keystore/owner")
    stage, = items
    require(re.fullmatch("stage-[a-f0-9]{32}", stage.name) and stage.stat().st_size == 129
            and stage.stat().st_mode & 0o777 == 0o600, "wrong staged protector")


def recover(path, store):
    initial = custody(store)
    logs = session(path, store, "reopen", "RECOVER_IMPORT", launch=False)
    require(custody(store) == initial and not list((store / "keystore").glob("stage-*"))
            and "node=2 method=3 status=0" in (logs / "keystore.stderr").read_text(),
            "incomplete import recovery")


def prepare_args(case, store, apk, digest):
    return [sys.executable, HERE / "binder-domain.py",
            *(ROOT / "src/core/app/activity.args").read_text().split(),
            "--logs", case / "logs", "--prepare-user", "--launch-mode", "direct",
            "--reopen-users", "--keystore", "reopen", "--user-store", store,
            "--window-manager-boundary", BOUNDARY, "--launch-activity", apk, digest]


def prepare(path, store, apk=APK, digest=DIGEST, *, flags=FLAGS):
    initial = custody(store)
    secure = store / "data/system/users/0/settings_secure.xml"
    for n in range(3):
        previous = secure.read_bytes()
        path.mkdir(exist_ok=True)
        case = path / str(n)
        command(case, prepare_args(case, store, apk, digest), flags)
        if digest != DIGEST:
            client = (case / "logs/installer.stdout").read_text()
            name = store.name.split("-")[1]
            expected = f"dev.aether.probes.{name}/dev.aether.visualprobes.{name.capitalize()}Activity"
            require(f"PackageManager resolved {expected} uid=10009" in client.splitlines()
                    and "user 0 unlocked=true" in client and not (case / "logs/activity-probe.stdout").exists(),
                    "unexpected visual component, user or premature launch")
        require(custody(store) == initial, "owner changed")
        if previous == secure.read_bytes():
            return
    raise RuntimeError("unstable user defaults")


def reopen(path, store):
    initial = custody(store)
    logs = session(path, store)
    require(custody(store) == initial and "node=2 method=3 status=0" not in
            (logs / "keystore.stderr").read_text(), "replaced protector")
    CHECK(logs / "activation.jsonl", "normal", True, "direct")


def pair(path):
    path.mkdir()
    names = ["b", "public3"]
    owners = [custody(WORK / ("m05-close-" + name)) for name in names]
    require(all(a != b for a, b in zip(*owners)), "shared environment identity")

    def launch(name):
        output = command(path / name, [ROOT / "target/release/aether", "activity", "open",
                                       name, APK / "activity-probe.apk"])
        logs, = re.findall(r"^evidência (.+)$", output, re.M)
        trace = ROOT / logs / "activation.jsonl"
        CHECK(trace, "normal", True, "direct")
        events = {e["event"]: e["monotonic_ns"] for e in map(json.loads, trace.read_text().splitlines())}
        return events["activity.spawn"], events["session.stop.requested"]

    with ThreadPoolExecutor(2) as pool:
        intervals = list(pool.map(launch, names))
    require(max(a for a, _ in intervals) < min(b for _, b in intervals), "no overlap")
    require(owners == [custody(WORK / ("m05-close-" + n)) for n in names], "changed owner")


OFFLINE = {
    "counter_memory_test": ("Memória", "Amostras por processo e intervalo estável"),
    "worker_inventory_test": ("Sessão", "Workers, memória e procedência das amostras"),
    "session_shutdown_test": ("Sessão", "Gate OUT, prazo e drenagem do encerramento"),
    "service_consumers_test": ("Binder", "Consumidores, ofertas e primeiros despachos"),
    "counter_clicks_test": ("Entrada", "Correlação dos gestos e recibos do Counter"),
    "counter_board_test": ("Desempenho", "Diagramas e procedência das evidências"),
    "service_inventory_test": ("SystemServer", "Fases, callbacks e gerações Binder"),
    "graphics_profile_test": ("Desempenho", "Hierarquia de fases e relógios Metal"),
    "package_cache_test": ("PackageManager", "Elegibilidade do cache do perfil assinado"),
    "host_readiness_test": ("Sessão", "Identidade e sinais de prontidão do macOS"),
    "activation-report-test": ("Ativação", "Contadores e intervalos"),
    "activity-events-test": ("Activity", "Sete eventos em ordem"),
    "activity-shutdown-test": ("Sessão", "Revogação e encerramento"),
    "application_profile_test": ("Activity", "Tempo exclusivo"),
    "environment_identity_test": ("Ambiente", "Identidade e prontidão"),
    "home-report-test": ("HOME", "Relatório de ativação"),
    "home_campaign_test": ("HOME", "Ordem e contabilização"),
    "property_timeout_test": ("Propriedades", "Prazos"),
    "startup_lab_test": ("Inicialização", "Relógios e supervisão"),
    "storage_overlap_test": ("Armazenamento", "Concorrência"),
    "vold-inventory": ("IVold", "Inventário e políticas"),
    "hosted_launch_test": ("CLI", "Sessão pública e filtros de log"),
}


def external(name, component, title, *args):
    return Case(name, component, title, lambda path: command(path, args))


def install_visual(path, name, digest, key, *, flags=FLAGS):
    # Exclusive volumes. A failed session is evidence, never input for a retry.
    store = WORK / f"m06-{name}-{key}"
    output = command(path, ["sh", HERE / "session-companions.sh", store, BOUNDARY, "provision",
                            ESSENTIALS / "probes/visual/ref-m05-close4", digest], flags)
    entry, = re.findall(r"^target/differential/aet-030-window-manager-verified-[0-9a-f]{8}$", output, re.M)
    logs = ROOT / entry
    package = "dev.aether.probes." + name
    require("PackageInstaller committed " + package in (logs / "installer.stdout").read_text().splitlines(),
            "missing package confirmation")
    apk, = (store / "data/app").glob(f"~~*/{package}-*/base.apk")
    require(not apk.is_symlink() and hashlib.sha256(apk.read_bytes()).hexdigest() == digest
            and not (logs / "activity-probe.stdout").exists(), "invalid installed fixture")
    return logs


def matrix(groups, key, hold=0):
    require(groups <= {"local", "host", "custody", "baseline", "sandbox", "reset", "pair", "graphics", "visual-install"}, "unknown group")
    plan = []
    python = sys.executable
    if "visual-install" in groups:
        plan.append([external("visual-client", "M06 › Instalação", "Cliente PackageInstaller",
                              "sh", ROOT / "tests/fixtures/framework-probe/build-direct.sh", "visual"),
                     external("visual-pins", "M06 › Instalação", "Assinaturas, payload e negativas",
                              python, HERE / "visual_identity_test.py")])
        for line in (ROOT / "tests/fixtures/visual-probes/signed.lock").read_text().splitlines():
            digest, file = line.split()
            name = Path(file).stem
            plan.append([Case("install-" + name, "M06 › Instalação", name.capitalize(),
                              lambda path, n=name, d=digest: install_visual(path, n, d, key),
                              ("visual-client", "visual-pins"))])
            plan.append([Case("prepare-" + name, "M06 › Usuário", name.capitalize(),
                              lambda path, n=name, d=digest: prepare(path, WORK / f"m06-{n}-{key}",
                                                                     ESSENTIALS / "probes/visual/ref-m05-close4", d),
                              ("install-" + name,))])
    if "graphics" in groups:
        plan.append([Group("M06", (
            external("hello", "AppKit", "Janela com referência Hello do AVD", python, HERE / "hello-surface.py",
                     *([] if not hold else ["--hold", str(hold)])),
            external("buffers", "IOSurface", "Buffer e sincronização do host", "sh", HERE / "graphics-buffer-macos.sh"),
        ))])
    if "local" in groups:
        parallel = [external(name, component, title, python, HERE / (name + ".py"))
                    for name, (component, title) in OFFLINE.items()]
        parallel.extend([
            external("panel", "Lote", "Árvore, navegação e logs", python, ROOT / "tests/support/test_batch_view.py"),
            external("runner", "Lote", "Falha, bloqueio e paralelismo", python, ROOT / "tests/support/test_batch.py"),
            external("audio", "Áudio", "Erros sem saída física", python, HERE / "audio-none-test.py",
                     ROOT / "tasks/evidencias/130-window"),
            external("format", "Rust", "Formatação", "cargo", "fmt", "--check"),
            external("policy", "Keystore", "Política Binder", python, HERE / "keystore-policy.py"),
            external("native", "Sandbox", "Recursos do host", python, HERE / "host/resource_profile.py"),
        ])
        plan.append([Group("Local", tuple(parallel))])
        plan.append([external("unit", "Rust", "Unidades com Keystore", "cargo", "test", "--locked",
                              "--features", "keystore", "--lib", "--no-fail-fast")])
        plan.append([external("lint", "Rust", "Clippy", "cargo", "clippy", "--locked", "--features",
                              "keystore", "--all-targets", "--", "-D", "warnings")])
    if groups - {"local", "baseline", "graphics", "visual-install"}:
        plan.append([Case("apk", "APK", "Hash da fixture", lambda p: require(
            hashlib.sha256((APK / "activity-probe.apk").read_bytes()).hexdigest() == DIGEST, "unexpected fixture")),
            external("worker", "ART", "Build do worker", "cargo", "test", "--release", "--locked",
                     "--no-default-features", "--features", "keystore", "--test", "differential",
                     "--no-run", "--message-format=json")])
    store = ESSENTIALS / "volumes/m05-close-b"
    needs = ("worker", "apk")
    if groups & {"host", "reset"}:
        plan.extend([[Case("reset-denied", "IVold", "Reset sem suporte", lambda p: reset(p, store, False), needs)],
                     [Case("reset-restored", "IVold", "Restaurar sem readmitir", lambda p: reset(p, store, True), needs)],
                     [Case("reactivation", "Activity", "Nova admissão", lambda p: reopen(p, store), needs)]])
    if groups & {"host", "sandbox"}:
        plan.append([Case("sandbox", "Sandbox", "Worker do APK", lambda p: sandbox(p, store), needs)])
    if "custody" in groups:
        fresh = WORK / ("m05-interrupt-" + key)
        for action, title in [(interrupt, "Interrupção da gravação"), (recover, "Recuperação da instalação"),
                              (prepare, "Estabilidade do usuário"), (reopen, "Reabrir com o mesmo protetor")]:
            plan.append([Case(action.__name__, "Keystore", title, lambda p, f=action: f(p, fresh), needs)])
            needs = (action.__name__,)
    if groups & {"host", "pair"}:
        plan.append([external("binary", "CLI", "Build com Keystore", "cargo", "build", "--release",
                              "--locked", "--features", "keystore")])
        plan.append([Case("parallel", "Ambiente", "Mesmo APK em duas sessões", pair, ("binary", "worker", "apk"))])
    if "baseline" in groups:
        plan.append([external("M00", "M00", "Regressão integral", "env", "CARGO_BUILD_JOBS=1", "tests/verify.sh")])
    return plan


def main():
    from source_watch import RetainedInputs, affected, sources, stamp, watch
    cache = RetainedInputs()
    worker = None

    def inputs(name):
        if name == "apk":
            return [APK / "activity-probe.apk"]
        if name == "worker" and worker:
            return [worker, *(p for p in sources() if p.suffix != ".py")]
        return []
    parser = argparse.ArgumentParser(prog="aether test", allow_abbrev=False)
    parser.add_argument("--only", action="append", default=[], metavar="CASE")
    parser.add_argument("--watch", action="store_true")
    parser.add_argument("--hold", type=int, metavar="SEGUNDOS",
                        help="manter a janela de graphics aberta por 1 a 300 segundos")
    parser.add_argument("groups", nargs="*")
    options = parser.parse_intermixed_args()
    groups = set(options.groups)
    watching = options.watch
    if watching and options.only:
        parser.error("--only and --watch use different selection policies")
    if options.hold is not None and ("graphics" not in groups or not 1 <= options.hold <= 300):
        parser.error("use aether test graphics --hold SEGUNDOS (1 a 300)")
    if options.hold is None and groups == {"graphics"} and not watching and sys.stdout.isatty():
        options.hold = 15
    if options.hold:
        print(f"Hello · referência Android · até {options.hold} s · feche a janela para terminar antes", flush=True)
    if not groups:
        groups = {"local"} if watching else {"local", "host", "custody", "baseline"}

    def execute(failed):
        nonlocal worker
        key = uuid.uuid4().hex[:10]
        group = "m00" if groups == {"baseline"} else ("m06" if groups <= {"graphics", "visual-install"} else "m05")
        results = suite_store.destination(WORK, group, key)
        plan = matrix(groups, key, options.hold)
        numbers = identifiers(plan)
        if options.only:
            selected = set(options.only)
            if selected.difference(numbers):
                parser.error("unknown case in selected groups")
            # This stateful reset sequence shares a volume and must remain ordered.
            if selected & {"reset-denied", "reset-restored", "reactivation"}:
                selected.update(("reset-denied", "reset-restored", "reactivation"))
            plan, _ = affected(plan, selected, lambda _: False)
        reused = set()
        before = {}
        if watching and groups - {"local", "baseline", "graphics", "visual-install"}:
            plan, reused = affected(plan, failed, lambda n: cache.unchanged(n, inputs(n)))
            if reused:
                print("REUSED ·", ", ".join(sorted(reused)), flush=True)
            for name in ("apk", "worker"):
                if name in reused:
                    continue
                try:
                    files = inputs(name) if name == "apk" else [p for p in sources() if p.suffix != ".py"]
                    before[name] = {p: stamp(p) for p in files}
                except OSError:
                    pass
        run(plan, results, numbers=numbers)
        if reused:
            (results / "reused.json").write_text(json.dumps(sorted(reused)))
        rows = list(map(json.loads, (results / "results.jsonl").read_text().splitlines()))
        if watching:
            for row in rows:
                if row["status"] == "APPROVED" and row["name"] in ("apk", "worker"):
                    if row["name"] == "worker":
                        stream = (results / "worker/stdout.log").read_text().splitlines()
                        worker = next(Path(r["executable"]) for r in map(json.loads, stream)
                                      if r.get("executable") and r["target"]["name"] == "differential")
                    name = row["name"]
                    cache.saved.pop(name, None)
                    try:
                        files = inputs(name)
                        check = files[1:] if name == "worker" else files
                        snapshot = {p: stamp(p) for p in files}
                        if before.get(name) == {p: snapshot[p] for p in check}:
                            cache.saved[name] = snapshot
                    except OSError:
                        pass
        return {row["name"] for row in rows if row["status"] != "APPROVED"}

    if watching:
        try:
            watch(execute, [APK / "activity-probe.apk"] if groups - {"local", "baseline", "graphics", "visual-install"} else [])
        except KeyboardInterrupt:
            return 130
    return int(bool(execute(set())))


if __name__ == "__main__":
    sys.exit(main())
