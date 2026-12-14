#!/usr/bin/env python3
"""Run the same inotify probes on the private Android reference and the Aether worker."""
from pathlib import Path
from contextlib import ExitStack
import hashlib
import os
import runpy
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
PROBE = ROOT / "target/differential/aet-030/file-observer-probe"
EXPECTED = "file-observer: open close_nowrite ignored ordered poll epoll cloexec nonblock"
DIR_PROBE = PROBE.with_name("directory-observer")
DIR_EXPECTED = "directory-observer: create modify move-pair close-renamed delete ignored names poll-queue threaded-cancel"
DEVICE_PROBE = PROBE.with_name("device-root-probe")
DEVICE_EXPECTED = "device-root: /dev watch and directory identity verified"
WAKE_PIPE_EXPECTED = "device-root: wake pipe toggles nonblocking and delivers readiness"


def build(source, executable):
    PROBE.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["sh", "-ec", '''
. tests/fixtures/ndk.sh
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -Wall -Wextra -Werror -fPIE -pie \\
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 "$1" -o "$2"
''', "file-observer", ROOT / "tests/fixtures/file-observer" / source, executable], cwd=ROOT, check=True)


def main():
    build("probe.c", PROBE)
    build("directory.c", DIR_PROBE)
    build("device-root.c", DEVICE_PROBE)
    device_digest = hashlib.sha256(DEVICE_PROBE.read_bytes()).hexdigest()
    print("device root ELF SHA-256", device_digest, flush=True)
    dir_digest = hashlib.sha256(DIR_PROBE.read_bytes()).hexdigest()
    print("directory ELF SHA-256", dir_digest, flush=True)
    digest = hashlib.sha256(PROBE.read_bytes()).hexdigest()
    print("ELF SHA-256", digest, flush=True)
    driver = runpy.run_path(str(HERE / "art-high-heap-bench.py"))["driver"]()
    with tempfile.TemporaryDirectory(prefix="aether-observer-") as tmp:
        path = Path(tmp) / "observed-file"
        path.touch(mode=0o600)
        output = subprocess.run([driver, "linux-launch", "file-observer", path], cwd=ROOT,
                                stdout=subprocess.PIPE, text=True, timeout=20)
        print(output.stdout, end="")
        output.check_returncode()
        assert EXPECTED in output.stdout.splitlines()

        authority = runpy.run_path(str(HERE / "binder-policy.py"))["authority"]
        harness = runpy.run_path(str(HERE / "binder-domain.py"))
        devices = Path(tmp) / "devices"
        devices.mkdir(mode=0o700)
        sentinel = devices / "aether-host-sentinel"
        sentinel.write_text("private")
        for role in ("shell", "system_server"):
            with authority() as (channel, _):
                fd = channel.fileno()
                result = subprocess.run([driver, "linux-launch", "device-root-probe",
                                         role, str(fd), devices], pass_fds=(fd,),
                                        cwd=ROOT, capture_output=True, text=True, timeout=20)
                print(result.stderr, end="", file=sys.stderr)
                if role == "shell":
                    assert result.returncode == 4 and "denied" in result.stderr.lower()
                else:
                    result.check_returncode()
                    print(result.stdout, end="")
                    assert "device-root: input absent, backing contents hidden, write refused" in result.stdout.splitlines()
                    assert DEVICE_EXPECTED in result.stdout.splitlines()
                    assert WAKE_PIPE_EXPECTED in result.stdout.splitlines()
        assert sentinel.read_text() == "private" and list(devices.iterdir()) == [sentinel]
        with ExitStack() as stack:
            sessions = []
            for name in ("first", "second"):
                logs = Path(tmp) / name
                logs.mkdir(mode=0o700)
                private = logs / "private"
                private.mkdir(mode=0o700)
                if name == "first":
                    with authority() as (channel, _):
                        fd = channel.fileno()
                        result = subprocess.run([driver, "linux-launch", "directory-observer",
                                                 "shell", str(fd), private], pass_fds=(fd,),
                                                cwd=ROOT, capture_output=True, text=True, timeout=20)
                        assert result.returncode == 4 and "denied" in result.stderr.lower(), result.stderr
                channel, _ = stack.enter_context(authority())
                fd = channel.fileno()
                command = [driver, "linux-launch", "directory-observer", "system_server",
                           str(fd), private, "gated"]
                worker = stack.enter_context(harness["process"](command, [fd], logs, "observer"))
                sessions.append((worker, logs, private))
                try:
                    harness["await_line"](worker, logs / "observer.stdout", "directory-observer: watch installed")
                except RuntimeError:
                    for stream in ("stdout", "stderr"):
                        print((logs / f"observer.{stream}").read_text(), end="", file=sys.stderr)
                    raise
            for worker, logs, private in sessions:
                worker.stdin.write(b"G")
                worker.stdin.flush()
                status = worker.wait(timeout=15)
                print((logs / "observer.stderr").read_text(), end="", file=sys.stderr)
                output = (logs / "observer.stdout").read_text()
                print(output, end="")
                assert status == 0 and DIR_EXPECTED in output.splitlines(), (logs, status)
                assert not list(private.iterdir())
        print("directory-observer: independent queues in overlapping sessions")
    subprocess.run([HERE / "reference.sh", "check"], check=True)
    serial = subprocess.check_output([HERE / "reference.sh", "serial"], text=True).strip()
    sdk = os.getenv("ANDROID_HOME") or os.getenv("ANDROID_SDK_ROOT") or Path.home() / "Library/Android/sdk"
    adb = [Path(sdk) / "platform-tools/adb", "-s", serial]
    directory = subprocess.check_output([*adb, "shell", "mktemp -d /data/local/tmp/aether-observer.XXXXXXXX"], text=True).strip()
    assert directory.startswith("/data/local/tmp/aether-observer.") and directory.split(".")[-1].isalnum()
    try:
        subprocess.run([*adb, "push", PROBE, directory + "/probe"], check=True)
        command = f"cd {directory} && umask 077 && touch observed-file && chmod 700 probe && sha256sum probe && ./probe observed-file"
        output = subprocess.check_output([*adb, "shell", "-T", command], text=True, timeout=20)
        print(output, end="")
        assert output.splitlines() == [digest + "  probe", EXPECTED]
        subprocess.run([*adb, "push", DIR_PROBE, directory + "/dir-probe"], check=True)
        command = f"cd {directory} && mkdir -m 700 private && chmod 700 dir-probe && sha256sum dir-probe && ./dir-probe private"
        output = subprocess.check_output([*adb, "shell", "-T", command], text=True, timeout=20)
        print(output, end="")
        assert output.splitlines() == [dir_digest + "  dir-probe", DIR_EXPECTED]
        subprocess.run([*adb, "push", DEVICE_PROBE, directory + "/device-probe"], check=True)
        command = f"cd {directory} && chmod 700 device-probe && sha256sum device-probe && ./device-probe"
        output = subprocess.check_output([*adb, "shell", "-T", command], text=True, timeout=20)
        print(output, end="")
        assert output.splitlines() == [device_digest + "  device-probe", DEVICE_EXPECTED, WAKE_PIPE_EXPECTED]
    finally:
        subprocess.run([*adb, "shell", "rm", "-rf", directory], check=True)


if __name__ == "__main__":
    main()
