#!/usr/bin/env python3
"""Run the same Binder ARM64 UAPI control on Android or in an Aether worker."""
import argparse
import hashlib
from pathlib import Path
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PROBE = ROOT / "target/differential/aet-029/uapi/probe"
ORACLE = ("binder-uapi: protocol=8 flags=ok pointers=EINVAL closed=EBADF reopen=ok "
          "looper=ok partial=4 stream-fault=EFAULT receiver=protected duplicate=EBUSY")
PROCESS_STATE_ORACLE = "binder-uapi: upstream ProcessState initialized and configured"
ART = runpy.run_path(str(HERE / "art-high-heap-bench.py"))


def run(args, logs, name):
    with (logs / f"{name}.stdout").open("wb") as stdout, (logs / f"{name}.stderr").open("wb") as stderr:
        return subprocess.run(args, cwd=ROOT, stdout=stdout, stderr=stderr, timeout=15).returncode


def android(logs, probe, digest, guest_arg):
    device = ART["Device"]()
    directory = device.shell("mktemp -d /data/local/tmp/aether-uapi.XXXXXXXX").strip()
    if not directory.startswith("/data/local/tmp/aether-uapi.") or not directory.rsplit(".", 1)[1].isalnum():
        raise RuntimeError("unexpected Android scratch directory")
    binary = directory + "/probe"
    try:
        device.push(probe, binary)
        if device.digests([binary])[binary] != digest:
            raise RuntimeError("Android fixture digest differs from the local ELF")
        device.shell(f"chmod 755 {binary}")
        return run([*device.adb, "shell", "-T", f"timeout -k 1 10 {binary} {guest_arg}"], logs, "probe")
    finally:
        device.shell(f"rm -rf -- {directory}", check=False)


def aether(logs, process_state, events):
    driver = ART["driver"]()
    if events:
        return run([driver, "linux-launch", "binder-events"], logs, "probe")
    if process_state:
        return run([driver, "linux-launch", "binder-process-state"], logs, "probe")
    command = [driver, "linux-launch", "binder-uapi"]
    denied = run([*command, "unadmitted"], logs, "unadmitted")
    trace = (logs / "unadmitted.stderr").read_text()
    if denied != 1 or 'openat "/dev/binder" flags=0x80002 Ok(-13)' not in trace:
        raise RuntimeError(f"unadmitted Binder device control failed; see {logs}")
    return run(command, logs, "probe")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--side", required=True, choices=("android", "aether"))
    parser.add_argument("--logs", type=Path, required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--process-state", action="store_true")
    mode.add_argument("--events", action="store_true")
    mode.add_argument("--context-busy", action="store_true")
    mode.add_argument("--manager-threads", action="store_true")
    mode.add_argument("--manager-ping", action="store_true")
    mode.add_argument("--manager-lookup", action="store_true")
    parser.add_argument("--service-manager", action="store_true",
                        help="capture startup of the pinned Service Manager on Aether")
    args = parser.parse_args()
    logs = args.logs.resolve()
    logs.mkdir(parents=True)
    if args.service_manager:
        if args.side != "aether" or args.process_state:
            parser.error("--service-manager is a host diagnostic")
        driver = ART["driver"]()
        raise SystemExit(run([driver, "linux-launch", "binder-service-manager"], logs, "manager"))
    probe = PROBE.with_name("process-state") if args.process_state else PROBE
    oracle = PROCESS_STATE_ORACLE if args.process_state else ORACLE
    digest = hashlib.sha256(probe.read_bytes()).hexdigest()
    (logs / "probe.sha256").write_text(digest + "\n")
    print(f"ELF sha256={digest}", flush=True)
    guest_arg = ""
    if args.events:
        guest_arg = "events"
        oracle = "binder-uapi: eventfd=counter epoll=level-and-close timerfd=one-expiration"
    if args.context_busy:
        if args.side != "android":
            parser.error("--context-busy exercises the Android reference's existing context")
        guest_arg = "busy"
        oracle = "binder-uapi: context=busy"
    if args.manager_threads:
        if args.side != "android":
            parser.error("use binder-domain.py to provide the Aether Service Manager")
        guest_arg = "manager-threads"
        oracle = "binder-uapi: concurrent calls received their own ping and interface replies"
    if args.manager_ping:
        if args.side != "android":
            parser.error("use binder-domain.py to provide the Aether Service Manager")
        guest_arg = "manager-ping"
        oracle = "binder-uapi: original manager ping=ok"
    if args.manager_lookup:
        if args.side != "android":
            parser.error("use binder-domain.py to provide the Aether Service Manager")
        guest_arg = "manager-lookup"
        oracle = "binder-uapi: checkService absent=null manager=handle ping=ok"
    status = (android(logs, probe, digest, guest_arg) if args.side == "android"
              else aether(logs, args.process_state, args.events))
    if status != 0 or oracle not in (logs / "probe.stdout").read_text().splitlines():
        raise RuntimeError(f"unexpected {args.side} result (exit={status}); see {logs}")
    print(f"{args.side}: {oracle}")


if __name__ == "__main__":
    main()
