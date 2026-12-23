"""M06 cases share the batch scheduler, Dashboard journal and hosted supervisor."""
import argparse
import hashlib
import json
import re
import sys
import uuid

from m05_suite import ESSENTIALS, HERE, ROOT, WORK, Case, Group, command, external, identifiers, matrix, require, run
import suite_store
from batch import Blocked, flatten
from source_watch import affected
from visual_cohort import exercise, pair
from visual_metrics import require_cleanup, summarize, verify_owner
from visual_regions import compare

CLI = ROOT / "target/release/aether"
MAC = ROOT / "src/platforms/macos"
PROBES = ROOT / "tests/fixtures/graphics-buffer"
VOLUMES = {
    "hello": "m06-hello-ba0a56b8ac",
    "counter": "m06-counter-ba0a56b8ac",
    "input": "m06-input-230977eed0",
    "layout": "m06-layout-5a03477127",
    "second": "m06-counter-06653d3d0f",
}


def volume(path, key):
    name = VOLUMES[key]
    folder = WORK / name
    app = name.split("-")[1]
    package = "dev.aether.probes." + app
    path.mkdir()
    if not folder.is_dir():
        raise Blocked("instalação ausente " + name)
    require(folder.resolve() == folder and (folder / "identity").lstat().st_size == 16
            and not (folder / "identity").is_symlink(), "unsafe environment")
    entries = list((folder / "data/app").glob(f"~~*/{package}-*/base.apk"))
    require(len(entries) == 1 and entries[0].resolve() == entries[0], "ambiguous or linked base APK")
    expected, = [line.split()[0] for line in (ROOT / "tests/fixtures/visual-probes/signed.lock").read_text().splitlines()
                 if line.split()[1] == app + ".apk"]
    for apk in [entries[0], ESSENTIALS / "probes/visual/ref-m05-close4" / (app + ".apk")]:
        require(apk.is_file() and not apk.is_symlink() and apk.stat().st_size <= 16 * 1024**2
                and hashlib.sha256(apk.read_bytes()).hexdigest() == expected, "fixture or installed hash changed")
    (path / "installed.json").write_text(json.dumps(dict(volume=name, package=package, digest=expected)))


def check_shell_calls(shell):
    # binder-first alone cannot distinguish a repeated probe from a recheck.
    # Confirm both the actual proxies and each transaction of the launch
    # client, which is Rust since AET-135 and runs no Android VM.
    require("libaether_framework" not in shell and "Java code calling transact" not in shell,
            "launch client started a VM")
    descriptor = 0x5f4e5446
    calls = [tuple(map(int, call)) for call in re.findall(r"^shell reply handle=(\d+) code=(\d+)$", shell, re.M)]
    require([code for _, code in calls] == [descriptor, descriptor, 169, 11, 114, 11, 169, 140],
            "missing identity or unlock check, redundant preflight or early launch")
    pm, am = calls[0][0], calls[1][0]
    require(pm != am and [proxy for proxy, _ in calls[2:]] == [pm, pm, am, pm, pm, am],
            "unexpected PM or AMS proxy switch")


def verify_writer_return(session):
    lines = (session / "managed.stdout").read_text(errors="replace").splitlines()
    writer, drained = "headless: package writer returned", "headless: package queue drained"
    require(lines.count(writer) == lines.count(drained) == 1 and lines.index(writer) < lines.index(drained),
            "package queue acknowledged without writer barrier")


def verify_setup_profile(session):
    events = [json.loads(line)["event"] for line in (session / "activation.jsonl").read_text().splitlines()]
    order = ["user.setup.control", "package.offers.observed", "shell.spawn", "package.binder.acquired",
             "storage.dispatch.available", "direct.request", "storage.handler.ready",
             "activity.idle.confirmed", "user.unlock.observed", "shell.wait.end",
             "managed.services.observed", "user.setup", "package.drained", "user.login.committed"]
    require([event for event in events if event in order] == order, "setup acquisition order")
    require(not any(event.startswith(("core.visual.", "activity.spawn", "worker.allocator.")) for event in events)
            and not any((session / name).exists() for name in
                        ("preview.stdout", "graphics-allocator.stdout", "activity-probe.stdout")),
            "application resources allocated during setup")
    trace = (session / "managed.stderr").read_text(errors="replace")
    require("CameraServiceProxy" not in trace, "camera proxy during provisioning")
    shell = (session / "installer.stderr").read_text(errors="replace")
    calls = re.findall(r"Java code calling transact on (0x[0-9a-f]+) .* with code (\d+)$", shell, re.M)
    require([int(code) for _, code in calls] == [169, 11, 11, 114, 114, 11, 169],
            "unexpected provisioning transaction")
    pm, am = calls[0][0], calls[3][0]
    require(pm != am and [proxy for proxy, _ in calls] == [pm, pm, pm, am, am, pm, pm],
            "provisioning proxy changed")


def temporary_launch(path):
    apk = ESSENTIALS / "probes/visual/ref-m05-close4/counter.apk"
    before = set(WORK.glob("temporary-*"))
    output = command(path, [CLI, "run", apk, "-l", "--hold", "1"])
    require(not set(WORK.glob("temporary-*")) - before, "temporary volume left after launch")
    result = verify_temporary(output, WORK)
    for name in result["sessions"]:
        trace = (WORK / name / "managed.stderr").read_text(errors="replace")
        require("recovery-index: mapped shared bytes=32768" in trace
                and "recovery-index: rejected" not in trace
                and "mmap(/data/system/recoverablekeystore.db-shm)" not in trace
                and "Failed to open database '/data/system/recoverablekeystore.db'" not in trace
                and "CleanupManager.verifyKnownUsers(" not in trace,
                "recovery database verification failed")
    # Keep historical replay independent of the current product choice.
    for session in result["sessions"][1:]:
        verify_writer_return(WORK / session)
    for session in result["sessions"][1:-1]:
        verify_setup_profile(WORK / session)
    install = WORK / result["sessions"][0]
    events = [json.loads(line)["event"] for line in (install / "activation.jsonl").read_text().splitlines()]
    required = ["install.media_metrics.disabled", "audio.prepare", "audio.registered"]
    require([event for event in events if event in required] == required
            and not {"audio.delayed", "activity.spawn", "core.visual.dispatch"}.intersection(events),
            "unexpected install activation sequence")
    log = (install / "managed.stderr").read_text(errors="replace")
    elapsed = re.findall(r"StartAudioService took to complete: (\d+)ms", log)
    require(len(elapsed) == 1 and "Waiting for service 'media.metrics'" not in log
            and 'Access denied finding property "media.metrics.enabled"' not in log
            and "AudioSystem: getService: waiting for media.audio_" not in log,
            "unexpected audio lookup during install")
    result["install_audio_ms"] = int(elapsed[0])
    (path / "temporary.json").write_text(json.dumps(result))


def verify_temporary(output, directory):
    """Replay the same verdict after suite_store has collected the sessions."""
    logs = re.findall(r"^evidência (.+)$", output, re.M)
    require(3 <= len(logs) <= 5 and len(set(logs)) == len(logs), "unexpected provisioning sessions")
    sessions = []
    for log in logs:
        require(re.fullmatch(re.escape(str(WORK)) + r"/activity-[a-f0-9]{32}", log), "unknown session")
        session = directory / log.rsplit("/", 1)[-1]
        require(session.is_dir() and not session.is_symlink(), "invalid session")
        sessions.append(session)
    install, *setup, launch = sessions
    require("PackageInstaller committed dev.aether.probes.counter" in (install / "installer.stdout").read_text(),
            "missing temporary install")
    for session in setup:
        events = [json.loads(line)["event"] for line in (session / "activation.jsonl").read_text().splitlines()]
        require(events.count("user.setup") == 1 and "activity.spawn" not in events
                and "core.visual.dispatch" not in events and "user.login.committed" in events
                and "direct: provisioned user without application launch" in (session / "installer.stdout").read_text(),
                "setup must commit without launch")
    check_shell_calls((launch / "installer.stderr").read_text(errors="replace"))
    metrics = summarize(launch)
    require_cleanup(metrics)
    verify_owner(metrics, (launch / "preview.stdout").read_text(), (launch / "managed.stdout").read_text())
    require(metrics["presentations"] > 0, "missing temporary presentation")
    return dict(sessions=[s.name for s in sessions], metrics=metrics)


def public_launch(path, *, hold=3):
    installation = ESSENTIALS / "apps/installed-dev.aether.probes.counter"
    if not installation.is_dir():
        raise Blocked("Counter não instalado pela CLI")
    output = command(path, [CLI, "run", "dev.aether.probes.counter", "-l", "--hold", str(hold)])
    log, = re.findall(r"^evidência (.+)$", output, re.M)
    require(re.fullmatch(re.escape(str(WORK)) + r"/activity-[a-f0-9]{32}", log), "unknown session")
    session = WORK / log.split("/")[-1]
    verify_writer_return(session)
    import runpy
    checks = runpy.run_path(str(HERE / "binder-domain.py"))
    trace = (session / "managed.stderr").read_text(errors="replace")
    boundary = "D SystemServerTiming: UpdateWatchdogTimeout"
    checks["check_display_order"](trace)
    checks["verify_service_evidence"](trace, boundary)
    require(boundary in trace[trace.index("D SystemServerTiming: SetWindowManagerService"):],
            "watchdog boundary preceded display attachment")
    from graphics_profile import preflight, public_sample
    from visual_ownership import focus_delivery
    authority = (session / "authority.stderr").read_text(errors="replace")
    shell = (session / "installer.stderr").read_text(errors="replace")
    check_shell_calls(shell)
    focus_delivery(authority)
    require("surfaceflinger: bootFinished observed" in authority, "missing upstream boot notification")
    require("StartWindowManagerService" in trace and "CameraServiceProxy" not in trace
            and re.search(r"^binder-offer .* name=window$", authority, re.M)
            and not re.search(r"^binder-offer .* name=media\.camera(?:\.proxy)?$", authority, re.M),
            "unexpected visual product or missing Binder evidence")
    events = list(map(json.loads, (session / "activation.jsonl").read_text().splitlines()))
    require("TextClassificationManagerService" not in trace
            and not re.search(r"^binder-offer .* name=textclassification$", authority, re.M),
            "unused text classifier in signed Counter profile")
    names = [e["event"] for e in events]
    # Every window uses the original renderer (ADR 099). The provider starts
    # once, and only after the app itself asked for EGL.
    renderer = ("activity.authorized", "angle.pending", "activity.spawn", "angle.request",
                "worker.angle-display.started")
    require(tuple(name for name in names if name in renderer) == renderer,
            "renderer started early, twice or never")
    planned, = (e["monotonic_ns"] for e in events if e["event"] == "core.visual.planned")
    require(planned < min(e["monotonic_ns"] for e in events if e["event"].endswith(".started")),
            "workers before QuickCore selection")
    milestones = ("activity.authorized", "core.visual.attached", "core.visual.finish",
                  "core.visual.destroyed", "package.drained", "session.stop.requested")
    require(tuple(e["event"] for e in events if e["event"] in milestones) == milestones,
            "missing or unordered visual ownership or withdrawal")
    profile = public_sample(session)
    require(profile["request_to_metal_ms"] >= profile["ms"]["metal.presented"],
            "missing installed request origin")
    preflight(events, dispatch=True, unlock=True, coupled=True, binder=True, offers=True, independent=True)
    require(re.findall(r"^user 0 unlocked=(\w+) queries=(\d+) ", (session / "installer.stdout").read_text(), re.M)
            == [("true", "1")], "visual unlock must use a single authoritative recheck")
    metrics = summarize(session)
    require_cleanup(metrics)
    trace = (session / "preview.stdout").read_text()
    verify_owner(metrics, trace, (session / "managed.stdout").read_text())
    require(profile.get("window_hidden_ms", -1) >= 0
            and trace.index("window_hidden_ms=") < trace.index("window focus acquired")
            and trace.index("window_prepare_ms=") < trace.index("presented=")
            and "pointer id=" not in trace and not (session / "clicks").exists(),
            "late window, premature focus or fixture in hosted presenter")
    require(metrics["presentations"] > 0 and "drawable evidence=" not in trace
            and not (session / "visual-preview").exists(), "production presenter")
    (path / "public.json").write_text(json.dumps(dict(session=session.name, metrics=metrics)))


def region_check(path, key, *, archive=None):
    path.mkdir()
    source = (archive or path.parent) / ("v6-" + key)
    with (path / "regions.jsonl").open("x") as output:
        compare(path.parent / "v6-regions" / "compare", source, output)
    rows = list(map(json.loads, (path / "regions.jsonl").read_text().splitlines()))
    require(rows, "no pixel comparison")
    for row in rows:
        for zone, values in row["regions"].items():
            if zone == "outside":
                continue
            # Compare visible contrast and positioning separately from exact
            # RGB deltas. Preserve every measured difference in regions.jsonl.
            ref, actual = values["referenceDark"], values["hostedDark"]
            require(ref and actual and .65 <= actual / ref <= 1.35, f"{zone}: missing or clipped ink")
            limits = [abs(a-b) for a, b in zip(values["referenceBounds"], values["hostedBounds"], strict=True)]
            require(max(limits) <= 12, f"{zone}: divergent text bounds {limits}")


def measurements(path, key):
    path.mkdir()
    row = json.loads((path.parent / ("v6-" + key) / "summary.json").read_text())
    metrics = row["metrics"]
    require(row["first_observed_s"] > 0 and metrics["sampled_workers"] > 0
            and metrics["largest_worker_mib"] > 0 and metrics["sampled_cpu_ms"] > 0
            and metrics["sampled_idle_wakeups"] >= 0, "incomplete worker samples")
    (path / "metrics.json").write_text(json.dumps(dict(
        session=row["session"], first_observed_s=row["first_observed_s"], **metrics), indent=2))


def native_cases():
    # One Rust build and run. Derive group verdicts from named individual
    # results even when a sibling failed. A missing case can never pass.
    cases = (case for group in matrix({"local"}, "m06") for case in flatten(group))
    yield [next(case for case in cases if case.name == "unit")]


def rust_case(path, required):
    results = path.parent / "unit/stdout.log"
    if not results.is_file():
        raise Blocked("resultados do libtest indisponíveis")
    path.mkdir()
    rows = results.read_text(errors="replace").splitlines()
    for key in required:
        matches = [line for line in rows if line.startswith("test ") and "::" + key + " ... " in line]
        if not matches:
            raise Blocked("caso Rust ausente " + key)
        with (path / "cases.log").open("a") as stream:
            print(*matches, sep="\n", file=stream)
        require(len(matches) == 1 and matches[0].endswith(" ... ok"), key)


def plan():
    python = sys.executable
    builds = [
        Case("v6-regions", "Visual Probe", "Compilar comparador de regiões",
             lambda p: command(p, ["xcrun", "swiftc", "-O", "-warnings-as-errors",
                                    PROBES / "compare_regions.swift", "-o", p / "compare"])),
        Case("v6-metal-build", "Apresentação", "Compilar controles do apresentador",
             lambda p: command(p, ["xcrun", "swiftc", "-parse-as-library", "-warnings-as-errors",
                                    "-D", "AETHER_WINDOW_CHECKS", "-import-objc-header", MAC / "frame_reader.h",
                                    MAC / "android_window.swift", PROBES / "window_checks.swift", "-o", p / "checks"])),
    ]
    yield [Group("M06", tuple(builds))]
    yield [Group("M06", (
        Case("v6-metal", "Buffers e sincronização", "GPU, recibos tardios e duas escalas",
             lambda p: command(p, [p.parent / "v6-metal-build/checks"]), ("v6-metal-build",)),
        Case("v6-composition", "Composição", "RGBX, RGBA pré-multiplicado, escurecimento e retirada",
             lambda p: command(p, [p.parent / "v6-metal-build/checks", "--composition"]), ("v6-metal-build",)),
        Case("v6-resize", "Redimensionamento", "Arraste rápido, retorno e bordas sem iniciar Android",
             lambda p: command(p, [p.parent / "v6-metal-build/checks", "--resize"]), ("v6-metal-build",)),
        external("v6-native", "Superfícies", "IOSurface, Metal, direitos e descritores",
                 "sh", HERE / "graphics-buffer-macos.sh"),
        external("v6-ownership", "Composição", "Recibos e gerações adulterados",
                 python, HERE / "visual_ownership_test.py"),
        external("v6-policy", "Autorização", "Assinaturas, identidade, revogação e saturação",
                 python, HERE / "visual_identity_test.py"),
        external("v6-cli", "CLI", "Perfil público e diagnóstico", python, HERE / "hosted_launch_test.py"),
        external("v6-dashboard", "Executor", "Seleção no Dashboard", python, ROOT / "tests/support/dashboard/control_test.py"),
    ))]
    yield [Group("M06 › Instalações", tuple(Case("v6-store-" + key, key, "Volume privado e base assinada",
           lambda p, k=key: volume(p, k)) for key in VOLUMES))]
    yield from native_cases()
    units = {
        "grant": ("Core e QGK", ["admission_binds_both_owner_and_open_directory", "reservation_is_released_on_drop",
                                  "visual_plan_is_generation_package_and_mode_scoped",
                                  "visual_storage_requires_matching_ce_de_and_installed_code",
                                  "invalid_installation_is_refused_before_android",
                                  "cancelled_visual_plan_grants_nothing"]),
        "shared": ("Concorrência", ["display_tokens_and_consumer_channels_are_scoped_to_the_admitted_session",
                                    "receiver_close_and_session_revocation_leave_another_session_active"]),
        "focus": ("Entrada e foco", ["focus_lookup_requires_a_live_request_and_ack",
                                    "equal_window_contents_do_not_transfer_an_ack_between_generations",
                                    "stale_or_ambiguous_targets_cannot_inherit_focus",
                                    "input_waits_only_for_the_exact_scene_and_listener_update",
                                    "resize_in_the_scene_publication_turn_waits_for_its_own_ack",
                                    "keyboard_requires_ordered_key_pairs_and_preserves_shift"]),
        "producer": ("Isolamento", ["producer_context_cannot_be_transferred_between_packages",
                                    "graphics_producer_is_bound_to_live_buffer_layer_and_window_identity",
                                    "revocation_is_local_even_with_identical_layer_and_owner_numbers"]),
        "buffer": ("Buffers e sincronização", ["visual_credit_waits_for_the_last_reference_and_home_stays_cumulative",
                                              "allocation_owns_one_descriptor_until_last_frame_retires",
                                              "finish_waits_for_admitted_frames_and_is_delivered_once",
                                              "only_a_complete_matching_receipt_can_advance_the_display"]),
        "panel": ("Composição", ["panel_requires_live_matching_producer_above_latched_input",
                                 "a_popup_cannot_inherit_or_request_keyboard_focus"]),
        "out": ("Encerramento e liberação", ["preview_is_single_use_and_cannot_cross_a_display_generation",
                                           "independent_clients_cannot_recycle_a_revoked_connection"]),
    }
    yield [Group("M06", tuple(Case("v6-" + key, component, "Contratos Rust",
           lambda p, names=names: rust_case(p, names)) for key, (component, names) in units.items()))]
    yield [external("v6-build", "M06 › CLI", "Preparar executável e apresentador",
                    "cargo", "build", "--release", "--locked", "--features", "keystore")]
    yield [Case("v6-public", "M06 › CLI", "Counter instalado pelo package ID", public_launch, ("v6-build",))]
    for key, name, group in [("hello", "hello", "Janelas e apresentação"), ("counter", "counter", "Entrada e foco"),
                             ("input", "input", "Composição"), ("keyboard", "input", "Entrada e foco"),
                             ("layout", "layout", "Redimensionamento"), ("early", "hello", "Encerramento")]:
        yield [Case("v6-" + key, "M06 › " + group + " › " + name.capitalize(), {
            "hello": "Primeiro drawable", "counter": "Três cliques e conteúdo",
            "input": "Seleção, painel e atalhos", "keyboard": "Digitação, símbolos e setas",
            "layout": "Cancelamento, três formatos e linha 24", "early": "Fechar antes do recibo",
        }[key], lambda p, n=name, k=key: exercise(p, n, VOLUMES[n], early_close=k == "early", keyboard=k == "keyboard"),
             ("v6-build", "v6-policy", "v6-store-" + name))]
    for key in ["hello", "counter", "input", "keyboard", "layout"]:
        yield [Case("v6-pixels-" + key, "M06 › Visual Probe › " + key, "Regiões, cores e limites",
                    lambda p, k=key: region_check(p, k), ("v6-" + key, "v6-regions")),
               Case("v6-metrics-" + key, "M06 › Desempenho", key + " · abertura e recursos",
                    lambda p, k=key: measurements(p, k), ("v6-" + key,))]
    for key, other, lose in [("same", "second", False), ("distinct", "layout", False),
                             ("loss", "second", True), ("loss-distinct", "layout", True)]:
        yield [Case("v6-" + key, "M06 › " + ("Recuperação de falhas" if lose else "Multi-instance"),
                    "Counter + " + ("Counter" if other == "second" else "Layout"),
                    lambda p, b=other, failure=lose: pair(p, VOLUMES["counter"], VOLUMES[b], lose=failure),
                    ("v6-build", "v6-policy", "v6-store-counter", "v6-store-" + other))]
    yield [Case("v6-temporary", "M06 › CLI", "Counter por caminho · instalar, preparar e liberar",
                temporary_launch, ("v6-build",))]


def select(cases, names):
    selected = set(names)
    if not selected or selected.difference(identifiers(cases)):
        raise ValueError("unknown or empty M06 selection")
    # Include downstream evidence for changed producers, then prerequisites.
    for group in cases:
        for case in flatten(group):
            if selected.intersection(case.needs):
                selected.add(case.name)
    if selected & {"v6-grant", "v6-shared", "v6-focus", "v6-producer", "v6-buffer", "v6-panel", "v6-out"}:
        selected.add("unit")
    return affected(cases, selected, lambda _: False)[0]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(prog="aether test m06", allow_abbrev=False)
    selection = parser.add_mutually_exclusive_group()
    selection.add_argument("--failed", action="store_true")
    selection.add_argument("--only", action="append", default=[])
    parser.add_argument("--list", action="store_true")
    args = parser.parse_args()
    cases = list(plan())
    numbers = identifiers(cases)
    if args.failed:
        args.only = suite_store.failures(WORK)
        if not args.only:
            print("Nenhuma falha ou bloqueio em lote M06 disponível", file=sys.stderr)
            sys.exit(0)
    if args.only:
        try:
            cases = select(cases, args.only)
        except ValueError as exc:
            parser.error(str(exc))
    if args.list:
        for cohort in cases:
            for item in flatten(cohort):
                print(item.name, item.component, item.contract, *item.needs, sep="\t")
        sys.exit(0)
    sys.exit(run(cases, suite_store.destination(WORK, "m06", uuid.uuid4().hex[:10]), numbers=numbers, workers=2))
