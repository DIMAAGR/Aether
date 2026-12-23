"""Run one presenter script against an app installed in a disposable HOME.

app_flow.py <audit aether> <apk> <script> <output directory> [--language TAG]
The audit presenter taps, waits and takes snapshots (see script steps in
android_window.swift). Snapshots land in the output directory. A fatal line
or an unfinished script fails the flow even when the exit code is 0 (ADR 084).
Taps need the focused window: each launch waits until nobody has used the Mac
for --idle seconds, and a flow the user interrupts is repeated, up to four
times, and never counted as a result. --language saves TAG
in the application language sheet instead of cancelling it, and then opens the
app a second time to check that the choice survives.
"""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time

from idle import window

FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR|Exception in thread|^Caused by:")
REFUSED = re.compile(r"unanswered|refused|unknown node=|unknown code=")
parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("apk", type=Path)
parser.add_argument("script", type=Path)
parser.add_argument("out", type=Path)
parser.add_argument("--language")
parser.add_argument("--open", type=Path, help="file that answers the open panel")
parser.add_argument("--permission", choices=("allow", "deny"), help="answers every permission prompt")
parser.add_argument("--later", nargs=3, metavar=("SECONDS", "ANSWER", "PERMISSION"), help="choice recorded with the app open, as in Aether Settings")
parser.add_argument("--decide", nargs=2, metavar=("ANSWER", "PERMISSION"), help="choice recorded before the first launch, as in Aether Settings")
parser.add_argument("--save", type=Path, help="file that answers the save panel")
parser.add_argument("--share", action="store_true", help="open the share picker of the Mac for three seconds, without sending anything")
parser.add_argument("--storage", type=Path, help="directory copied into the shared storage before the first launch")
parser.add_argument("--again", type=Path, help="script of every launch after the first")
parser.add_argument("--then", type=Path, help="another APK of the same storage, opened with the --again script after the first app closes")
parser.add_argument("--launcher", action="store_true", help="speak to the Core as the launcher of the app, so the log has its lines")
parser.add_argument("--launches", type=int, default=1)
parser.add_argument("--idle", type=float, default=20)
parser.add_argument("--patience", type=float, default=1800, help="seconds to wait for an idle Mac")
parser.add_argument("--hold", type=int, default=25, help="seconds the window may stay open")
args = parser.parse_args()
args.out.mkdir(parents=True, exist_ok=True)
failed = False
with tempfile.TemporaryDirectory(prefix="aether-flow-") as tmp:
    home = Path(tmp).resolve()
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")}
    env["HOME"] = str(home)
    # Never the volume of a personal installation made from this checkout.
    env["AETHER_AUDIT_OWN_VOLUME"] = "1"
    env.setdefault("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))
    folder = home / "Library/Application Support/Aether/Applications"

    def install(apk):
        before = set(folder.glob("*.aet"))
        subprocess.run([args.cli.resolve(), "install", "--yes", apk.resolve()], env=env, check=True, capture_output=True, timeout=60)
        app, = set(folder.glob("*.aet")) - before
        if args.decide:
            subprocess.run([args.cli.resolve(), "permission", args.decide[0], app.stem, args.decide[1]], env=env, check=True, capture_output=True, timeout=60)
        return app

    apk, app = args.apk, install(args.apk)
    if args.storage:
        shared = home / "Library/Application Support/Aether/Storage"
        shared.mkdir(mode=0o700)
        shutil.copytree(args.storage, shared / "0")
    env["AETHER_APP_SCRIPT"] = str(args.script.resolve())
    if args.launcher:
        env["AETHER_LAUNCHER_PACKAGE"] = app.stem
    if args.language:
        env["AETHER_AUDIT_LANGUAGE"] = args.language
    if args.permission:
        env["AETHER_AUDIT_PERMISSION"] = args.permission
    if args.share:
        env["AETHER_AUDIT_SHARE"] = "show"
    for name, path in (("OPEN", args.open), ("SAVE", args.save)):
        if path:
            env[f"AETHER_AUDIT_{name}"] = str(path.resolve())
    launch = attempts = 0
    while launch < max(args.launches, 2 if args.language or args.again else 1):
        if launch and args.again:
            env["AETHER_APP_SCRIPT"] = str(args.again.resolve())
        if launch and args.then and apk is args.apk:
            apk, app = args.then, install(args.then)
            if args.launcher:
                env["AETHER_LAUNCHER_PACKAGE"] = app.stem
        with window(args.idle, args.patience):
            start = time.monotonic()
            if args.later:
                seconds, answer, permission = args.later
                command = [args.cli.resolve(), "permission", answer, app.stem, permission]
                change = threading.Timer(float(seconds), subprocess.run, [command], {"env": env, "capture_output": True, "timeout": 60})
                change.daemon = True
                change.start()
            try:
                done = subprocess.run([args.cli.resolve(), "run", app, "--regime", "quickcore", "-l", "--hold", str(args.hold)], env=env,
                                      capture_output=True, text=True, errors="replace", timeout=args.hold + 30)
                code, text = done.returncode, done.stdout + done.stderr
            except subprocess.TimeoutExpired as error:
                code, text = "timeout", (error.stdout or b"").decode(errors="replace")
        # The authorities of the session report here, not in the evidence folder.
        (args.out / f"{launch}-cli.log").write_text(text)
        found = re.search(r"activity-[0-9a-f]{32}", text)
        logs = Path("target/differential") / found[0] if found else None
        lines, steps, shots = [], [], []
        if logs and logs.is_dir():
            for name in ("activity-probe.stderr", "authority.stderr"):
                if (logs / name).exists():
                    lines += (logs / name).read_text(errors="replace").splitlines()
            # A launch that failed before its window has no presenter output.
            preview = logs / "preview.stdout"
            preview = preview.read_text(errors="replace").splitlines() if preview.exists() else []
            steps = [l for l in preview if l.startswith(("script", "locale", "web", "revoked", "share", "document", "permission", "settings"))]
            for image in sorted(logs.glob("*-*.png")):
                shots.append(f"{launch}-{image.name}")
                shutil.copy(image, args.out / shots[-1])
        # From an input at the session to the first frame drawn after it on screen.
        queued, waiting, latency = {}, [], []
        for stage, layer, value, ns in re.findall(r"timing (gesture|queued|receipt) layer=(\d+) \w+=(\d+) ns=(\d+)", text):
            ns = int(ns)
            if stage == "gesture":
                waiting.append(ns)
            elif stage == "queued":
                queued[layer, value] = ns
            elif (layer, value) in queued:
                drawn = queued.pop((layer, value))
                latency += [(ns - at) / 1e6 for at in waiting if at < drawn]
                waiting = [at for at in waiting if at >= drawn]
        latency.sort()
        complete = any(l.startswith("script complete ") for l in steps)
        if not complete and any("script failure=focus" in l for l in steps):
            attempts += 1
            print(f"focus lost, attempt {attempts}", flush=True)
            if attempts == 4:
                sys.exit(3)
            continue
        fatal = [l.strip()[:300] for l in lines if FATAL.search(l)]
        failed |= code != 0 or bool(fatal) or not complete
        print(json.dumps(dict(apk=apk.name, launch=launch, exit=code, complete=complete, seconds=round(time.monotonic() - start, 1),
                              evidence=logs and logs.name, fatal=fatal[:6],
                              error=[l for l in text.splitlines() if l.startswith("run:")][-1:] or (text.splitlines()[-4:] if code else []),
                              input_ms={p: round(latency[min(len(latency) - 1, len(latency) * p // 100)], 1) for p in (50, 95)} | {"count": len(latency)} if latency else None,
                              refused=sorted({l.strip()[:220] for l in lines if REFUSED.search(l)})[:12],
                              storage=args.storage and [f"{p.relative_to(shared / '0')} {p.stat().st_size}" for p in sorted((shared / "0").rglob("*")) if p.is_file()],
                              steps=steps[-14:], snapshots=shots), indent=1, ensure_ascii=False))
        launch += 1
sys.exit(failed)
