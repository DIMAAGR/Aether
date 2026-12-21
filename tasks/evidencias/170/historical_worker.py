"""Directed step-6 checks using the already provisioned own M05 fixtures."""
import argparse
import hashlib
import secrets
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/differential"))
from m05_suite import APK, BOUNDARY, CHECK, DIGEST, FLAGS, HERE, WORK, command, custody
from batch import Blocked, Case, run
import suite_store

HOME = WORK / "home-ab-119"
HOME_SHA = "f560e6d9c79dd9b91f4dd333bb7ae1a65dab85c9d5b26221fabc4aa5e26001ae"


def check_profile(path, name, profile):
    lines = (path / f"{name}.stdout").read_text().splitlines()
    specialization = f"art: historical profile={profile} target=35 disabled=[166236554]"
    entry = "framework: entering upstream ActivityThread.main"
    if lines.count(specialization) != 1 or lines.count(entry) != 1 or lines.index(specialization) >= lines.index(entry):
        raise ValueError(f"missing specialization before ActivityThread in {name}")


def collect(path, mode, capture_scene=False, first_use=False):
    own_home = mode in ("window", "transient")
    storage_control = mode in ("reset-denied", "restored")
    launch_mode = "direct" if storage_control else mode
    expected = 1 if mode == "reset-denied" else 0
    store, client = (HOME / "volume", HOME / "client") if own_home else (WORK / "m05-close-b", APK)
    if not (store / "data").is_dir() or not (client / "activity-probe.apk").is_file():
        raise Blocked("missing prepared own fixture volume")
    if hashlib.sha256((client / "activity-probe.apk").read_bytes()).hexdigest() != DIGEST:
        raise ValueError("unexpected Activity Probe")
    if own_home and hashlib.sha256((client / "home.apk").read_bytes()).hexdigest() != HOME_SHA:
        raise ValueError("unexpected Home Probe")
    before = custody(store)
    flags = FLAGS + (("HOME_PROFILE",) if own_home else ()) + (("FIRST_USE",) if first_use else ())
    if storage_control:
        flags += ("LATE_RESET",)
        if mode == "restored":
            flags += ("RESTORE_RESET",)
        (path.parent / ".keep").write_text("AET-170 · controle de armazenamento histórico autenticado\n")
    argv = [sys.executable, HERE / "binder-domain.py",
            *(ROOT / "src/core/app/activity.args").read_text().split(),
            "--logs", path / "logs", "--reopen-users", "--keystore", "reopen",
            "--user-store", store, "--window-manager-boundary", BOUNDARY,
            "--launch-mode", launch_mode, "--launch-activity", client, DIGEST]
    if capture_scene:
        argv = ["env", "AETHER_TEST_BINDER_CAPTURE=android.ui.ISurfaceComposer:8", *argv]
        (path.parent / ".keep").write_text("AET-170 · referência dirigida de cena histórica\n")
    elif first_use:
        (path.parent / ".keep").write_text("AET-170 · referência dirigida de donos Binder históricos\n")
    command(path, argv, flags, expected=expected)
    if mode == "reset-denied" and "late reset control is never a valid session" not in (path / "stderr.log").read_text():
        raise ValueError("unexpected reset failure")
    if custody(store) != before:
        raise ValueError("fixture volume custody changed")
    logs = path / "logs"
    locked_transient = mode == "transient" and not (logs / "activity-probe.stdout").exists()
    if not locked_transient:
        check_profile(logs, "activity-probe", "probe-app")
    if own_home:
        check_profile(logs, "home-probe", "home-app")
    elif mode == "event":
        check_profile(logs, "android-ui", "system-ui")
    lifecycle = {"reset-denied": "reset", "restored": "restore"}.get(
        mode, "transient" if locked_transient else "normal")
    CHECK(logs / "activation.jsonl", lifecycle, True, "original" if mode == "event" else launch_mode)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", action="append", choices=("direct", "event", "window", "transient", "reset-denied", "restored"))
    parser.add_argument("--capture-scene", action="store_true", help="pin original managed scene transactions")
    parser.add_argument("--first-use", action="store_true", help="pin original Binder offers and first dispatch")
    args = parser.parse_args()
    directory = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    cases = [[Case(mode, "AET-170", mode + " · especialização ART histórica",
                   lambda path, mode=mode: collect(path, mode, args.capture_scene, args.first_use))]
             for mode in dict.fromkeys(args.case or ("direct", "event", "window"))]
    return run(cases, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
