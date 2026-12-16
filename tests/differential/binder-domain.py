#!/usr/bin/env python3
"""Exercise one supervised Binder context across three isolated workers."""
import argparse
import errno
import fcntl
from array import array
from collections import Counter
from concurrent.futures import Future, ThreadPoolExecutor
from contextlib import ExitStack, closing, contextmanager
import os
import hashlib
import json
import mmap
from pathlib import Path
import re
import select
from queue import Queue
import runpy
import shutil
import socket
import stat
import subprocess
import struct
from threading import Barrier
import time
import uuid
import zipfile
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
LOCAL = runpy.run_path(str(HERE / "binder-policy.py"))
ROOT = LOCAL["ROOT"]
ARTIFACTS = runpy.run_path(str(ROOT / "tests/support/artifacts.py"))


def activation_event(logs, event, child=None):
    """Host observations only. Never infer a guest callback from process creation."""
    counters = os.environ.get("AETHER_TEST_ACTIVATION_TRACE") == "1"
    if not counters and not HOME_PROFILE:
        return
    import ctypes
    entry = dict(event=event, monotonic_ns=time.monotonic_ns())
    if child is not None:
        entry["pid"] = child.pid
        if not counters and child.poll() is not None:
            entry.update(unavailable="exited", returncode=child.returncode)
    if child is not None and counters:
        # Darwin sys/resource.h, RUSAGE_INFO_V2. Record the raw Mach counters
        # and timebase. Only sample direct, unreaped children at transitions.
        host = ctypes.CDLL(None, use_errno=True)
        scale = (ctypes.c_uint32 * 2)()
        usage = (ctypes.c_uint64 * 20)()
        if child.poll() is not None:
            entry["unavailable"] = "exited"
            entry["returncode"] = child.returncode
        elif host.mach_timebase_info(ctypes.byref(scale)):
            entry["unavailable"] = "timebase"
        elif host.proc_pid_rusage(child.pid, 2, ctypes.byref(usage)):
            entry["errno"] = ctypes.get_errno()
        elif child.poll() is not None:
            entry["unavailable"] = "exited during sample"
        else:
            entry["timebase"] = list(scale)
            entry.update(zip(("user_ticks", "system_ticks", "idle_wakeups", "interrupt_wakeups",
                              "pageins", "wired_bytes", "resident_bytes", "footprint_bytes",
                              "start_ticks"), usage[2:11], strict=True))
            entry.update(disk_read=usage[18], disk_write=usage[19])
            # sys/proc_info.h: PROC_PIDTASKINFO, 6 uint64_t plus 12 int32_t.
            info = (ctypes.c_int32 * 24)()
            if host.proc_pidinfo(child.pid, 4, 0, ctypes.byref(info), ctypes.sizeof(info)) == ctypes.sizeof(info):
                entry.update(mach_calls=info[18], unix_calls=info[19],
                             switches=info[20], threads=info[21], running=info[22])
    entry["sample_end_ns"] = time.monotonic_ns()
    # The supervisor and the UI launch thread share the log. One append per event.
    with (logs / "activation.jsonl").open("ab", buffering=0) as stream:
        stream.write((json.dumps(entry) + "\n").encode())


@contextmanager
def process(command, descriptors, logs, name, env=None, cwd=ROOT):
    with (logs / f"{name}.stdout").open("wb") as out, (logs / f"{name}.stderr").open("wb") as err:
        with subprocess.Popen(command, pass_fds=tuple(descriptors), cwd=cwd, stdin=subprocess.PIPE,
                              stdout=out, stderr=err, env=env) as child:
            try:
                activation_event(logs, f"worker.{name}.started", child)
                yield child
            finally:
                try:
                    activation_event(logs, f"worker.{name}.before_cleanup", child)
                finally:
                    forced = child.poll() is None
                    if forced:
                        child.kill()
                        child.wait(timeout=3)
                outcome = "kill_requested" if forced else "already_exited"
                activation_event(logs, f"worker.{name}.{outcome}.reaped", child)


def await_line(worker, path, expected, timeout=12, suffix=False):
    deadline = time.monotonic() + timeout
    with path.open("r") as log:
        while time.monotonic() < deadline:
            for line in log:
                if (line.rstrip().endswith(expected) if suffix else expected in line):
                    return
                if (suffix and expected.startswith("D SystemServerTiming: ") or expected == AUDIO_POLICY_WAIT) and line.startswith(
                        'Exception in thread "main" '):
                    raise RuntimeError(f"main terminated before {expected!r}: {line.strip()}; see {path}")
            if worker.poll() is not None:
                break
            time.sleep(0.025)
    raise RuntimeError(f"expected {expected!r}, exit={worker.poll()}; see {path}")


def check_status(worker, expected, name):
    observed = worker.wait(timeout=12)
    if observed != expected:
        raise RuntimeError(f"{name}: expected exit {expected}, observed {observed}")


def command(driver, endpoint, role, stage):
    fd = endpoint.fileno()
    return [driver, "linux-launch", "binder-remote-context", role, str(fd), stage], [fd]


def stage_artd_mounts(snapshot, published_code=False):
    # Mount flags describe the Android volume, separately from artd's grants.
    mounts = set()
    manifest = snapshot / "manifest.txt"
    for row in manifest.read_text().splitlines():
        fields = row.split()
        if not fields or fields[0] != "fs":
            continue
        _, guest, geometry = fields
        parts = Path(guest).parts
        if published_code and guest == "/data/system":
            # Same virtual filesystem as grant_volume. The environment is
            # writable by system_server even though artd can only read APKs.
            if struct.unpack_from("<Q", bytes.fromhex(geometry))[0] != 0xef53:
                raise RuntimeError("unexpected data volume geometry")
            mounts.add("data /data ext4 rw 0 0\n")
        if parts[1] not in ("system", "apex"):
            continue
        data = bytes.fromhex(geometry)
        if struct.unpack_from("<Q", data)[0] != 0xef53 or not struct.unpack_from("<Q", data, 80)[0] & 1:
            raise RuntimeError(f"unexpected filesystem for {guest}")
        mount = Path(*parts[:3 if parts[1] == "apex" else 2])
        mounts.add(f"{mount.name} {mount} ext4 ro 0 0\n")
    payload = "".join(sorted(mounts)).encode()
    with (snapshot / "proc/mounts").open("xb") as stream:
        stream.write(payload)
    with manifest.open("a") as stream:
        stream.write(f"file /proc/mounts {hashlib.sha256(payload).hexdigest()} 0 0\n")


def project_icu_directory(snapshot):
    # ICU4J enumerates the directory before opening the pinned ICU data.
    directory = "/apex/com.android.i18n/etc/icu"
    data = snapshot / directory[1:] / "icudt75l.dat"
    if data.is_symlink() or not data.is_file():
        raise RuntimeError("missing ICU data in process snapshot")
    with (snapshot / "manifest.txt").open("a") as manifest:
        manifest.write(f"dir {directory} 0 2000\n")


def project_ui_boot_jars(session, snapshot, role_env):
    """Reuse only BOOTCLASSPATH files from the already verified module projections."""
    if "AETHER_TEST_ROLE_APEX" not in role_env:
        if role_env:
            raise RuntimeError("module selector without verified APEX set")
        return
    modules = (*ROLE_APEX, TETHERING) if "AETHER_TEST_TETHERING_APEX" in role_env else ROLE_APEX
    classpath = ROOT / "tests/differential/activity-system-server-classpath.lock"
    prefixes = tuple(f"/apex/{module}/javalib/" for module in modules)
    paths = {guest for _, guest in map(str.split, classpath.read_text().splitlines())
             if guest.startswith(prefixes)}
    rows = []
    seen = set()
    for line in (session / "manifest.txt").read_text().splitlines():
        kind, guest, *fields = line.split()
        if guest not in paths:
            continue
        if kind not in ("file", "fs") or (kind, guest) in seen:
            raise RuntimeError(f"invalid projected classpath entry {guest}")
        seen.add((kind, guest))
        if kind == "file":
            source = session / guest[1:]
            if (source.is_symlink() or not source.is_file()
                    or fields[1:] != ["1000", "1000", "0644"]
                    or hashlib.sha256(source.read_bytes()).hexdigest() != fields[0]):
                raise RuntimeError(f"unverified projected boot JAR {guest}")
        rows.append(line)
    if seen != {(kind, guest) for guest in paths for kind in ("file", "fs")}:
        raise RuntimeError("incomplete module boot classpath")
    for guest in sorted(paths):
        ARTIFACTS["clone"](session / guest[1:], snapshot / guest[1:], allow_copy=False)
    with (snapshot / "manifest.txt").open("a") as manifest:
        for row in rows:
            manifest.write(row + "\n")


def project_ui_config(session, snapshot):
    # The client uses its own Bionic snapshot. Grant only the immutable
    # product choice from the supervisor, never the default property area.
    guest = "dev/__properties__/u:object_r:config_prop:s0"
    expected = "effc22132dabb2dfe9f14810ecf5f4ff9b720dc1a7f1d536def14bbea534c4b9"
    ARTIFACTS["clone"](session / guest, snapshot / guest, allow_copy=False)
    data = (snapshot / guest).read_bytes()
    if (hashlib.sha256(data).hexdigest() != expected
            or property_value(data, b"ro.config.avoid_gfx_accel") != b"true"):
        raise RuntimeError("unexpected headless UI product configuration")
    with (snapshot / "manifest.txt").open("a") as manifest:
        manifest.write(f"file /{guest} {expected} 0 0\n")


def consume_storage(channel):
    # The Binder call must already have completed before the launch request.
    # Missing, duplicate and stale grants all fail closed, even on buffered EOF.
    try:
        if channel.recv(2, socket.MSG_DONTWAIT) != bytes([1]):
            return False
    except BlockingIOError:
        return False
    return not select.select([channel], [], [], 0)[0]


def supervise_ui(control, driver, framework, logs, peer, user, ready, serial, artifacts, profile,
                 session, role_env, launched, app_peer, app_started, digest, allocator_peer, allocator, boot_notice, mode, storage, core, setup):
    # One process grant per profile. Neither paths nor executable arguments are
    # supplied by the guest. Closing the session reaps even a blocked VM.
    with ExitStack() as running:
        used = False
        completed = False
        monitoring = False
        sandbox_launch = None
        if os.getenv("AETHER_TEST_SANDBOX_APP") == "1":
            sandbox_launch = runpy.run_path(str(HERE / "host/hosted_profile.py"))["prepare"](
                running, driver, framework, profile, ARTIFACTS["clone"])
        while True:
            if monitoring and storage in select.select([control, storage], [], [])[0]:
                # Listener death, reset or worker loss retires this generation.
                # The supervisor still collects status and checks the transcript.
                activation_event(logs, "storage.revoked")
                app_started.result().terminate()
                monitoring = False
            frame = control.recv(32, socket.MSG_WAITALL)
            if not frame:
                return
            if len(frame) != 32:
                raise RuntimeError("truncated UI activation")
            # Zero cannot be a launch sequence or an inode. The boot
            # notification retires the launch grant even across reconnects.
            if frame == bytes(32):
                used = True
                completed = True
                if peer is not None and peer.fileno() >= 0:
                    peer.close()
                # AMS calls onBootComplete only after this acknowledgement.
                if not boot_notice.done():
                    records = sealed_inventory(user)
                    previous = records.get(USER_ZERO) or records.get(USER_ZERO + ".backup")
                    if not previous:
                        raise RuntimeError("missing protected user before boot")
                    activation_event(logs, "zygote.boot_completed")
                    boot_notice.set_result(previous)
                control.sendall(struct.pack("<i", 0))
                continue
            seq, *inodes = struct.unpack("<4Q", frame)
            visual = VISUAL_FILES.get(digest)
            tag = {"hello.apk": 2, "counter.apk": 3, "input.apk": 4, "layout.apk": 5}
            app = inodes[1:] == [0, tag[visual] if visual else 0]
            own = inodes[1:] == [0, 1]
            if not app and (mode == "direct" or own != (mode in ("transient", "window"))):
                control.sendall(struct.pack("<i", -1))
                continue
            if app or own:
                package = HOME if own else installed_package((None, digest))
                directory = user / "data/data" / package
                device = user / "data/user_de/0" / package
                uid = 10010 if own else 10009
                identity = f"{uid} {uid} 700 u:object_r:app_data_file:s0:c{uid-10000},c256,c512,c768".encode()
                if ((own and (used or completed or launched.done()))
                        or (app and (setup or not completed))
                        or (app and mode != "direct" and
                            (not launched.done() or launched.result().poll() is not None))
                        or app_started.done() or not 0 < seq < 2**63
                        or not stat.S_ISDIR(directory.lstat().st_mode) or directory.resolve() != directory
                        or device.resolve() != device or not stat.S_ISDIR(device.lstat().st_mode)
                        or subprocess.check_output(["xattr", "-ps", "aether.android.inode", device]).strip() != identity
                        or inodes[0] != directory.lstat().st_ino
                        or subprocess.check_output(["xattr", "-ps", "aether.android.inode", directory]).strip() != identity
                        or activity_uid((logs / "installd.stderr").read_text(), 3, package) != str(uid)):
                    control.sendall(struct.pack("<i", -1))
                    continue
                apk, = (user / "data/app").glob(f"~~*/{package}-*/base.apk")
                if (not stat.S_ISREG(apk.lstat().st_mode) or apk.lstat().st_nlink != 1
                        or apk.resolve() != apk or hashlib.sha256(apk.read_bytes()).hexdigest() != (HOME_HASH if own else digest)
                        or subprocess.check_output(["xattr", "-ps", "aether.android.inode", apk]).strip()
                        != b"1000 1000 644 u:object_r:apk_data_file:s0"):
                    raise RuntimeError("invalid installed Activity Probe")
                if own:
                    used = True
                if app and storage is not None:
                    if not consume_storage(storage):
                        control.sendall(struct.pack("<i", -1))
                        continue
                    if core:
                        with core:
                            record = (user / "identity").read_bytes()
                            if len(record) != 16:
                                raise RuntimeError("invalid environment identity")
                            core.settimeout(5)
                            core.sendall(record)
                            if core.recv(1) != bytes([1]):
                                raise RuntimeError("environment grant denied")
                            activation_event(logs, "environment.admitted")
                    activation_event(logs, "storage.admitted")
                    monitoring = True
                snapshot = logs / ("ui-session" if own else "app-session")
                activation_event(logs, "home.authorized" if own else "activity.authorized")
            else:
                packages = ("android", "com.android.providers.settings", "com.android.location.fused")
                dirs = [user / "data/data" / package for package in packages]
                facts = [directory.lstat() for directory in dirs]
                if (used or not 0 < seq < 2**63 or inodes != [item.st_ino for item in facts]
                        or not all(stat.S_ISDIR(item.st_mode) for item in facts)
                        or any(subprocess.check_output(["xattr", "-ps", "aether.android.inode", d]).strip()
                               != b"1000 1000 700 u:object_r:system_app_data_file:s0" for d in dirs)):
                    control.sendall(struct.pack("<i", -1))
                    continue
                used = True
                activation_event(logs, "home.authorized")
                snapshot = logs / "ui-session"
            if (not app and mode != "transient") or (app and visual):
                # Acquire only after admission of the graphical consumer.
                # Keep the service inside the UI lifetime, before spawning its consumer.
                fd = allocator_peer.fileno()
                service = running.enter_context(process(
                    [driver, "graphics-allocator", str(fd)], [fd], logs, "graphics-allocator"))
                allocator_peer.close()
                await_line(service, logs / "graphics-allocator.stderr", "allocator: registered")
                activation_event(logs, "allocator.ready", service)
                allocator.set_result(service)
            ARTIFACTS["clone"](ROOT / "target/differential/aet-029/property-snapshot", snapshot)
            project_icu_directory(snapshot)
            project_ui_boot_jars(session, snapshot, role_env)
            if app or own:
                ARTIFACTS["clone"](apk, snapshot / "installed.apk", allow_copy=False)
            else:
                project_ui_config(session, snapshot)
            if "AETHER_TEST_TETHERING_APEX" in role_env:
                # Only the client JNI. The worker checks the digest and RELRO.
                for name in ("libframework-connectivity-jni.so", "libframework-connectivity-tiramisu-jni.so"):
                    jni = Path("apex/com.android.tethering/lib64") / name
                    ARTIFACTS["clone"](session / jni, snapshot / jni, allow_copy=False)
            areas = stage_readiness_areas(snapshot, artifacts)
            for area in (ready, serial):
                (areas / area.name).write_bytes(area.read_bytes())
            endpoint = app_peer if app else peer
            fd = endpoint.fileno()
            env = dict(AETHER_TEST_ANDROID_SNAPSHOT=str(snapshot),
                       AETHER_TEST_MANAGED_BINDER_CONTEXT_FD=str(fd),
                       AETHER_TEST_BOOT_ID=str((logs / "boot-id").resolve()),
                       AETHER_TEST_WINDOW_MANAGER_PROFILE=str(profile.resolve()))
            handles = [fd]
            if app or own:
                sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
                angle = sdk / "emulator/lib64/gles_angle"
                for library, expected in [
                    ("libEGL.dylib", "8cfac25908b0b6e0a708a4fbd3500243c08c8ade3af776ea74b03542d558eee2"),
                    ("libGLESv2.dylib", "6793f51493ba9482014a1a6138e14ee2610a3f72944abd12aeb09d1c9234856d"),
                ]:
                    if hashlib.sha256((angle / library).read_bytes()).hexdigest() != expected:
                        raise RuntimeError("unexpected ANGLE provider")
                gpu, client = [running.enter_context(end) for end in socket.socketpair()]
                provider = running.enter_context(process(
                    [ROOT / "target/m05-egl/angle_display", str(gpu.fileno())],
                    [gpu.fileno()], logs, "home-angle" if own else "angle-display", env={}, cwd=angle))
                # ExitStack unwinds the app first, then closes our duplicate
                # even if spawn failed. Let ANGLE observe EOF and release Metal
                # before falling back to process()'s forced cleanup on timeout.
                running.callback(check_status, provider, 0, "ANGLE display release")
                running.callback(client.close)
                gpu.close()
                handles.append(client.fileno())
                env["AETHER_TEST_EGL_FD"] = str(client.fileno())
                env.update(AETHER_TEST_PROBE_DEVICE_DATA=str(device),
                           AETHER_TEST_PROBE_DATA=str(directory), AETHER_TEST_PROBE_SEQUENCE=str(seq), AETHER_TEST_INSTALLED_HASH=HOME_HASH if own else digest,
                           AETHER_TEST_INSTALLED_PATH="/" + str(apk.relative_to(user)))
                if own:
                    env["AETHER_TEST_HOME_SEQUENCE"] = env.pop("AETHER_TEST_PROBE_SEQUENCE")
                    del env["AETHER_TEST_PROBE_DATA"]
            else:
                env["AETHER_TEST_SYSTEM_UI_SEQUENCE"] = str(seq)
            env.update(role_env)
            command = [driver, "linux-launch", "dex-high-heap", "--no-trace",
                       "framework", str(framework), "activity-thread"]
            name = "activity-probe" if app else "home-probe" if own else "android-ui"
            if app and monitoring and select.select([storage], [], [], 0)[0]:
                raise RuntimeError("CE retired while preparing application")
            if app and sandbox_launch:
                sandbox_launch(command, handles, env)
            child = running.enter_context(process(command, handles, logs, name, env))
            if app or own:
                client.close()
            endpoint.close()
            activation_event(logs, "activity.spawn" if app else "home.spawn", child)
            (app_started if app else launched).set_result(child)
            print(f"{name} seq={seq} pid={child.pid}", flush=True)
            control.sendall(struct.pack("<i", child.pid))


def supervise_artd(control, driver, framework, logs, env, exits):
    def reap(worker, number):
        status = worker.wait()
        print(f"artd generation={number} exit={status}", flush=True)
        exits.put((number, status))

    generation = 0
    child = None
    with ThreadPoolExecutor(max_workers=1) as reaper, ExitStack() as running:
        while True:
            marker, rights, flags, _ = control.recvmsg(1, socket.CMSG_SPACE(4))
            if not marker:
                return
            if (marker != b"\x01" or flags & socket.MSG_CTRUNC or len(rights) != 1
                    or rights[0][:2] != (socket.SOL_SOCKET, socket.SCM_RIGHTS)
                    or len(rights[0][2]) != 4):
                raise RuntimeError("invalid artd activation")
            with socket.socket(fileno=array("i", rights[0][2])[0]) as endpoint:
                if child is not None and child.poll() is None:
                    control.sendall(b"\x02")
                    continue
                running.close()
                generation += 1
                fd = endpoint.fileno()
                args = [driver, "linux-launch", "artd", str(fd), str(ARTIFACTS["Store"]().objects), str(framework)]
                try:
                    child = running.enter_context(process(args, [fd], logs, f"artd-{generation}", env))
                except OSError as error:
                    print(f"artd spawn failed: {error}", flush=True)
                    control.sendall(b"\x00")
                    continue
                reaper.submit(reap, child, generation)
                print(f"artd generation={generation} pid={child.pid}", flush=True)
                control.sendall(b"\x01")


def domain(driver, roles, logs, stack, manager_notify=False, readiness=None, properties=None,
           display_owner=None, display_control=None, artd_control=None, activity_channel=None, direct=False, preview=None, input_peer=None):
    policy, _ = stack.enter_context(LOCAL["authority"]())
    pairs = [socket.socketpair() for _ in roles]
    for server, client in pairs:
        stack.enter_context(server)
        stack.enter_context(client)
    boundaries = [server.fileno() for server, _ in pairs]
    policy_fd = policy.fileno()
    args = [driver, "binder-domain", str(policy_fd)]
    if display_owner is not None:
        args.extend(("--private-display", str(display_owner)))
    participants = [f"{fd}:{role}" for fd, role in zip(boundaries, roles)]
    notification = None
    extra = []
    if preview is not None:
        args.extend(("--visual-window" if input_peer is not None else "--visual-preview", str(preview.fileno())))
        extra.append(preview.fileno())
        if input_peer is not None:
            args.append(str(input_peer.fileno()))
            extra.append(input_peer.fileno())
    if display_control is not None:
        args.extend(("--display-control", str(display_control.fileno())))
        extra.append(display_control.fileno())
    if artd_control is not None:
        args.extend(("--artd-control", str(artd_control.fileno())))
        extra.append(artd_control.fileno())
    if activity_channel:
        status = "u:r:system_server:s0 u:object_r:init_service_status_private_prop:s0 file"
        LOCAL["expect"](policy, f"{status} write", 0)
        for perm in ("read", "open", "getattr", "map"):
            LOCAL["expect"](policy, f"{status} {perm}", 1)
            LOCAL["expect"](policy, f"u:r:system_server:s0 u:object_r:default_prop:s0 file {perm}", 1)
            for domain in ("system_server", "system_app"):
                LOCAL["expect"](policy, f"u:r:{domain}:s0 u:object_r:config_prop:s0 file {perm}", 1)
        no_metrics = (direct or HOME_PROFILE) and os.getenv("AETHER_TEST_NO_MEDIA_METRICS") == "1"
        flag = "--direct-activity" if direct else "--system-user-home"
        args.extend((flag + ("-no-metrics" if no_metrics else ""), str(activity_channel.fileno())))
        extra.append(activity_channel.fileno())
    if properties:
        root, property_peers, store = properties
        grants = ",".join(f"{peer.fileno()}:{role}" for peer, role in property_peers)
        args.extend(("--properties", str(root), grants, str(store) if store else "-"))
        extra.extend(peer.fileno() for peer, _ in property_peers)
    if readiness:
        ready_fds = [item.fileno() for item in readiness]
        args.extend(("--readiness", *map(str, ready_fds)))
        extra.extend(ready_fds)
    if manager_notify:
        read_fd, write_fd = os.pipe()
        notification = stack.enter_context(os.fdopen(read_fd, "rb", buffering=0))
        writer = stack.enter_context(os.fdopen(write_fd, "wb", buffering=0))
        os.set_blocking(read_fd, False)
        os.set_blocking(write_fd, False)
        participants[0] += f":{read_fd}:{write_fd}"
        extra.extend((read_fd, write_fd))
    args.extend(participants)
    broker = stack.enter_context(process(args, [policy_fd, *boundaries, *extra], logs, "authority"))
    if preview is not None:
        preview.close()
        if input_peer is not None:
            input_peer.close()
    if manager_notify:
        writer.close()
    policy.close()
    for endpoint, _ in pairs:
        endpoint.close()
    return broker, [client for _, client in pairs], notification


# Where Aether answers something else than the original on purpose.
SCHEDULER_DIVERGENCES = {
    # The original says nothing about a thread it cannot find.
    *(f"{kind} {policy} absent" for kind in ("cpuset", "group") for policy in range(-1, 8)),
    # Groups with no counterpart on Darwin that this worker could apply.
    *(f"group {policy} {target}" for policy in (-1, 6, 7) for target in ("own", "peer")),
}


def scheduler_profiles(transcript):
    expected = dict(line.rsplit(" ", 1) for line in (HERE / "scheduler.expected").read_text().splitlines())
    observed = dict(line.removeprefix("profile: ").rsplit(" ", 1) for line in transcript.splitlines()
                    if line.startswith("profile: "))
    different = {case for case in expected | observed if expected.get(case) != observed.get(case)}
    if different != SCHEDULER_DIVERGENCES or any(observed[case] != "refused" for case in different):
        raise RuntimeError(f"unexpected scheduler profiles: {sorted(different ^ SCHEDULER_DIVERGENCES)}")
    print(f"scheduler: {len(expected)} profiles, {len(different)} refused where the reference takes them")


def scheduler(driver, logs):
    logs.mkdir(parents=True)
    with ExitStack() as stack:
        workers = []
        for name in ("first", "second"):
            session = logs / name
            session.mkdir()
            roles = ("system_server", "shell")
            authority, channels, _ = domain(driver, roles, session, stack)
            for role, channel in zip(roles, channels):
                fd = channel.fileno()
                args = [driver, "linux-launch", "scheduler-probe", str(fd), role]
                child = stack.enter_context(process(args, [fd], session, role))
                channel.close()
                if role == "system_server":
                    await_line(child, session / f"{role}.stdout", "top-app ready")
                    workers.append((child, authority, session / f"{role}.stdout"))
                else:
                    check_status(child, 0, "scheduler denial")
        for child, _, _ in workers:
            child.stdin.write(b"\n")
            child.stdin.flush()
        for child, authority, transcript in workers:
            check_status(child, 0, "scheduler transitions")
            check_status(authority, 0, "scheduler authority")
            scheduler_profiles(transcript.read_text())
    print("scheduler: two overlapping sessions, admitted and denied workers, concurrent transitions")


def exercise(driver, logs, abrupt, overlap):
    logs.mkdir(parents=True)
    with ExitStack() as stack:
        roles = ("servicemanager", "shell", "servicemanager")
        broker, (owner, observer, successor), notify = domain(driver, roles, logs, stack, abrupt)
        if abrupt:
            fd = owner.fileno()
            args = [driver, "linux-launch", "binder-service-manager", "remote", str(fd), str(notify.fileno())]
            manager = stack.enter_context(process(args, [fd, notify.fileno()], logs, "owner"))
            notify.close()
            readiness = (logs / "owner.stderr", "linux: nr=22 retorno=0x1")
        else:
            args, fds = command(driver, owner, roles[0], "hold")
            manager = stack.enter_context(process(args, fds, logs, "owner"))
            readiness = (logs / "owner.stdout", "binder-uapi: context=held")
        owner.close()

        args, fds = command(driver, successor, roles[2], "armed")
        replacement = stack.enter_context(process(args, fds, logs, "successor"))
        successor.close()
        await_line(replacement, logs / "successor.stdout", "binder-uapi: context=waiting")
        await_line(manager, *readiness)
        overlap.wait()

        args, fds = command(driver, observer, roles[1], "busy")
        peer = stack.enter_context(process(args, fds, logs, "observer"))
        observer.close()
        check_status(peer, 0, "observer")
        if "binder-uapi: context=busy" not in (logs / "observer.stdout").read_text():
            raise RuntimeError(f"observer did not see the occupied context; see {logs}")

        if abrupt:
            manager.kill()
            check_status(manager, -9, "original Service Manager")
            await_line(broker, logs / "authority.stderr", "owner disconnected")
        else:
            manager.stdin.write(b"x")
            manager.stdin.flush()
            check_status(manager, 0, "normal owner")
            if "binder-uapi: context=released" not in (logs / "owner.stdout").read_text():
                raise RuntimeError(f"the first owner failed to release the context; see {logs}")

        replacement.stdin.write(b"x")
        replacement.stdin.flush()
        check_status(replacement, 0, "successor")
        check_status(broker, 0, "context authority")
        if "binder-uapi: context=allow" not in (logs / "successor.stdout").read_text():
            raise RuntimeError(f"replacement did not secure the context; see {logs}")
    print(f"{logs.name}: three workers saw one context; successor acquired it after revocation")


def parcels(driver, logs, terminate=None):
    logs.mkdir(parents=True)
    with ExitStack() as stack:
        broker, (owner, a, b), _ = domain(driver, ("servicemanager", "shell", "shell"), logs, stack)
        stage = "parcel-hold" if terminate else "parcel-server"
        args, fds = command(driver, owner, "servicemanager", stage)
        server = stack.enter_context(process(args, fds, logs, "server"))
        owner.close()
        await_line(server, logs / "server.stdout", "binder-uapi: parcel server ready")
        clients = []
        for key, socket, value in (("a", a, 21), ("b", b, 32)):
            kind = "death" if terminate else "client"
            args, fds = command(driver, socket, "shell", f"parcel-{kind}-{key}")
            client = stack.enter_context(process(args, fds, logs, f"client-{key}"))
            socket.close()
            clients.append((key, client, value))
        if terminate:
            for key, client, _ in clients:
                await_line(client, logs / f"client-{key}.stdout", "binder-uapi: parcel submitted")
            await_line(server, logs / "server.stdout", "binder-uapi: transaction pid=")
            if terminate == "abrupt":
                server.kill()
            else:
                server.stdin.write(b"x")
                server.stdin.flush()
        for key, client, value in clients:
            check_status(client, 0, f"parcel client {key}")
            expected = ("binder-uapi: parcel dead reply" if terminate
                        else f"binder-uapi: parcel reply={value * 2}")
            if expected not in (logs / f"client-{key}.stdout").read_text():
                raise RuntimeError(f"incorrect parcel reply for {key}")
        check_status(server, -9 if terminate == "abrupt" else 0, "parcel server")
        check_status(broker, 0, "parcel authority")
        if not terminate:
            server_log = (logs / "server.stdout").read_text()
            for _, client, value in clients:
                if f"binder-uapi: transaction pid={client.pid} uid=2000 value={value}" not in server_log:
                    raise RuntimeError("parcel sender identity differs from the admitted worker")
    if terminate:
        print(f"binder parcels: owner {terminate} shutdown notified both pending calls")
    else:
        print("binder parcels: two clients transacted with the same context owner using authenticated identities")


def manager_probe(driver, logs, stage):
    logs.mkdir(parents=True)
    with ExitStack() as stack:
        broker, (owner, a, b), notify = domain(
            driver, ("servicemanager", "shell", "shell"), logs, stack, manager_notify=True)
        fd = owner.fileno()
        args = [driver, "linux-launch", "binder-service-manager", "remote", str(fd), str(notify.fileno())]
        manager = stack.enter_context(process(args, [fd, notify.fileno()], logs, "manager"))
        owner.close()
        notify.close()
        await_line(manager, logs / "manager.stderr", "linux: nr=203 retorno=0xfffffffffffffffe")
        for label, endpoint in (("a", a), ("b", b)):
            args, fds = command(driver, endpoint, "shell", stage)
            peer = stack.enter_context(process(args, fds, logs, f"client-{label}"))
            endpoint.close()
            check_status(peer, 0, f"manager ping client {label}")
            expected = {
                "manager-lookup": "binder-uapi: checkService absent=null manager=handle ping=ok",
                "manager-ping": "binder-uapi: original manager ping=ok",
                "manager-threads": "binder-uapi: concurrent calls received their own ping and interface replies",
            }[stage]
            if expected not in (logs / f"client-{label}.stdout").read_text():
                raise RuntimeError(f"Service Manager {stage} did not complete for {label}")
        manager.kill()
        check_status(manager, -9, "original Service Manager")
        check_status(broker, 0, "context authority")
    print(f"binder manager: both clients completed {stage} across worker boundaries")


def transfer(driver, logs):
    logs.mkdir(parents=True)
    with ExitStack() as stack:
        roles = ("servicemanager", "shell", "shell")
        broker, peers, _ = domain(driver, roles, logs, stack)
        guests = []
        barriers = ("binder-uapi: transfer context ready", "binder-uapi: owner object registered", "")
        for stage, role, peer, barrier in zip(("context", "owner", "recipient"), roles, peers, barriers):
            args, fds = command(driver, peer, role, f"transfer-{stage}")
            worker = stack.enter_context(process(args, fds, logs, stage))
            peer.close()
            guests.append(worker)
            if barrier:
                await_line(worker, logs / f"{stage}.stdout", barrier)
        for name, worker in zip(("context", "owner", "recipient"), guests):
            check_status(worker, 0, name)
        check_status(broker, 0, "context authority")
        if f"binder-uapi: original object invoked pid={guests[2].pid} uid=2000 value=39" not in (logs / "owner.stdout").read_text():
            raise RuntimeError("forwarded handle did not reach the original object's owner")
        if "binder-uapi: transferred object reply=78" not in (logs / "recipient.stdout").read_text():
            raise RuntimeError("recipient did not receive the original object's reply")
    print("binder domain: three workers transferred and invoked the same Binder object")


def oneway(driver, logs):
    logs.mkdir(parents=True)
    with ExitStack() as stack:
        roles = ("servicemanager", "shell")
        broker, (receiver, sender), _ = domain(driver, roles, logs, stack)
        args, fds = command(driver, receiver, roles[0], "oneway-server")
        server = stack.enter_context(process(args, fds, logs, "receiver"))
        receiver.close()
        await_line(server, logs / "receiver.stdout", "oneway receiver ready")
        args, fds = command(driver, sender, roles[1], "oneway-client")
        client = stack.enter_context(process(args, fds, logs, "sender"))
        sender.close()
        check_status(client, 0, "oneway sender")
        assert "both submissions acknowledged" in (logs / "sender.stdout").read_text()
        server.stdin.write(b"x")
        server.stdin.flush()
        check_status(server, 0, "oneway receiver")
        assert "oneway order=1,2 pid=0 uid=2000" in (logs / "receiver.stdout").read_text()
        check_status(broker, 0, "oneway authority")
    print("binder domain: both oneway calls completed at submission, survived sender exit, and arrived in order")


def callback(driver, logs):
    logs.mkdir(parents=True)
    with ExitStack() as stack:
        roles = ("servicemanager", "shell")
        broker, (server_end, client_end), _ = domain(driver, roles, logs, stack)
        args, fds = command(driver, server_end, roles[0], "callback-server")
        server = stack.enter_context(process(args, fds, logs, "server"))
        server_end.close()
        await_line(server, logs / "server.stdout", "callback server ready")
        args, fds = command(driver, client_end, roles[1], "callback-client")
        client = stack.enter_context(process(args, fds, logs, "client"))
        client_end.close()
        check_status(client, 0, "callback client")
        check_status(server, 0, "callback server")
        check_status(broker, 0, "callback authority")
        assert "nested reply=43" in (logs / "server.stdout").read_text()
        assert "reentrant callback=42 outer reply=44" in (logs / "client.stdout").read_text()
    print("binder domain: callback reached the original caller before its outer reply")


def wide_parcel(driver, logs):
    logs.mkdir(parents=True)
    with ExitStack() as stack:
        roles = ("servicemanager", "shell")
        broker, (receiver, sender), _ = domain(driver, roles, logs, stack)
        args, fds = command(driver, receiver, roles[0], "wide-server")
        server = stack.enter_context(process(args, fds, logs, "receiver"))
        receiver.close()
        await_line(server, logs / "receiver.stdout", "wide receiver ready")
        args, fds = command(driver, sender, roles[1], "wide-client")
        client = stack.enter_context(process(args, fds, logs, "sender"))
        sender.close()
        check_status(client, 0, "wide sender")
        check_status(server, 0, "wide receiver")
        check_status(broker, 0, "wide authority")
        assert "6332 bytes and 21 offsets preserved" in (logs / "receiver.stdout").read_text()
        assert "overlapping offsets rejected" in (logs / "sender.stdout").read_text()
    print("binder domain: 6332-byte parcel and 21 offsets survived translation; overlaps rejected")


def registered_service(driver, logs, abrupt):
    logs.mkdir(parents=True)
    with ExitStack() as stack:
        roles = ("servicemanager", "system_server", "shell", "shell", "shell")
        broker, peers, notify = domain(driver, roles, logs, stack, manager_notify=True)
        owner, server, denied, client, observer = peers
        fd = owner.fileno()
        args = [driver, "linux-launch", "binder-service-manager", "remote", str(fd), str(notify.fileno())]
        manager = stack.enter_context(process(args, [fd, notify.fileno()], logs, "manager"))
        owner.close()
        notify.close()
        await_line(manager, logs / "manager.stderr", "linux: nr=203 retorno=0xfffffffffffffffe")

        def launch(endpoint, role, stage):
            args, fds = command(driver, endpoint, role, f"service-{stage}")
            guest = stack.enter_context(process(args, fds, logs, stage))
            endpoint.close()
            return guest

        rejection = launch(denied, "shell", "denied")
        check_status(rejection, 0, "unauthorized registration")
        assert "manager rejected addService" in (logs / "denied.stdout").read_text()
        service = launch(server, "system_server", "owner")
        await_line(service, logs / "owner.stdout", "manager registered independent service")
        requester = launch(client, "shell", "client")
        await_line(requester, logs / "client.stdout", "registered service reply=42")
        if abrupt:
            service.kill()
        else:
            service.stdin.write(b"x")
            service.stdin.flush()
        check_status(service, -9 if abrupt else 0, "registered service")
        check_status(requester, 0, "death subscriber")
        assert "death cookie and clear acknowledgement verified" in (logs / "client.stdout").read_text()
        absence = launch(observer, "shell", "absent")
        check_status(absence, 0, "post-death discovery")
        assert "manager removed the dead service" in (logs / "absent.stdout").read_text()
        manager.kill()
        check_status(manager, -9, "original Service Manager")
        check_status(broker, 0, "context authority")
    print(f"binder manager: authorized registration, dispatch, and {'abrupt' if abrupt else 'normal'} service death verified")


APEX_ROLES = ("apexd", "shell", "system_server", "system_server")
ART_APEX = ("com.android.art", "352090000", "/system/apex/com.android.art.apex")


ROLE_APEX = ("com.android.permission", "com.android.extservices", "com.android.adservices")
TETHERING = "com.android.tethering"
# Bind extracted metadata (including labels and statfs) to the verified M05 projection.
TETHERING_RECORD = "0b834bb60f1fb81547c5bad01ac6e0376b077adc187adb2be8e38bf380b1e892"
TETHERING_ENTRIES = "9aed7bd835316735ee38842c6bf4aa385f77322f0234e5a734fcd902c3cfad86"
ROLE_APEX_LABEL = "u:object_r:system_file:s0"


def check_connectivity_resources(transcript):
    """Witness the original constructor beyond its mandatory resource reads."""
    registered = "ApexManager: Registering com.android.connectivity.resources as apk-in-apex of com.android.tethering"
    if transcript.count(registered) != 1 or "No connectivity resource package found" in transcript:
        raise RuntimeError("expected exactly one registered connectivity resource package")
    start = transcript.index("D SystemServerTiming: StartConnectivityService", transcript.index(registered))
    # The constructor reaches the multicast probe only after getBoolean, both
    # getInteger calls, mark validation and loading config_protectedNetworks.
    unavailable = transcript.index("failed to create multicast socket:", start)
    caught = transcript.index("Skipping unsupported MulticastRoutingCoordinatorService", unavailable)
    if ("EAFNOSUPPORT" not in transcript[unavailable:caught]
            or "Resources$NotFoundException" in transcript[start:caught]
            or "Bad config_networkWakeupPacketMark/Mask" in transcript[start:caught]):
        raise RuntimeError("unexpected resource lookup or multicast probe outcome")
    print("ConnectivityService consumed the registered AOSP resources and handled unavailable IPv6")


AUDIO_FLINGER_WAIT = "AudioSystem: getService: waiting for media.audio_flinger"
AUDIO_POLICY_WAIT = "AudioSystem: getService: waiting for media.audio_policy"


def check_audio_policy_wait(transcript, pid):
    start = transcript.index("D SystemServerTiming: StartAudioService\n")
    section = transcript[start:]
    lifecycle = section.index("Starting com.android.server.audio.AudioService$Lifecycle\n")
    if not re.search(rf"\s{pid}\s+{pid} D {re.escape(AUDIO_POLICY_WAIT)}$", section[lifecycle:], re.M):
        raise RuntimeError("expected the original AudioSystem lookup on the SystemServer main thread")
    if any(error in section for error in ("UnsatisfiedLinkError", "No implementation found",
                                          "Failure starting system services", "StartAudioService took")):
        raise RuntimeError("AudioService did not remain in the policy lookup")
    print("AudioService blocked waiting for media.audio_policy on the main thread")


def check_connectivity_registration(transcript):
    """Resource and Binder milestone only. Does not certify network functionality."""
    check_connectivity_resources(transcript)
    start = transcript.index("D SystemServerTiming: StartConnectivityService")
    end = transcript.index("D SystemServerTiming: StartSecurityStateManagerService", start)
    section = transcript[start:end]
    cursor = 0
    for name in ("connectivity", "ipsec", "servicediscovery", "nearby"):
        cursor = section.index("ConnectivityServiceInitializer: Registering " + name + "\n", cursor)
    section.index("StartConnectivityService took to complete", cursor)
    if ("SocketNetlinkMonitor] ERROR Failed to create rtnetlink socket: socket failed: EAFNOSUPPORT"
            not in section or "SocketNetlinkMonitor.startMonitoring" not in section):
        raise RuntimeError("missing NSD address monitor refusal")
    print("ConnectivityServiceInitializer registered services. Network feature gate is separate.")
    for line in section.splitlines():
        if "nativeBpfFdGet failed" in line or "Unable to create DscpPolicyTracker" in line:
            print("unavailable network feature:", line)


def stage_role_apex(logs, snapshot, projections):
    """Project the verified role APEX into the private session snapshot.

    projection.py rechecks the pins and every byte of each projection. The
    payload replaces whatever the base image had under /apex/<module>: one
    module never mixes the reference image with the AOSP build. Every node
    keeps the owner and mode the payload records."""
    projection = runpy.run_path(str(ROOT / "tests/fixtures/aosp-profile/apex-tools/projection.py"))
    pins = projection["load_pins"]()
    records = []
    for directory in projections:
        directory = Path(directory).resolve()
        record = json.loads((directory / "record.json").read_text())
        try:
            projection["verify_existing"](directory, record, pins)
        except projection["Refused"] as error:
            raise RuntimeError(f"role APEX projection refused: {error}") from None
        records.append((directory, record))
    modules = tuple(record["module"] for _, record in records)
    if modules == (*ROLE_APEX, TETHERING):
        directory = records[-1][0]
        for name, digest in (("record.json", TETHERING_RECORD), ("entries.tsv", TETHERING_ENTRIES)):
            if hashlib.sha256((directory / name).read_bytes()).hexdigest() != digest:
                raise RuntimeError(f"tethering projection changed: {name}")
    elif modules != ROLE_APEX:
        raise RuntimeError(f"role APEX set differs from the profile: {modules}")
    manifest = snapshot / "manifest.txt"
    rows = manifest.read_text().splitlines()
    kept, replaced = [], []
    for row in rows:
        path = row.split()[1]
        if any(path == f"/apex/{m}" or path.startswith(f"/apex/{m}/") for m in modules):
            replaced.append(row)
        else:
            kept.append(row)
    listing = []
    for directory, record in records:
        module = record["module"]
        guest_root = f"/apex/{module}"
        target = snapshot / guest_root[1:]
        if target.exists():
            # The base snapshot is a private clone: the projection replaces the module root.
            shutil.rmtree(target)
        ARTIFACTS["clone"](directory / "tree", target)
        for line in (directory / "entries.tsv").read_text().splitlines():
            kind, path, mode, uid, gid, label, digest = line.split("\t")
            # Each worker admits only its own libraries, by digest and RELRO
            # in publish_connectivity_native, with the mount from the projection.
            if module == TETHERING and kind == "file" and path.startswith("/lib64/"):
                if (label, mode, uid, gid) != ("u:object_r:system_lib_file:s0", "0644", "1000", "1000"):
                    raise RuntimeError("unexpected tethering library metadata")
                continue
            if label != ROLE_APEX_LABEL:
                raise RuntimeError(f"label not representable in the session: {module}{path} {label}")
            guest = guest_root if path == "/" else guest_root + path
            if kind == "dir":
                kept.append(f"dir {guest} {uid} {gid} {mode}")
            else:
                kept.append(f"file {guest} {digest} {uid} {gid} {mode}")
            kept.append(f"fs {guest} {record['statfs']}")
        listing.append(f"{module}\t{directory / 'container.apex'}")
    manifest.write_text("\n".join(kept) + "\n")
    (logs / "replaced-base-apex.txt").write_text("".join(f"{row}\n" for row in replaced))
    role_list = logs / "role-apex.tsv"
    role_list.write_text("".join(f"{row}\n" for row in listing))
    return [(record["module"], str(record["version"]), f"/system/apex/{record['module']}.apex")
            for _, record in records], role_list


# The r1 packages of the AOSP profile outside the APEX (ADR 025), exact bytes.
AOSP_PROFILE = {
    "system/framework/framework-res.apk": "1facfaf91ee8d4653309139c0f8751b1076232f17123a11faebc842e8f2a16cb",
    "system/app/ExtShared/ExtShared.apk": "cea104853b51ae77d6371110d87568fb53d079b43b08e53757c25ce929d310b2",
    "system/priv-app/PackageInstaller/PackageInstaller.apk":
        "2fbe2d0711ea4f765d2464edcc4b6a6bd0004403686aba51832e66b293c73d3f",
    "system/etc/permissions/privapp-permissions-platform.xml":
        "a1c5e0729f570d5ea234019446508133b96f167399081118b9db26eaec092955",
    "system/etc/selinux/plat_mac_permissions.xml":
        "0d8ff3383e2791b17c41e34e1b436d26ade495bde9448e520eb54295e7957dc0",
}
SYSTEM_PROVIDERS = {
    "system/priv-app/SettingsProvider/SettingsProvider.apk":
        "d9fabadd9797bb4f1620375aec7933c2f895fc9dda9bcecf43ffb59e8338473b",
    "system/priv-app/Shell/Shell.apk":
        "d4e0acdc39405b17fa92263b0c037872ca20a516123eb82efc06ce4daa0171a3",
}
PROVIDER_PACKAGES = ("com.android.providers.settings", "com.android.shell")
# App data labels, from the image the session policy comes from.
SEAPP_CONTEXTS = ROOT / "tests/fixtures/installd/plat_seapp_contexts"
SEAPP_CONTEXTS_DIGEST = "1c11a3948878598e79a798fb2dec66e610fccb8e3d53082c40535ca2a97fefbf"
# The worker grants these two through their own checks.
AOSP_PROFILE_GRANTED = ("system/framework/framework-res.apk", "system/etc/selinux/plat_mac_permissions.xml")


FUSED = runpy.run_path(str(ROOT / "tests/fixtures/aosp-profile/fused_location.py"))
MODULE = runpy.run_path(str(ROOT / "tests/fixtures/aosp-profile/module_metadata.py"))


def stage_aosp_profile(snapshot, profile, system_providers, module_metadata=False, fused_location=False):
    """Publish the profile's system packages and the directories PackageManager lists."""
    lines = ["dir /apex 0 0 0755"]
    manifest = (snapshot / "manifest.txt").read_text().splitlines()
    # The captured statfs of the reference system partition.
    [system_fs] = [row.split()[2] for row in manifest if row.startswith("fs /system/lib64/libbase.so ")]
    packages = AOSP_PROFILE | (SYSTEM_PROVIDERS if system_providers else {})
    staged = {MODULE["DEST"]: MODULE["SIGNED"]} if module_metadata else {}
    if fused_location:
        staged.update(FUSED["LIBRARIES"])
        staged[FUSED["DEST"]] = FUSED["SIGNED"]
    packages = packages | staged
    # The alternate signed product supplies only framework resources and
    # the matching MAC policy. All installed packages retain the original pins.
    granted = profile
    if os.environ.get("AETHER_TEST_NO_WALLPAPER") == "1":
        granted = ROOT / "target/m05-aosp-profile/5f2e4511fb96a7293c3745e8af633388fa78a381e6a4b6eeb6f049e9bed6be17"
        packages["system/framework/framework-res.apk"] = "3e20b77d0299136c6a02f6877f32ff57c4483bc7954abcccf2c1dea006c19a5d"
    for relative, digest in packages.items():
        source = (ARTIFACTS["Store"]().object_path(digest) if relative in staged
                  else (granted if relative in AOSP_PROFILE_GRANTED else profile) / relative)
        if hashlib.sha256(source.read_bytes()).hexdigest() != digest:
            raise RuntimeError(f"AOSP profile diverged: {relative}")
        if relative in AOSP_PROFILE_GRANTED:
            continue
        target = snapshot / relative
        target.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        if relative in staged:
            ARTIFACTS["Store"]().materialize(digest, target)
        else:
            ARTIFACTS["clone"](source, target)
        for parent in reversed(Path(relative).parents):
            row = f"dir /{parent} 0 0 0755"
            # The platform scan already publishes /system and /system/framework.
            if parent == Path("system/framework"):
                continue
            if (len(parent.parts) > 1 or parent == Path("product")) and row not in lines:
                lines += [row, f"fs /{parent} {system_fs}"]
        lines += [f"file /{relative} {digest} 0 0 0644", f"fs /{relative} {system_fs}"]
    with (snapshot / "manifest.txt").open("a") as manifest:
        manifest.write("".join(f"{line}\n" for line in lines))
    # init, apexd and vold prepare these before SystemServer starts. The session
    # snapshot is private, so every run begins without any of this state.
    for relative in ("data/misc/apexdata/com.android.permission",
                     "data/misc_de/0/apexdata/com.android.permission",
                     "data/misc/critical-events", "data/rollback",
                     "data/rollback-history", "data/rollback-observer"):
        target = snapshot / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        target.mkdir(mode=0o700)
    return {"AETHER_TEST_AOSP_PROFILE": str(granted)}


def stage_apex_inventory(logs, snapshot, archive, role_apex=()):
    rows, env = [ART_APEX], {}
    if role_apex:
        roles, role_list = stage_role_apex(logs, snapshot, role_apex)
        rows += roles
        env["AETHER_TEST_ROLE_APEX"] = str(role_list)
        env.pop("AETHER_TEST_TETHERING_APEX", None)
        if roles[-1][0] == TETHERING:
            env["AETHER_TEST_TETHERING_APEX"] = "1"
    inventory = logs / "projected-apex.tsv"
    inventory.write_text("".join("\t".join(row) + "\n" for row in rows))
    root = ET.Element("apex-info-list")
    for name, version, path in rows:
        ET.SubElement(root, "apex-info", moduleName=name, modulePath=path,
                      preinstalledModulePath=path, versionCode=version, versionName="",
                      isFactory="true", isActive="true", provideSharedApexLibs="false")
    payload = ET.tostring(root, encoding="utf-8", xml_declaration=True)
    info_path = "/apex/apex-info-list.xml"
    manifest = snapshot / "manifest.txt"
    rows = manifest.read_text().splitlines()
    [old] = [row for row in rows if row.startswith(f"file {info_path} ")]
    rows[rows.index(old)] = f"file {info_path} {hashlib.sha256(payload).hexdigest()}"
    (snapshot / info_path[1:]).write_bytes(payload)
    manifest.write_text("\n".join(rows) + "\n")
    return {"AETHER_TEST_PROJECTED_APEX": str(archive.resolve()),
            "AETHER_TEST_APEX_INVENTORY": str(inventory), **env}


def launch_apex_worker(driver, logs, env, stack, endpoint, program, role, mode, name):
    fd = endpoint.fileno()
    args = [driver, "linux-launch", program, str(fd), role, mode]
    worker = stack.enter_context(process(args, [fd], logs, name, env))
    endpoint.close()
    return worker


def start_keystore(driver, logs, stack, peer, root, mode):
    # The supervisor already holds the environment lock. Never pass the
    # entire store, Android /data, or access to the identity for writing.
    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    with ExitStack() as scope:
        parent = os.open(root, flags)
        scope.callback(os.close, parent)
        if mode == "create":
            os.mkdir("keystore", 0o700, dir_fd=parent)
        directory = os.open("keystore", flags, dir_fd=parent)
        scope.callback(os.close, directory)
        identity = os.open("identity", os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=parent)
        scope.callback(os.close, identity)
        if os.getenv("AETHER_TEST_RECOVER_IMPORT") == "1":
            files = set(os.listdir(directory))
            if len(files) != 2 or "owner" not in files or not any(
                    re.fullmatch(r"stage-[0-9a-f]{32}", name) for name in files):
                raise RuntimeError("missing interrupted publication")
        fd = peer.fileno()
        command = [driver, "keystore", str(fd), str(directory), str(identity), mode]
        environment = None
        if os.getenv("AETHER_TEST_INTERRUPT_IMPORT") == "1":
            if mode != "create" or not root.name.startswith("m05-interrupt-"):
                raise RuntimeError("interruption requires fresh disposable custody")
            build = subprocess.check_output(
                ["cargo", "test", "--locked", "--features", "keystore", "--lib",
                 "--no-run", "--message-format=json"], cwd=ROOT, text=True)
            executable, = [row["executable"] for row in map(json.loads, build.splitlines())
                           if row.get("executable") and row["target"]["name"] == "aether"]
            command = [executable, "--ignored", "--nocapture", "interrupt_locksettings_import"]
            environment = dict(os.environ, AETHER_TEST_IMPORT_CHANNEL=str(fd),
                               AETHER_TEST_IMPORT_DIRECTORY=str(directory),
                               AETHER_TEST_IMPORT_IDENTITY=str(identity))
        service = stack.enter_context(process(
            command, [fd, directory, identity], logs, "keystore", env=environment))
        peer.close()
    await_line(service, logs / "keystore.stdout", "keystore: registered")

    def shutdown():
        service.terminate()
        check_status(service, -15, "keystore at shutdown")
    return shutdown


GATEKEEPER_ROLES = ("gatekeeperd", "shell", "system_server", "system_server")


def start_gatekeeper(driver, logs, stack, peers, volume):
    peer, shell, system, revoked = peers

    def observe(channel, role, name, expected):
        fd = channel.fileno()
        child = stack.enter_context(process([driver, "gatekeeperd", str(fd), role, "observe"],
                                            [fd], logs, name))
        channel.close()
        check_status(child, 0, name)
        if (logs / (name + ".stdout")).read_text().strip() != expected:
            raise RuntimeError("unexpected GateKeeper visibility: " + name)

    # Only the dedicated directory crosses the service boundary.
    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    misc = os.open(volume / "misc", flags)
    try:
        try:
            os.mkdir("gatekeeper", 0o700, dir_fd=misc)
        except FileExistsError:
            pass
        directory = os.open("gatekeeper", flags, dir_fd=misc)
    finally:
        os.close(misc)
    try:
        info = os.fstat(directory)
        if info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode) != 0o700:
            raise RuntimeError("invalid GateKeeper storage")
        fd = peer.fileno()
        service = stack.enter_context(process([driver, "gatekeeperd", str(fd), str(directory)],
                                              [fd, directory], logs, "gatekeeper"))
    finally:
        os.close(directory)
        peer.close()
    await_line(service, logs / "gatekeeper.stdout", "gatekeeper: registered")
    observe(shell, "shell", "gatekeeper-shell", "not found")
    observe(system, "system_server", "gatekeeper-active", "found")

    def shutdown():
        service.terminate()
        check_status(service, -15, "gatekeeper at shutdown")
        observe(revoked, "system_server", "gatekeeper-revoked", "not found")
        if "gatekeeper: rejected" in (logs / "gatekeeper.stderr").read_text():
            raise RuntimeError("incomplete GateKeeper operation")
    return shutdown


AUDIO_ROLES = ("audioserver", "shell", "shell", "system_server")


def default_audio_volume(data):
    """Select a pinned oracle from the pre-boot input, never the observed count."""
    settings = runpy.run_path(str(HERE / "secure-settings.py"))["records"](data, secure=False)
    values = {name: (fields.get(b"package"), fields.get(b"value"))
              for name, fields in settings.items() if name.startswith(b"volume_music")}
    base = {b"volume_music": ((2, b"android"), (2, b"5"))}
    if values == base:
        return True
    for suffix in (b"ble_broadcast", b"bt_a2dp_hp", b"bt_a2dp", b"usb_headset", b"ble_headset"):
        base[b"volume_music_" + suffix] = ((2, b"android"), (2, b"3" if suffix == b"usb_headset" else b"2"))
    if values != base:
        raise RuntimeError("unknown persisted music volume profile")
    return False


def check_no_output(history, server, *, defaults_only=False, volume_transition=False):
    """Require the negative DEVICE_NONE differential, including all retries."""
    expected = Counter()
    codes = Counter()
    for line in (HERE / "audio-none.expected").read_text().splitlines():
        match = re.fullmatch(r"(no output code=(19|21) stream=(\d+) index=\d+) status=1", line)
        if not match:
            raise RuntimeError("invalid DEVICE_NONE fixture")
        request, code, stream = match.groups()
        # The AVD exercises each distinct input once. The hosted framework
        # repeats a subset while applying the same no-device configuration.
        # Both persisted volume profiles exercise the same 27 AVD inputs.
        # The extra updates precede Activity process creation.
        retries = 3 if defaults_only else 7
        times = {"3": 3, "9": retries, "10": retries, "11": retries}.get(stream, 1) if code == "19" else 1
        expected["audio: " + request] += times
        codes[code] += times
    if len(expected) != 27 or codes != {"19": 20 if defaults_only else 32, "21": 15}:
        raise RuntimeError("incomplete DEVICE_NONE fixture")
    lines = history.splitlines()
    observed = Counter()
    for position, line in enumerate(lines):
        if "audio: no output" in line:
            observed[line] += 1
            if line not in expected or position + 1 >= len(lines):
                raise RuntimeError(f"unexpected no-output request: {line}")
            code = line.split()[3].removeprefix("code=")
            if lines[position + 1] != f"audio: rejected node=1 code={code} exception=-3":
                raise RuntimeError(f"expected EX_ILLEGAL_ARGUMENT for {line}")
        elif "audio: rejected" in line and (position == 0 or lines[position - 1] not in expected):
            raise RuntimeError(f"unexpected audio rejection: {line}")
    if volume_transition:
        # A long first window can outlive the delayed volume configuration.
        # Require the independently verified settings transition AND the
        # exact late burst. Never choose the oracle from a request count.
        from datetime import datetime
        burst = [f"audio: no output code=19 stream={stream} index={index}"
                 for stream, index in ((11, 5), (10, 6), (9, 5))] * 5
        requests = [line for line in lines if "audio: no output" in line]
        if not defaults_only or requests[-15:] != burst:
            raise RuntimeError("unexpected delayed volume configuration")
        marker = "AudioSystem-JNI: Command failed for android_media_AudioSystem_setStreamVolumeIndex: "
        stamps = [datetime.strptime(line[6:18], "%H:%M:%S.%f")
                  for line in server.splitlines() if marker in line]
        if len(stamps) != 35 or (stamps[20] - stamps[0]).seconds < 28 or (stamps[20] - stamps[0]).seconds > 120:
            raise RuntimeError("missing delayed volume interval")
        expected.update(burst)
        codes["19"] += len(burst)
    if observed != expected:
        raise RuntimeError(f"no-output requests differ: missing={expected-observed} extra={observed-expected}")
    for code, method in (("19", "setStreamVolumeIndex"), ("21", "setVolumeIndexForAttributes")):
        marker = f"AudioSystem-JNI: Command failed for android_media_AudioSystem_{method}: "
        errors = [line.split(marker, 1)[1] for line in server.splitlines() if marker in line]
        if errors != ["-22"] * codes[code]:
            raise RuntimeError(f"expected BAD_VALUE for every {method}: {errors}")
    print(f"audio: verified {sum(codes.values())} DEVICE_NONE refusals against 27 distinct Android inputs")


def check_audio_topology(history, server):
    """The profile has no audio HAL. A policy key must never appear as a port."""
    queries = [line for line in history.splitlines() if line.startswith("audio: topology ")]
    pair = [f"audio: topology code={code} generation=1 count=0" for code in (44, 49)]
    if not queries or queries != pair * (len(queries) // 2):
        raise RuntimeError(f"incomplete empty audio topology: {queries}")
    if any(marker in server for marker in ("AudioSystem::listAudioPorts error",
                                            "AudioSystem::listAudioPatches error",
                                            "updateAudioPortCache: listAudio")):
        raise RuntimeError("framework rejected the audio topology")
    if history.count("audio: volume groups=15\n") != 1:
        raise RuntimeError("missing or repeated volume group enumeration")
    if (history.count("audio: AudioManager held\n") != 1
            or history.count("audio: AudioManager released\n") != 1
            or history.index("audio: AudioManager held") >= history.index("audio: AudioManager released")):
        raise RuntimeError("invalid AudioManager acquisition or release")
    if sorted(re.findall(r"^audio: absolute kind=(\d+) enabled=true group=7$", history, re.M)) != [
            "137", "138", "140", "146"]:
        raise RuntimeError("unexpected absolute volume drivers")
    if ("audio: system usages=1" not in history.splitlines()
            or "audio: accessibility uids=0" not in history.splitlines()):
        raise RuntimeError("missing system audio policy configuration")


def check_audio_ranges(history, launching_activity, installing):
    ranges = re.findall(r"audio: group=(\d+) maximum=(true|false) index=(-?\d+)", history)
    expected = [(str(group), maximum, "-1")
                for group in (3, 1, 13, 5, 6, 4, 8, 2, 7, 11, 12, 14)
                for maximum in ("true", "false")]
    # Installation can finish on either side of the asynchronous range check.
    # Once observed, require the entire sequence even without a launch.
    if launching_activity or (installing and len(ranges) > len(expected)):
        # AudioService.checkVolumeRangeInitialization after initStreamVolume.
        # Keep all 24 pre-init reads and require the five pairs in Java order.
        for group, high, low in ((2, 7, 1), (11, 7, 0), (7, 15, 0), (14, 5, 1), (1, 15, 1)):
            expected.extend([(str(group), "true", str(high)), (str(group), "false", str(low))])
    if ranges != expected or "audio: voice route has no admitted output" not in history:
        raise RuntimeError(f"unexpected initial volume ranges or routing: {history}")


def start_audio_policy(driver, logs, stack, peers, parameters, launching_activity, installing, defaults_only, visual_settings=None):
    owner, intruder, observer, revoked = peers

    def launch(channel, name, *args):
        fd = channel.fileno()
        child = stack.enter_context(process([driver, "audioserver", str(fd), *args], [fd], logs, name))
        channel.close()
        return child

    check_status(launch(intruder, "audio-intruder"), 1, "audio policy registration by shell")
    if "permission denied" not in (logs / "audio-intruder.stderr").read_text():
        raise RuntimeError("expected denial of audio policy registration")
    service = launch(owner, "audio", *(["--parameters"] if parameters else []))
    await_line(service, logs / "audio.stdout", "audio: registered")
    activation_event(logs, "audio.registered", service)
    check_status(launch(observer, "audio-active", "shell"), 0, "strategy lookup by shell")
    if ("audio: flinger visible" in (logs / "audio-active.stderr").read_text()) != parameters:
        raise RuntimeError("unexpected flinger publication")
    if not (logs / "audio-active.stdout").read_bytes():
        raise RuntimeError("missing audio strategy reply")

    def validate(pid):
        await_line(service, logs / "audio.stderr", "remaining=0")
        if parameters:
            await_line(service, logs / "audio.stderr", "audio: dose released handle=")
        history = (logs / "audio.stderr").read_text()
        if parameters:
            check_audio_ranges(history, launching_activity, installing)
            if launching_activity:
                check_audio_topology(history, (logs / "managed.stderr").read_text(errors="replace"))
        clients = re.findall(rf"audio: client uid=1000 pid={pid} handle=(\d+) node=(\d+)", history)
        released = re.findall(r"audio: released handle=(\d+) remaining=", history)
        if ([node for _, node in clients] != (["1", "2"] if parameters else ["1"])
                or sorted(released) != sorted(handle for handle, _ in clients)
                or not re.search(
                    r"audio: ports=false\naudio: volumes=false\naudio: strategies=11 uid=1000\n",
                    history.replace("audio: strategies=11 uid=2000\n", ""))):
            raise RuntimeError(f"incomplete audio policy lifetime: {history}")
        if parameters:
            keys = re.findall(r"^audio: (\S+) NO_INIT$", history, re.M)
            screen_keys = [key for key in keys if key.startswith("screen_state=")]
            if [key for key in keys if key not in screen_keys] != [
                    "BT_SCO=off", "A2dpSuspended=false", "LeAudioSuspended=false"]:
                raise RuntimeError(f"unexpected Bluetooth startup: {history}")
            if launching_activity and screen_keys != ["screen_state=on"] * 2:
                raise RuntimeError(f"unexpected display audio parameters: {screen_keys}")
            callbacks = re.findall(rf"audio: dose pid={pid} handle=(\d+) node=(\d+)", history)
            if len(callbacks) != 1:
                raise RuntimeError(f"unexpected SoundDose ownership: {history}")
            callback, child = callbacks[0]
            if (int(child) <= 2 or callback in released
                    or re.findall(r"audio: dose released handle=(\d+)", history) != [callback]
                    or re.findall(r"audio: dose enabled=(\w+)", history) != ["false"]):
                raise RuntimeError(f"unexpected SoundDose lifecycle: {history}")
            with (logs / "managed.stderr").open(errors="replace") as managed:
                marker = "AudioSystem-JNI: Command failed for android_media_AudioSystem_setParameters: "
                statuses = [line.split(marker, 1)[1].strip() for line in managed if marker in line]
                if statuses != ["-19"] * len(keys):
                    raise RuntimeError("expected one NO_INIT per global audio parameter")
        rejected = [line for line in history.splitlines() if "audio: rejected" in line]
        if parameters and installing:
            check_no_output(history, (logs / "managed.stderr").read_text(errors="replace"),
                            defaults_only=not launching_activity or defaults_only,
                            volume_transition=bool(visual_settings and defaults_only
                                                   and not default_audio_volume(visual_settings.read_bytes())))
        elif rejected:
            raise RuntimeError(f"{len(rejected)} rejected audio calls, see {logs / 'audio.stderr'}")

    def shutdown(pid, errors):
        try:
            validate(pid)
        except RuntimeError as error:
            # A failed contract still fails the test after independent
            # revocation checks, including a fresh service lookup.
            errors.append(error)
        activation_event(logs, "audio.before_shutdown", service)
        service.terminate()
        check_status(service, -15, "audio policy shutdown")
        check_status(launch(revoked, "audio-revoked", "system_server"), 0, "audio revocation")
        if (logs / "audio-revoked.stdout").read_bytes() or (logs / "audio-revoked.stderr").read_bytes():
            raise RuntimeError("audio policy survived shutdown")

    return shutdown


NETD_ROLES = ("netd", "shell", "shell", "system_server", "system_server")


def start_netd(driver, logs, stack, peers, dnsresolver):
    owner, intruder, *observers = peers

    def launch(channel, name, *args):
        fd = channel.fileno()
        child = stack.enter_context(process([driver, "netd", str(fd), *args], [fd], logs, name))
        channel.close()
        return child

    def observe(name, role, expected):
        stage = f"netd-{name}"
        check_status(launch(observers.pop(0), stage, role), 0, stage)
        if (logs / f"{stage}.stdout").read_text().strip() != f"netd: visible={expected}":
            raise RuntimeError(f"unexpected INetd visibility for {stage}")
        dns = "alive" if name == "active" and dnsresolver else "absent"
        if f"dnsresolver: {dns}" not in (logs / f"{stage}.stderr").read_text().splitlines():
            raise RuntimeError(f"unexpected IDnsResolver visibility for {stage}")
        admission = {"hidden": "PermissionDenied", "active": "active", "revoked": "NotConnected"}
        if f"netd control: {admission[name]}" not in (logs / f"{stage}.stderr").read_text().splitlines():
            raise RuntimeError(f"unexpected private INetd admission for {stage}")

    check_status(launch(intruder, "netd-intruder"), 1, "netd registered by shell")
    if "netd: permission denied" not in (logs / "netd-intruder.stderr").read_text():
        raise RuntimeError("expected Service Manager to refuse netd registration")
    service = launch(owner, "netd", *(["--dnsresolver"] if dnsresolver else []))
    await_line(service, logs / "netd.stdout", "netd: registered")
    observe("hidden", "shell", "false")
    observe("active", "system_server", "true")
    return service, observe


# Distinct endpoints for service ownership, registration denial, visibility and revocation.
VOLD_ROLES = ("vold", "shell", "shell", "system_server", "system_server", "system_server")


def directory_boot(snapshot, volume, published_code=False):
    # Called after installd verified the existing tree, under the environment lock.
    # Transfer inventory only. No volume, key or device descriptor enters vold.
    if volume.is_mount() or volume.stat().st_dev != volume.parent.stat().st_dev:
        raise RuntimeError("data must be a private directory")
    manifest = (snapshot / "manifest.txt").read_text().splitlines()
    paths = {line.split()[1] for line in manifest}
    metadata = any(p == "/metadata" or p.startswith("/metadata/") for p in paths)
    for root in (snapshot, volume.parent):
        try:
            (root / "metadata").lstat()
            metadata = True
        except FileNotFoundError:
            pass
    slot = any(p.startswith(("/dev/block", "/sys/firmware", "/vendor/bin/hw/android.hardware.boot"))
               for p in paths)
    if any(Path(p).name.startswith("fstab") for p in paths):
        raise RuntimeError("unexpected Android fstab in directory session")
    raw = (snapshot / "proc/mounts").read_bytes()
    if f"file /proc/mounts {hashlib.sha256(raw).hexdigest()} 0 0" not in manifest:
        raise RuntimeError("mounts differ from the projection")
    mounts = [line.split() for line in raw.decode().splitlines()]
    # The directory-backed profile adds exactly one virtual /data mount.
    # System and APEX mounts retain the original read-only invariant.
    readonly = mounts.copy()
    if published_code:
        data = ["data", "/data", "ext4", "rw", "0", "0"]
        if [row for row in mounts if row[1:2] == ["/data"]] != [data]:
            raise RuntimeError("expected exactly the session data mount")
        readonly.remove(data)
    if not readonly or any(len(row) != 6 or "ro" not in row[3].split(",") for row in readonly):
        raise RuntimeError("expected the verified read-only system and APEX mounts")
    targets = [src for src, _, _, flags, _, _ in mounts if src.startswith("/")
               and not {"bind", "ro"}.intersection(flags.split(","))]
    # fscrypt::IsFbeEnabled reads ro.crypto.type with default "none".
    # This profile admits only absence. Any value needs explicit review.
    areas = snapshot / "dev/__properties__"
    for area in areas.iterdir():
        if area.is_symlink() or not area.is_file():
            raise RuntimeError("unexpected property area")
        if b"ro.crypto.type\0" in area.read_bytes():
            raise RuntimeError("unexpected Android encryption property")
    # The owner of this directory layout has no fscrypt key slot. CE directories
    # and the host's APFS encryption are not Android keys.
    try:
        (volume / "misc/vold").lstat()
    except FileNotFoundError:
        policies = []
    else:
        raise RuntimeError("unexpected key store in directory session")
    if any(p.startswith("/data/misc/vold/") for p in paths):
        raise RuntimeError("unexpected key store in directory session")
    inventory = ["unknown" if slot else "absent", "unknown" if metadata else "absent",
                 str(len(targets)), ",".join(map(str, policies))]
    print(f"vold inventory: slot={inventory[0]} metadata={inventory[1]} "
          f"trim-targets={len(targets)} CE-policies={len(policies)}")
    return inventory


def storage_directory(stack, root, components):
    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    fd = os.open(root, flags)
    stack.callback(os.close, fd)
    for component in components:
        fd = os.open(component, flags, dir_fd=fd)
        stack.callback(os.close, fd)
    info = os.fstat(fd)
    if info.st_uid != os.geteuid() or stat.S_IMODE(info.st_mode) != 0o700:
        raise RuntimeError("non-private storage directory")
    return fd


def start_history(driver, logs, stack, peer, volume):
    with ExitStack() as scope:
        directory = storage_directory(scope, volume, ("misc_ce", "0", "storaged"))
        fd = peer.fileno()
        worker = stack.enter_context(process([driver, "storaged", str(fd), str(directory)],
                                             [fd, directory], logs, "storaged"))
        peer.close()
    await_line(worker, logs / "storaged.stdout", "storaged: registered")
    return worker


def start_vold(driver, logs, stack, peers, inventory, admission, media=None):
    owner, intruder, *observers = peers

    def launch(channel, name, args):
        fd = channel.fileno()
        inherit = [fd]
        if name == "vold" and admission is not None:
            inherit.append(admission.fileno())
            args = [*args, str(admission.fileno())]
            if media is not None:
                inherit.append(media)
                args.append(str(media))
        worker = stack.enter_context(process([driver, "vold", str(fd), *args], inherit, logs, name))
        channel.close()
        return worker

    def observe(name, role, code, expected):
        stage = f"vold-{name}"
        worker = launch(observers.pop(0), stage, [role, str(code)])
        check_status(worker, 0, stage)
        if (logs / f"{stage}.stdout").read_text().strip() != expected:
            raise RuntimeError(f"unexpected IVold response for {stage}")

    check_status(launch(intruder, "vold-intruder", inventory), 1, "vold registered by shell")
    if "vold: permission denied" not in (logs / "vold-intruder.stderr").read_text():
        raise RuntimeError("expected Service Manager to refuse vold registration")
    service = launch(owner, "vold", inventory)
    await_line(service, logs / "vold.stdout", "vold: registered")
    observe("hidden", "shell", 62, "None")
    observe("supports", "system_server", 62, "Some([0, 0, 0, 0, 0, 0, 0, 0])")
    observe("monitor", "system_server", 3, "Some([0, 0, 0, 0])")
    return service, observe


INSTALLD_ROLES = ("installd", "shell", "shell", "system_server", "system_server")


def start_installd(driver, logs, stack, peers, volume=None, reopen=False):
    if hashlib.sha256(SEAPP_CONTEXTS.read_bytes()).hexdigest() != SEAPP_CONTEXTS_DIGEST:
        raise RuntimeError("seapp_contexts differs from the reference image")
    owner, intruder, *observers = peers

    def launch(channel, name):
        storage = volume if name == "installd" else None
        if storage is None:
            storage = logs / f"{name}-data"
            storage.mkdir(mode=0o700)
        fd = channel.fileno()
        args = [driver, "installd", str(fd), str(storage), str(SEAPP_CONTEXTS)]
        if volume and reopen and name == "installd":
            args.append("--reopen")
        worker = stack.enter_context(process(args, [fd], logs, name))
        channel.close()
        return worker

    def observe(name, role, expected):
        channel = observers.pop(0)
        fd = channel.fileno()
        worker = stack.enter_context(process(
            [driver, "installd-observer", str(fd), role], [fd], logs, f"installd-{name}"))
        channel.close()
        check_status(worker, 0, f"installd observer {name}")
        observed = (logs / f"installd-{name}.stdout").read_text().strip()
        if observed != f"installd: {expected}":
            raise RuntimeError(f"installd {name}: expected {expected!r}, observed {observed!r}")

    check_status(launch(intruder, "installd-intruder"), 1, "installd registered by another role")
    if "installd: permission denied" not in (logs / "installd-intruder.stderr").read_text():
        raise RuntimeError("the Service Manager did not refuse the intruder")
    service = launch(owner, "installd")
    await_line(service, logs / "installd.stdout", "installd: registered")
    observe("hidden", "shell", "not found")
    observe("active", "system_server", "status 0")
    return service, observe


# The service, an intruder that runs the same program, and three observers.
HEALTH_INFO = 12
HEALTH_ROLES = ("hal_health_default", "installd", "installd", "system_server", "system_server")


def start_health(driver, logs, stack, peers):
    """Run the battery HAL of the session, and give what observes it."""
    owner, intruder, *observers = peers

    def launch(channel, name):
        fd = channel.fileno()
        worker = stack.enter_context(process([driver, "health", str(fd)], [fd], logs, name))
        channel.close()
        return worker

    def observe(name, role, codes):
        channel = observers.pop(0)
        fd = channel.fileno()
        worker = stack.enter_context(process(
            [driver, "health-observer", str(fd), role, *map(str, codes)], [fd], logs, f"health-{name}"))
        channel.close()
        check_status(worker, 0, f"health observer {name}")
        lines = (logs / f"health-{name}.stdout").read_text().splitlines()
        return {int(line.split()[0]): line.split(maxsplit=1)[1] for line in lines}

    check_status(launch(intruder, "health-intruder"), 1, "battery HAL registered by another role")
    if "health: permission denied" not in (logs / "health-intruder.stderr").read_text():
        raise RuntimeError("the Service Manager did not refuse the intruder")
    service = launch(owner, "health")
    await_line(service, logs / "health.stdout", "health: registered")
    if observe("hidden", "installd", [HEALTH_INFO]) != {HEALTH_INFO: "not found"}:
        raise RuntimeError("the battery HAL was shown to a role that cannot find it")
    return service, observe


def start_lmkd(driver, logs, stack, channel, areas="-", properties=None, script=None, budget=(), name="lmkd"):
    """Run the lmkd of the session until its channel closes."""
    granted = [end.fileno() for end in (channel, properties, script) if end]
    number = lambda end: str(end.fileno()) if end else "-"
    worker = stack.enter_context(process(
        [driver, "lmkd", number(channel), str(areas), number(properties), number(script),
         *map(str, budget)], granted, logs, name))
    for end in (channel, properties, script):
        if end:
            end.close()
    await_line(worker, logs / f"{name}.stdout", "lmkd: ready")
    return worker


# Files SystemServer rewrites through ResilientAtomicFile, with the mode each
# one ends up with in the reference. The reserve copy repeats both.
USER_RECORDS = {"/data/system/users/0.xml": 0o771, "/data/system/users/userlist.xml": 0o771}
PACKAGE_RECORDS = {"/data/system/packages.xml": 0o660,
                   "/data/system/users/0/package-restrictions.xml": 0o660}


USER_ZERO = "/data/system/users/0.xml"


def sealed_inventory(user_store):
    head = (user_store / "anchor/head").read_bytes()
    manifest = (user_store / "objects" / ("m-" + head[-32:].hex())).read_bytes()
    if hashlib.sha256(manifest).digest() != head[-32:]:
        raise RuntimeError("manifest hash differs from committed head")
    committed = {}
    cursor = 32
    while cursor < len(manifest):
        size, = struct.unpack_from("<H", manifest, cursor)
        cursor += 2
        name = manifest[cursor:cursor + size].decode()
        cursor += size
        digest = manifest[cursor:cursor + 32].hex()
        committed[name] = (digest, *struct.unpack_from("<QI", manifest, cursor + 32))
        cursor += 44
    return committed


def package_commit_complete(records):
    # ResilientAtomicFile can publish a backup before either new copy is
    # durable. Require the same sealed object and mode for both copies.
    for path, mode in PACKAGE_RECORDS.items():
        current = records.get(path)
        if (not current or current[2] != mode or current != records.get(path + ".reservecopy")
                or path.removesuffix(".xml") + "-backup.xml" in records):
            return False
    return True


def await_user_commit(user_store, previous, logs, timeout=5, *, packages=False):
    # UserManagerService.onUserLoggedIn schedules a deferred write. Observe
    # the directory, because each commit atomically replaces anchor/head.
    # Register before reading to cover publication during observer setup.
    deadline = time.monotonic() + timeout
    with ExitStack() as stack:
        anchor = os.open(user_store / "anchor", os.O_DIRECTORY | os.O_NOFOLLOW)
        stack.callback(os.close, anchor)
        queue = stack.enter_context(closing(select.kqueue()))
        change = select.kevent(anchor, filter=select.KQ_FILTER_VNODE,
                               flags=select.KQ_EV_ADD | select.KQ_EV_CLEAR,
                               fflags=select.KQ_NOTE_WRITE)
        queue.control([change], 0, 0)
        while True:
            records = sealed_inventory(user_store)
            current = records.get(USER_ZERO)
            if (current and current != previous and USER_ZERO + ".backup" not in records
                    and current == records.get(USER_ZERO + ".reservecopy")
                    and (not packages or package_commit_complete(records))):
                activation_event(logs, "user.login.committed")
                return
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not queue.control(None, 1, remaining):
                raise RuntimeError("incomplete protected records at shutdown")


def check_sealed_records(snapshot, user_store, records):
    """Every record and its reserve are committed, identical and nothing else is."""
    committed = sealed_inventory(user_store)
    if set(committed) != {path + suffix for path in records for suffix in ("", ".reservecopy")}:
        raise RuntimeError(f"unexpected protected entries: {sorted(committed)}")
    for name, (digest, inode, mode) in sorted(committed.items()):
        path = name.removesuffix(".reservecopy")
        sealed = user_store / "objects" / ("b-" + digest)
        data = (snapshot / name[1:]).read_bytes()
        if (mode != records[path] or sealed.stat().st_ino != inode or sealed.read_bytes() != data
                or data != (snapshot / path[1:]).read_bytes() or data[:4] != b"ABX\0"):
            raise RuntimeError("unexpected protected content or metadata for " + name)
        print(f"SystemServer committed {name} mode={mode:o} bytes={len(data)} digest={digest}")


def activity_uid(service, flags, package="dev.aether.activityprobe"):
    created = re.findall(rf'CreateArgs \{{ uuid: None, package: "{re.escape(package)}", user: 0, '
                 rf'flags: {flags}, app: (\d+), .*?target_sdk: 35 .*?status: Ok\(\(\)\)', service)
    if len(set(created)) != 1 or not 10000 <= int(created[0]) <= 19999:
        raise RuntimeError("missing or conflicting Activity Probe identity")
    return created[0]


def check_package_settings(logs, snapshot, user_store, transcript, system_providers, tethering, module_metadata, fused_location, activity=None):
    """PackageManager stored its settings, then published itself."""
    failures = [line for line in transcript.splitlines() if any(mark in line for mark in (
        "Failed to verity-protect package", "Failed to write reserve copy", "Unable to write package manager",
        "Failed to write packages.list", "SELinux context", "Unable to backup package"))]
    if failures:
        raise RuntimeError(f"PackageManager could not store its settings: {failures}")
    check_sealed_records(snapshot, user_store, USER_RECORDS | PACKAGE_RECORDS)
    service = (logs / "installd.stderr").read_text()
    apps = dict(re.findall(r'CreateArgs \{ uuid: None, package: "([^"]+)", user: 0, flags: 3, app: (\d+),', service))
    expected = {"android": ("/data/system", "platform:privapp:targetSdkVersion=35:partition=system")}
    for package, parent, seinfo in (
            ("android.ext.services", "user", "default:privapp"), ("android.ext.shared", "user_de", "platform"),
            ("com.android.adservices.api", "user", "default:privapp"),
            ("com.android.packageinstaller", "user_de", "platform:privapp"),
            ("com.android.permissioncontroller", "user_de", "platform:privapp"),
            ("com.android.safetycenter.resources", "user_de", "default:privapp"),
            ("com.android.sdksandbox", "user", "sdk_sandbox")):
        expected[package] = (f"/data/{parent}/0/{package}", f"{seinfo}:targetSdkVersion=10000:partition=system")
    if system_providers:
        for package in PROVIDER_PACKAGES:
            expected[package] = (f"/data/user_de/0/{package}", "platform:privapp:targetSdkVersion=35:partition=system")
    if tethering:
        expected["com.android.connectivity.resources"] = (
            "/data/user_de/0/com.android.connectivity.resources", "default:privapp:targetSdkVersion=10000:partition=system")
    if module_metadata:
        expected[MODULE["PACKAGE"]] = ("/data/user/0/" + MODULE["PACKAGE"],
                                       "default:targetSdkVersion=10000:partition=product")
    if fused_location:
        expected[FUSED["PACKAGE"]] = ("/data/user_de/0/" + FUSED["PACKAGE"],
                                      "platform:privapp:targetSdkVersion=35:partition=system")
    probe = installed_package(activity)
    reopened_probe = bool(activity and (len(activity) == 3 or HOME_PROFILE))
    if activity:
        expected[probe] = ("/data/user/0/" + probe, "default:targetSdkVersion=10000")
        apps[probe] = activity_uid(service, 3 if reopened_probe else 1, probe)
    if HOME_PROFILE:
        expected[HOME] = ("/data/user/0/" + HOME, "default:targetSdkVersion=10000")
        apps[HOME] = activity_uid(service, 3 if len(activity) == 3 else 1, HOME)
        if apps[HOME] != "10010" or apps[probe] != "10009":
            raise RuntimeError("unexpected HOME or Activity identity")
    listed = {}
    for line in (snapshot / "data/system/packages.list").read_text().splitlines():
        package, uid, debuggable, path, seinfo, *extra = line.split(" ")
        # Settings.writePackageListLPr writes longVersionCode in extra[2].
        # The target SDK is checked independently via installd CreateArgs.
        if package in listed:
            raise RuntimeError(f"duplicate packages.list entry: {package}")
        if activity and package in (probe, HOME) and extra != ["none", "0", "1", "1", "@null"]:
            raise RuntimeError("unexpected Activity Probe groups, profile flags, version or installer")
        if module_metadata and package == MODULE["PACKAGE"] and extra[2:3] != ["35"]:
            raise RuntimeError("unexpected ModuleMetadata version")
        if fused_location and package == FUSED["PACKAGE"] and (uid != "1000" or extra[2:3] != ["35"]):
            raise RuntimeError("unexpected FusedLocation identity or version")
        # The sandbox has an identity of its own, but no app data to prepare.
        if debuggable != "0" or (uid != apps.get(package) and package != "com.android.sdksandbox"):
            raise RuntimeError(f"packages.list differs from what installd was asked: {line}")
        listed[package] = (path, seinfo)
    if listed != expected:
        raise RuntimeError(f"unexpected packages.list: {sorted(listed.items() ^ expected.items())}")
    missing = [marker for marker in ("StartPackageManagerService took to complete",
                                     "StartUserManagerService took to complete",
                                     "InitAttributerCache took to complete", "SystemServerTiming: SetSystemProcess",
                                     f"Deferred reconcileAppsData finished {7 + int(tethering) + int(module_metadata) + int(reopened_probe) + int(HOME_PROFILE and len(activity) == 3)} packages") if marker not in transcript]
    if missing:
        raise RuntimeError(f"SystemServer stopped before publishing the ActivityManager: {missing}")
    print("PackageManager stored its settings and published itself")


def check_lmkd_boot(logs, areas, transcript, pid, deaths):
    """The ActivityManager reached lmkd and registered the system process."""
    service = "".join((logs / f"{name}.stderr").read_text()
                      for name in ("lmkd", "lmkd-restarted") if (logs / f"{name}.stderr").exists())
    connections = service.count(f"data connection established with {pid}\n")
    if connections != 1 + deaths or transcript.count("Connection with lmkd established") != 1 + deaths:
        raise RuntimeError(f"unexpected connections to lmkd: {service}")
    if f"registered 'system_server' ({pid}) at -900" not in service:
        raise RuntimeError(f"the ActivityManager did not register the system process: {service}")
    if any(mark in service for mark in ("ended", "ignored", "invalid", "cannot", "could not", "not a process")):
        raise RuntimeError(f"lmkd refused or ended something: {service}")
    if ("Lost connection to lmkd" in transcript) != bool(deaths):
        raise RuntimeError("unexpected loss of lmkd")
    value = property_value((areas / "u:object_r:system_lmk_prop:s0").read_bytes(), b"sys.lmk.reportkills")
    if value != b"1":
        raise RuntimeError(f"lmkd did not say that it reports what it ends: {value}")
    print("The ActivityManager reached lmkd and registered the system process"
          + (", and reached it again after its death" if deaths else ""))
    # What comes after lmkd in the original boot: the display gives its threads
    # their group, and the services that bring up the others are done.
    if len(re.findall(r"setThreadGroupAndCpuset tid=\d+ grp=5", transcript)) != 3:
        raise RuntimeError("the boot did not reach the scheduler policies of the display")
    if "startBootstrapServices took to complete" not in transcript:
        raise RuntimeError("the bootstrap services did not all start")
    print("SystemServer started all of its bootstrap services")
    # BatteryService waits for the first report of the battery HAL.
    health = (logs / "health.stderr").read_text()
    if health.count(" registered") != 1 or "cannot" in health:
        raise RuntimeError(f"unexpected callbacks of the battery HAL: {health}")
    for mark in ("health: Waited ", "StartBatteryService took to complete", "startCoreServices took to complete"):
        if mark not in transcript:
            raise RuntimeError(f"the core services did not all start: {mark}")
    print("SystemServer started all of its core services and knows the battery")


# The methods of IHealth whose answer depends on the battery, and the ones that
# answer otherwise here. The host reports no charge counter and no average
# current, and a host service answers an unknown method with an exception where
# the NDK answers with a transport error.
HEALTH_READINGS = {5: "getCurrentNowMicroamps", 7: "getCapacity", 9: "getChargeStatus"}
HEALTH_DIVERGENCES = {4: "getChargeCounterUah", 6: "getCurrentAverageMicroamps", 99: "unknown method"}
HEALTH_UNSUPPORTED = "fffffff9 00000000 00000000 00000000"


def health_answers():
    """The answers of the reference by method."""
    rows = (HERE / "health.expected").read_text().splitlines()
    return {int(row.split()[0]): row.split(maxsplit=1)[1] for row in rows}


def check_health(observed, expected):
    """The battery HAL answered what the original answers, about this host."""
    if observed.keys() != expected.keys():
        raise RuntimeError(f"the battery HAL did not answer everything: {sorted(observed)}")
    words = [int(word, 16) for word in observed[HEALTH_INFO].split()]
    # Status, presence and size, then four chargers, two limits, status, health,
    # presence and level.
    info = words[3:]
    if words[:2] != [0, 1] or words[2] != 4 * len(words[2:]) or len(info) < 26:
        raise RuntimeError(f"HealthInfo is not a parcelable: {observed[HEALTH_INFO]}")
    ac, status, present, level = info[0], info[6], info[8], info[9]
    if ac not in (0, 1) or present not in (0, 1) or level > 100:
        raise RuntimeError(f"HealthInfo makes no sense: {observed[HEALTH_INFO]}")
    if status not in ((2, 3, 4, 5) if present else (1,)) or (status == 3) != (present and not ac):
        raise RuntimeError(f"HealthInfo contradicts itself: {observed[HEALTH_INFO]}")
    for code, answer in observed.items():
        if code == HEALTH_INFO:
            continue
        if code in HEALTH_DIVERGENCES:
            same = answer == HEALTH_UNSUPPORTED
        elif code in HEALTH_READINGS:
            same = answer.split()[0] == "00000000" and len(answer) == len(expected[code])
            same = same or (not present and answer == HEALTH_UNSUPPORTED)
        else:
            same = answer == expected[code]
        if not same:
            raise RuntimeError(f"method {code} of IHealth: expected {expected[code]}, observed {answer}")
    print(f"The battery HAL answered {len(observed)} methods like the original, "
          f"{len(HEALTH_DIVERGENCES)} of them as listed differences")


def check_installd_boot(logs, transcript, dead, system_providers, provider_ran, deferred=(), volume=None, fused_location=False, activity=None):
    """What PackageManager observed of installd, and what installd left behind."""
    service = (logs / "installd.stderr").read_text()
    if dead:
        count = 7 if system_providers else 5
        missing = [marker for marker in ("installd died; reconnecting", "installd not found; trying again",
                                         f"reconcileAppsData finished {count} packages") if marker not in transcript]
        if missing or "CreateArgs" in service:
            raise RuntimeError(f"PackageManager did not observe the death of installd: {missing}")
        print("PackageManager saw installd die, looked for it again and left the app data unprepared")
        return
    if "failed" in service or "Err(" in service or "InstallerException" in transcript:
        raise RuntimeError("a call to installd failed")
    packages = {"android", "android.ext.services", "android.ext.shared", "com.android.permissioncontroller",
                "com.android.safetycenter.resources", *deferred}
    if system_providers:
        packages.update(PROVIDER_PACKAGES)
    if fused_location:
        packages.add(FUSED["PACKAGE"])
    data = volume or logs / "installd-data"
    probe = installed_package(activity)
    installing = activity and len(activity) == 2
    if activity:
        flags = 1 if installing and not HOME_PROFILE else 3
        probe_uid = activity_uid(service, flags, probe)
        published = list((data / "app").glob(f"~~*/{probe}-*/base.apk"))
        if (len(published) != 1 or hashlib.sha256(published[0].read_bytes()).hexdigest() != activity[1]
                or any((data / "app").glob("vmdl*.tmp"))):
            raise RuntimeError("Activity Probe code or stage inventory mismatch")
        packages.add(probe)
    if HOME_PROFILE:
        packages.add(HOME)
        home_apk, = (data / "app").glob("~~*/dev.aether.home-*/base.apk")
        if hashlib.sha256(home_apk.read_bytes()).hexdigest() != HOME_HASH:
            raise RuntimeError("unexpected installed HOME")
    for parent, children in (("data", {"cache", "code_cache"}), ("user_de/0", {"cache", "code_cache"}),
                             ("misc/profiles/cur/0", set()), ("misc/profiles/ref", set())):
        found = {entry.name: {child.name for child in entry.iterdir()} for entry in (data / parent).iterdir()}
        expected = {package: children for package in packages}
        if installing and parent == "data":
            # At install time only DE is prepared for the locked user.
            del expected[HOME if HOME_PROFILE else probe]
        if parent == "user_de/0" and provider_ran:
            # The provider ran, and keeps its database with what does not wait for the user.
            expected["com.android.providers.settings"] = children | {"databases"}
        if found != expected:
            raise RuntimeError(f"unexpected app data under {parent}: {found}")
    apps = dict(re.findall(r'CreateArgs \{ uuid: None, package: "([^"]+)", user: 0, flags: 3, app: (\d+),', service))
    if activity:
        apps[probe] = probe_uid
    if HOME_PROFILE:
        apps[HOME] = activity_uid(service, 1 if installing else 3, HOME)
    for package, app in apps.items():
        app = int(app)
        cache = app + 10000 if app >= 10000 else app
        shared = app + 40000 if app >= 10000 else app
        label = {"android": "system_app_data_file:s0",
                 "com.android.providers.settings": "system_app_data_file:s0",
                 FUSED["PACKAGE"]: "system_app_data_file:s0",
                 "com.android.shell": "shell_data_file:s0",
                 "android.ext.shared": "app_data_file:s0:c512,c768",
                 "com.android.packageinstaller": "app_data_file:s0:c512,c768",
                 HOME: "app_data_file:s0:c10,c256,c512,c768",
                 probe: f"app_data_file:s0:c{(app - 10000) % 256},c{256 + (app - 10000) // 256},c512,c768",
                 MODULE["PACKAGE"]: f"app_data_file:s0:c{app - 10000},c256,c512,c768",
                 "com.android.permissioncontroller":
                     f"privapp_data_file:s0:c{app - 10000},c256,c512,c768"}.get(
                         package, "privapp_data_file:s0:c512,c768")
        profile = "u:object_r:user_profile_data_file:s0"
        expected = {f"misc/profiles/cur/0/{package}": f"{app} {app} 700 {profile}",
                    f"misc/profiles/ref/{package}": f"1000 {shared} 770 {profile}"}
        for parent in ("data", "user_de/0"):
            if installing and package == (HOME if HOME_PROFILE else probe) and parent == "data":
                continue
            expected[f"{parent}/{package}"] = f"{app} {app} 700 u:object_r:{label}"
            for name in ("cache", "code_cache"):
                expected[f"{parent}/{package}/{name}"] = f"{app} {cache} 2771 u:object_r:{label}"
        for path, identity in expected.items():
            observed = subprocess.run(["xattr", "-p", "aether.android.inode", data / path],
                                      capture_output=True, text=True, check=True).stdout.strip()
            if observed != identity:
                raise RuntimeError(f"{path}: expected {identity!r}, observed {observed!r}")
    print(f"installd prepared the app data of {len(packages)} packages for PackageManager, "
          "with the owners, modes and labels of the reference Android")


def start_apex_provider(driver, logs, env, stack, provider):
    service = launch_apex_worker(driver, logs, env, stack, provider, "apex-service", "apexd", "-", "provider")
    await_line(service, logs / "provider.stdout", "apex-service: registered immutable inventory")
    return service


def apex_service(driver, logs, env, stack, peers, expected=(ART_APEX,)):
    provider, denied, authorized, observer = peers
    service = start_apex_provider(driver, logs, env, stack, provider)
    shell = launch_apex_worker(driver, logs, env, stack, denied, "apex-query", "shell", "hidden", "shell")
    check_status(shell, 0, "unprivileged APEX discovery")
    system = launch_apex_worker(driver, logs, env, stack, authorized,
                                "apex-query", "system_server", "active", "system")
    check_status(system, 0, "authenticated APEX query")
    observed = [line for line in (logs / "system.stdout").read_text().splitlines() if "\t" in line]
    assert observed == ["\t".join((*row, row[2])) for row in expected], observed
    service.kill()
    check_status(service, -9, "APEX provider")
    remaining = launch_apex_worker(driver, logs, env, stack, observer,
                                   "apex-query", "system_server", "revoked", "observer")
    check_status(remaining, 0, "APEX discovery after provider death")
    print(f"APEX service: {len(expected)} projected archives discovered by system_server, hidden from shell, "
          "removed after death")


def binder_files(driver, logs, allow_reply):
    logs.mkdir(parents=True)
    source = logs / "fixture.txt"
    source.write_bytes(b"binder-grant\n")
    with ExitStack() as stack:
        roles = ("servicemanager", "shell")
        broker, (server_end, client_end), _ = domain(driver, roles, logs, stack)

        def launch(endpoint, role, stage):
            args, fds = command(driver, endpoint, role, stage)
            with source.open("rb") as file:
                # Each sender receives its own file description under an explicit grant.
                number = file.fileno()
                guest = stack.enter_context(process(
                    [*args, str(number)], [*fds, number], logs, stage))
            endpoint.close()
            return guest

        server = launch(server_end, roles[0], "file-server")
        await_line(server, logs / "file-server.stdout", "file server ready")
        stage = "file-client" if allow_reply else "file-no-accept"
        client = launch(client_end, roles[1], stage)
        check_status(client, 0, stage)
        check_status(server, 0, "file server")
        check_status(broker, 0, "file authority")
        client_output = (logs / f"{stage}.stdout").read_text()
        assert "Android fd use denied" in client_output
        if allow_reply:
            assert "granted read-only FD received with CLOEXEC" in client_output
        else:
            assert "reply FD rejected without opt-in" in (logs / "file-server.stdout").read_text()
    print(f"binder files: native descriptor grant and policy checked; recipient opted in={allow_reply}")


def verify_property_timeout(stalled, client, limit, logs):
    # Bound receipt of both fields, independent of when the owner joins.
    with stalled, client, stalled.makefile("rb") as response:
        for size, expected in ((4, struct.pack("<I", 0x0008)), (1, b"")):
            remaining = limit - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("property negative control")
            stalled.settimeout(remaining)
            if response.read(size) != expected:
                raise RuntimeError("invalid incomplete property response")
            if time.monotonic() > limit:
                raise TimeoutError("property negative control")
    activation_event(logs, "property.incomplete.verified")
    print("property wire: incomplete request timed out while other participants progressed")


def check_property_wire(launch, logs, stack):
    observer = stack.enter_context(launch("observe"))
    await_line(observer, logs / "properties-observe.stdout", "waiting for creation")
    first = stack.enter_context(launch("first"))
    check_status(first, 0, "shell property policy and creation")
    await_line(observer, logs / "properties-observe.stdout", "global serial published first")
    second = stack.enter_context(launch("second"))
    check_status(second, 0, "shell property update")
    check_status(observer, 0, "Bionic serial observer")
    assert "record serial published second" in (logs / "properties-observe.stdout").read_text()
    print("property wire: write allowed and denied, invalid name/value, global and record wakes")


def stage_readiness_areas(snapshot, artifacts):
    areas = snapshot / "dev/__properties__"
    for name, digest in (
        ("servicemanager_prop", "c40df0c5c6230e467ca230adf4ab2954974910b1bb17b6ae6ad5adcb390d09fd"),
        ("property_service_version_prop", "dda9b82b73d02e1203084e19060ab54350b898c3308d0e1c8afdda3aa043e66d"),
    ):
        data = (artifacts / name).read_bytes()
        if len(data) != 128 * 1024 or hashlib.sha256(data).hexdigest() != digest:
            raise RuntimeError(f"reference property area differs: {name}")
        guest_path = f"dev/__properties__/u:object_r:{name}:s0"
        (snapshot / guest_path).write_bytes(data)
        if name == "property_service_version_prop":
            with (snapshot / "manifest.txt").open("a") as manifest:
                manifest.write(f"file /{guest_path} {digest} 0 0\n")
    return areas


def surface_compositor(driver, logs, artifacts, layers=False, revoke_layers=False, isolation=None):
    """Drive the hosted AIDL service using the framework's native Binder wire."""
    logs = logs.resolve()
    logs.mkdir(parents=True)
    snapshot = logs / "session"
    ARTIFACTS["clone"](ROOT / "target/differential/aet-029/property-snapshot", snapshot)
    areas = stage_readiness_areas(snapshot, artifacts)
    ready_area = areas / "u:object_r:servicemanager_prop:s0"
    serial_area = areas / "properties_serial"
    env = dict(os.environ, AETHER_TEST_SESSION_PROPERTIES=str(snapshot))
    roles = ("servicemanager", "system_server", "shell")
    with ExitStack() as stack:
        address, property_manager = [stack.enter_context(end) for end in socket.socketpair()]
        property_peer, property_client = [stack.enter_context(end) for end in socket.socketpair()]
        control, broker_control = [stack.enter_context(end) for end in socket.socketpair()]
        with ready_area.open("r+b") as context, serial_area.open("r+b") as serial:
            broker, (owner, system, shell), notify = domain(
                driver, roles, logs, stack, manager_notify=True,
                readiness=(address, context, serial),
                properties=(areas, [(property_peer, "system_server")], None),
                display_owner=1, display_control=broker_control)
        address.close()
        property_peer.close()
        property_client.close()
        broker_control.close()
        control.settimeout(3)
        fds = (owner.fileno(), notify.fileno(), property_manager.fileno())
        manager = stack.enter_context(process(
            [driver, "linux-launch", "binder-service-manager", "remote", *map(str, fds)],
            fds, logs, "manager", env))
        owner.close()
        notify.close()
        property_manager.close()
        await_line(broker, logs / "authority.stderr", "surfaceflinger: registered private session compositor")

        args, fds = command(driver, shell, "shell", "surface-denied")
        negative = stack.enter_context(process(args, fds, logs, "denied"))
        shell.close()
        check_status(negative, 0, "SurfaceFlinger shell control")
        mode = "surface-layers" if layers else "surface-listeners"
        args, fds = command(driver, system, "system_server", mode)
        probe = stack.enter_context(process(args, fds, logs, "surface"))
        system.close()
        if layers:
            await_line(probe, logs / "surface.stdout", "geometry transaction accepted")
            await_line(broker, logs / "authority.stderr", "updated layer \"AetherSceneProbeChild#")
            changes = (logs / "authority.stderr").read_text()
            assert ("position=[12.0, 21.0] z=7 crop=[0, 0, 100, 90] "
                    "alpha=0.5 hidden=false hidden_by_policy=true") in changes
            parent = re.search(r'created layer "AetherSceneProbeParent#(\d+)" parent=None', changes)
            assert parent and re.search(
                rf'created layer "AetherSceneProbeChild#\d+" parent=Some\({parent[1]}\)', changes)
            if isolation:
                isolation.wait(timeout=12)
            if revoke_layers:
                control.sendall(b"\x01")
                ack = control.recv(1)
                assert ack == b"\x01", f"display revocation acknowledgement: {ack!r}"
                await_line(broker, logs / "authority.stderr", "revoked 2 scene layers")
            if isolation:
                isolation.wait(timeout=12)
            probe.stdin.write(b"r" if revoke_layers else b"x")
            probe.stdin.flush()
            check_status(probe, 0, "SurfaceFlinger logical layers")
            if not revoke_layers:
                await_line(broker, logs / "authority.stderr", 'destroyed layer "AetherSceneProbeParent#')
                await_line(broker, logs / "authority.stderr", 'destroyed layer "AetherSceneProbeChild#')
                assert "revoked 2 scene layers" not in (logs / "authority.stderr").read_text()
            observed = (logs / "surface.stdout").read_text()
            assert "references released" in observed
            if revoke_layers:
                assert "revoked connection denied" in observed
            print(observed.strip())
            print((logs / "denied.stdout").read_text().strip())
            manager.kill()
            check_status(manager, -9, "original Service Manager")
            check_status(broker, 0, "compositor authority cleanup")
            return
        await_line(probe, logs / "surface.stdout", "surface-probe: actual display 0 at 1080x2400; no windows")
        control.sendall(b"\x01")
        assert control.recv(1) == b"\x01"
        check_status(probe, 0, "SurfaceFlinger listener lifecycle")
        observed = (logs / "surface.stdout").read_text()
        assert "surface-probe: revoked display removed" in observed
        assert "surface-probe: listener removed" in observed
        assert "surface-vsync: one-shot ordering concurrency cancel idle ok" in observed
        assert "surface-vsync: both subscriptions revoked" in observed
        print(observed.strip())
        print((logs / "denied.stdout").read_text().strip())
        manager.kill()
        check_status(manager, -9, "original Service Manager")
        check_status(broker, 0, "compositor authority cleanup")


def reference_properties(logs):
    logs = logs.resolve()
    logs.mkdir(parents=True)
    reference = HERE / "reference.sh"
    subprocess.run([reference, "check"], check=True)
    serial = subprocess.check_output([reference, "serial"], text=True).strip()
    sdk = Path(os.environ.get("ANDROID_HOME", os.environ.get(
        "ANDROID_SDK_ROOT", str(Path.home() / "Library/Android/sdk"))))
    adb = [sdk / "platform-tools/adb", "-s", serial]
    local = ROOT / "target/differential/aet-030/session-properties-probe"
    remote = "/data/local/tmp/aether-diff-session-properties-probe"
    subprocess.run([*adb, "push", local, remote], check=True)
    source = subprocess.check_output([*adb, "shell", "sha256sum", remote], text=True).split()[0]
    assert hashlib.sha256(local.read_bytes()).hexdigest() == source
    print(f"reference probe sha256={source}")
    try:
        with ExitStack() as stack:
            check_property_wire(
                lambda stage: process([*adb, "shell", remote, stage], [], logs, f"properties-{stage}"),
                logs, stack,
            )
    finally:
        subprocess.run([*adb, "shell", remote, "clear"], check=True)
        subprocess.run([*adb, "shell", "rm", remote], check=True)


BOOTSTRAP_TIMEOUTS = {
    "permission-class": (
        "PackageManagerTiming: createSubComponents",
        "ClassNotFoundException: com.android.permission.persistence.RuntimePermissionsPersistence",
    ),
    "compiler-settings": (
        "Setting new display group 0 for display 0", "WaitForDisplay took to complete",
        "StartPackageManagerService", "PMS compiler filter settings are bad.",
        "com.android.server.pm.PackageManagerService.main(",
    ),
    "display-charset-jni": (
        "AetherDisplay: private display disconnect registered on MessageQueue",
        "DisplayDeviceRepository: Display device added:",
        'uniqueId="local:0", 1080 x 2400', "supportedHdrTypes=[]", "density 420",
        "FLAG_ALLOWED_TO_BE_DEFAULT_DISPLAY, FLAG_ROTATES_WITH_CONTENT, FLAG_TRUSTED",
        "Setting new display group 0 for display 0", "WaitForDisplay",
        "android.util.CharsetUtils.toModifiedUtf8Bytes(",
    ),
    "display-enumeration-jni": (
        "AetherDisplay: private display disconnect registered on MessageQueue",
        "StartDisplayManager took to complete", "WaitForDisplay",
        "No implementation found for long[] com.android.server.display.DisplayControl.nativeGetPhysicalDisplayIds(",
    ),
    "display-events-jni": (
        "AetherDisplay: logical display 0 1080x2400 density=420, no layer backend",
        "StartDisplayManager took to complete", "WaitForDisplay",
        "No implementation found for long android.view.DisplayEventReceiver.nativeGetDisplayEventReceiverFinalizer(",
    ),
    "color-space-jni": (
        "AetherDisplay: logical display 0 1080x2400 density=420, no layer backend",
        "StartPowerManager took to complete",
        "StartDisplayManager",
        "No implementation found for long android.graphics.ColorSpace$Rgb$Native.nativeCreate(",
    ),
    "surface-control-jni": (
        "AetherPower: Power HAL absent in session",
        "StartPowerManager took to complete",
        "StartDisplayManager",
        "No implementation found for long android.view.SurfaceControl.nativeGetNativeSurfaceControlFinalizer()",
    ),
    "auto-suspend-jni": (
        "AppOpsService published",
        "StartIncrementalService took to complete",
        "AetherPower: Power HAL absent in session",
        "No implementation found for void com.android.server.power.PowerManagerService.nativeSetAutoSuspend(boolean)",
    ),
    "power-init-jni": (
        "AppOpsService published",
        "StartIncrementalService took to complete",
        "No implementation found for void com.android.server.power.PowerManagerService.nativeInit()",
    ),
    "suspend-blocker-jni": (
        "Setting background thread cpuset failed",
        "IntentFirewall: Read new rules (A:1 B:0 S:0)",
        "AppOpsService published",
        "StartDataLoaderManagerService took to complete",
        "Initial API level of the device: 35",
        "StartIncrementalService took to complete",
        "No implementation found for void com.android.server.power.PowerManagerService.nativeAcquireSuspendBlocker(java.lang.String)",
    ),
    "incremental-jni": (
        "MemtrackProxyService took to complete",
        "Unable to load Power.Stats.HAL. Setting rail availability to false",
        "IntentFirewall: Read new rules (A:1 B:0 S:0)",
        "Setting background thread cpuset failed",
        "AppOpsService published",
        "StartActivityManager took to complete",
        "StartDataLoaderManagerService took to complete",
        "No implementation found for long com.android.server.SystemServer.startIncrementalService()",
    ),
    "ams-cpuset-jni": (
        "MemtrackProxyService took to complete",
        "Unable to load Power.Stats.HAL. Setting rail availability to false",
        "IntentFirewall: Read new rules (A:1 B:0 S:0)",
        "No implementation found for void android.os.Process.setThreadGroupAndCpuset(int, int)",
        "ActivityManagerService.<init>(ActivityManagerService.java:2636)",
    ),
    "ui-thread": (
        "SystemServerTiming: startBootstrapServices",
        "SystemServerTiming: StartWatchdog",
        'Exception in thread "android.ui"',
        "No implementation found for void android.os.Process.setThreadGroup(int, int)",
        "com.android.server.UiThread.run",
    ),
    "apex-service": (
        "SystemServerTiming: StartWatchdog took to complete",
        "ApexManagerTiming: getActiveApexInfos_noCache",
        "ServiceManagerCppClient: Waited one second for apexservice ",
    ),
    "istats-jni": (
        "Trying to get transport of android.hardware.power.stats@1.0::IPowerStats/default without hwservicemanager",
        "PowerStatsService: nativeInit failed to connect to power.stats HAL",
        "StartPowerStatsService took to complete",
        "No implementation found for void com.android.server.SystemServer.startIStatsService()",
    ),
    "memtrack-jni": (
        "StartIStatsService took to complete",
        "No implementation found for void com.android.server.SystemServer.startMemtrackProxyService()",
    ),
}


def property_value(data, name):
    record = data.index(name + b"\0") - 96
    serial, = struct.unpack_from("<I", data, record)
    assert serial & 1 == 0, (name, serial)
    return data[record + 4:record + 4 + (serial >> 24)]


HOME = "dev.aether.home"
HOME_PROFILE = os.environ.get("AETHER_TEST_HOME_PROFILE") == "1"
HOME_HASH = os.environ.get("AETHER_TEST_HOME_SHA256", "f560e6d9c79dd9b91f4dd333bb7ae1a65dab85c9d5b26221fabc4aa5e26001ae")


def verify_home(directory):
    return verify_fixture(directory / "home.apk", HOME_HASH, directory / "unsigned.apk",
                          "d29e8280fb827c927c044c8d1e91798fdb9bf0f6bd07b9a3ccc87fb0ddac26ea",
                          {"META-INF/TEST.RSA", "META-INF/TEST.SF"})


VISUAL_ROOT = ROOT / "tests/fixtures/visual-probes"
VISUAL_FILES = dict(line.split() for line in (VISUAL_ROOT / "signed.lock").read_text().splitlines())


def installed_package(activity):
    name = VISUAL_FILES.get(activity[1]) if activity else None
    return "dev.aether.probes." + Path(name).stem if name else "dev.aether.activityprobe"


def verify_activity(directory, digest):
    if digest in VISUAL_FILES:
        name = VISUAL_FILES[digest]
        if name not in ("hello.apk", "counter.apk", "input.apk", "layout.apk"):
            raise ValueError("unknown visual fixture")
        original = name.removesuffix(".apk") + "-unsigned.apk"
        pins = {file: sha for sha, file in map(str.split, (VISUAL_ROOT / "sha256.lock").read_text().splitlines())}
        return verify_fixture(directory / name, digest, VISUAL_ROOT / "build" / original, pins[original],
                              {"META-INF/VISUAL-P.EC", "META-INF/VISUAL-P.SF"})
    apk = directory / "activity-probe.apk"
    base = ROOT / "tests/fixtures/activity-probe/build/activity-probe-unsigned.apk"
    return verify_fixture(apk, digest, base,
                          "cb669a1bbbe7d8b9d90abe5591e6dc56d387cf95c09b7081e7c65fda44c871d3",
                          {"META-INF/ACTIVITY.EC", "META-INF/ACTIVITY.SF"})


def verify_fixture(apk, digest, base, expected, signatures):
    if hashlib.sha256(apk.read_bytes()).hexdigest() != digest:
        raise ValueError("unexpected signed APK")
    if hashlib.sha256(base.read_bytes()).hexdigest() != expected:
        raise ValueError("unexpected Activity fixture")
    sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
    output = subprocess.check_output([sdk / "build-tools/36.1.0/apksigner", "verify",
                                      "--min-sdk-version", "35", "--print-certs", apk], text=True)
    signer, = [row.split(": ")[-1] for row in output.splitlines()
               if row.startswith("Signer #") and " certificate SHA-256 digest: " in row]
    if len(signer) != 64 or any(c not in "0123456789abcdef" for c in signer):
        raise ValueError("invalid certificate digest")
    with zipfile.ZipFile(base) as original, zipfile.ZipFile(apk) as signed:
        entries = set(original.namelist()) | signatures | {"META-INF/MANIFEST.MF"}
        if (len(signed.namelist()) != len(entries) or set(signed.namelist()) != entries
                or any(original.read(name) != signed.read(name) for name in original.namelist())):
            raise ValueError("signed Activity payload differs")
    return signer


def activity_events(transcript, pid):
    # Only the supervised app process can contribute to the oracle.
    return re.findall(rf"^\S+ +\S+ +{pid} +\d+ I AetherActivityProbe *: (.*)$",
                      transcript, re.MULTILINE)


def supervise_preview(view, owners, storage, pixels, timeout=20, layer=None, host_input=None, before_close=None):
    """The host can withdraw a snapshot even during a blocked pipe write."""
    deadline = time.monotonic() + timeout if timeout is not None else None
    pending = memoryview(pixels)
    pipe = view.stdin.fileno()
    os.set_blocking(pipe, False)
    with ExitStack() as resources:
        events = resources.enter_context(closing(select.kqueue()))
        stalled = None
        if host_input is not None:
            server_sink = sink = owners[2].stdin.fileno()
            worker_sink = owners[0].stdin.fileno() if before_close is not None else None
            if worker_sink is not None:
                resources.callback(os.set_blocking, worker_sink, os.get_blocking(worker_sink))
                os.set_blocking(worker_sink, False)
            resources.callback(os.set_blocking, sink, os.get_blocking(sink))
            os.set_blocking(sink, False)
        changes = [select.kevent(child.pid, filter=select.KQ_FILTER_PROC,
                                 flags=select.KQ_EV_ADD | select.KQ_EV_ONESHOT,
                                 fflags=select.KQ_NOTE_EXIT) for child in (*owners, view)]
        data = bytearray()
        interactive = host_input is not None
        close_requested = False
        if host_input is not None:
            changes.append(select.kevent(host_input.fileno(), filter=select.KQ_FILTER_READ, flags=select.KQ_EV_ADD))
        if layer is not None:
            changes.append(select.kevent(layer.fileno(), filter=select.KQ_FILTER_READ, flags=select.KQ_EV_ADD))
        changes.append(select.kevent(storage.fileno(), filter=select.KQ_FILTER_READ, flags=select.KQ_EV_ADD))
        if pending:
            changes.append(select.kevent(pipe, filter=select.KQ_FILTER_WRITE, flags=select.KQ_EV_ADD))
        while True:
            limit = deadline
            if stalled is not None:
                limit = stalled if limit is None else min(limit, stalled)
            left = None if limit is None else limit - time.monotonic()
            if left is not None and left <= 0:
                raise RuntimeError("Visual preview timeout")
            ready = events.control(changes, len(owners) + 4, left)
            changes = []
            if not ready:
                raise RuntimeError("Visual preview timeout")
            # Revocation takes priority over an overlapping write or normal close.
            if any(event.flags & select.KQ_EV_ERROR or (event.filter == select.KQ_FILTER_READ and (host_input is None or event.ident != host_input.fileno()))
                   or (event.filter == select.KQ_FILTER_PROC and event.ident != view.pid)
                   for event in ready):
                raise RuntimeError("Visual preview revoked")
            if any(event.filter == select.KQ_FILTER_PROC for event in ready):
                if pending or (interactive and (not close_requested or data)) or view.wait(timeout=1) != 0:
                    raise RuntimeError("Visual preview exited prematurely")
                return
            if host_input is not None and any(event.filter == select.KQ_FILTER_READ for event in ready):
                raw = host_input.recv(4096)
                if not raw:
                    if not close_requested or data:
                        raise RuntimeError("Visual preview input revoked")
                    events.control([select.kevent(host_input.fileno(), filter=select.KQ_FILTER_READ,
                                                  flags=select.KQ_EV_DELETE)], 0, 0)
                    host_input = None
                data.extend(raw)
            # At most one read plus a partial packet. Pause the source under
            # backpressure but keep observing owner exit and revocation.
            if stalled is None or any(event.filter == select.KQ_FILTER_WRITE and event.ident == sink
                                      for event in ready):
                while len(data) >= 13:
                    packet = data[:13]
                    action, pid, x, y = struct.unpack(">BIII", packet)
                    if action == 8:
                        if worker_sink is None or not (240 <= x <= 1200 and 240 <= y <= 2667):
                            raise RuntimeError("invalid resize")
                        sink = worker_sink
                    else:
                        sink = server_sink
                        if (action > 5 and action != 9) or x >= 1080 or y >= 2400:
                            raise RuntimeError("invalid visual input")
                    if close_requested or pid != owners[0].pid:
                        raise RuntimeError("invalid visual input")
                    if action == 9 and stalled is None:
                        if x or y:
                            raise RuntimeError("invalid close")
                        before_close()
                    try:
                        # 13 bytes <= PIPE_BUF: all or EAGAIN, no split grant.
                        if os.write(sink, packet) != 13:
                            raise RuntimeError("incomplete input")
                    except BlockingIOError:
                        if stalled is None:
                            stalled = time.monotonic() + 2
                            changes.append(select.kevent(host_input.fileno(), filter=select.KQ_FILTER_READ,
                                                         flags=select.KQ_EV_DISABLE))
                        changes.append(select.kevent(sink, filter=select.KQ_FILTER_WRITE,
                                                     flags=select.KQ_EV_ADD | select.KQ_EV_ONESHOT))
                        break
                    if stalled is not None:
                        changes.append(select.kevent(host_input.fileno(), filter=select.KQ_FILTER_READ,
                                                     flags=select.KQ_EV_ENABLE))
                        stalled = None
                    del data[:13]
                    close_requested = action == 9
            if pending:
                try:
                    pending = pending[os.write(pipe, pending):]
                except BlockingIOError:
                    continue
                if not pending:
                    view.stdin.close()  # closing removes this write filter


def present_visual(endpoint, app, logs, binary, storage, broker, server, title, hold, host_input):
    fd = endpoint.fileno()
    package = "dev.aether.probes." + title.lower()

    def observe_close():
        # Differential-only loss of the actual guest before any finish request.
        # Never accept a PID from the test driver or signal the healthy peer.
        if (os.getenv("AETHER_LAB_LOSE_GUEST") == "1" and title == "Counter"
                and os.getenv("AETHER_LAB_PAIR") == "B" and os.getenv("AETHER_LAB_DRAWABLE") == "1"):
            activation_event(logs, "visual.fault.requested", app)
            app.kill()
            check_status(app, -9, "visual guest fault")
            raise RuntimeError("visual guest lost before finish")
        app.stdin.write(b"\x01")
        app.stdin.flush()
        await_line(app, logs / "activity-probe.stdout", f"visual: observing {package}", 2, suffix=True)

    args = [binary, str(fd), str(app.pid), title, str(hold)]
    if os.environ.get("AETHER_LAB_PAIR") in {"A", "B"}:
        args.append(os.environ["AETHER_LAB_PAIR"])
    with process(args, [fd], logs, "preview") as view:
        endpoint.close()
        supervise_preview(view, (app, broker, server), storage, b"", timeout=hold + 25 if hold else None, host_input=host_input, before_close=observe_close)
    output = (logs / "preview.stdout").read_text()
    frames = [int(n) for n in re.findall(r"^presented=(\d+) ", output, re.M)]
    if not frames or frames != sorted(set(frames)) or not output.endswith("revoked\n"):
        raise RuntimeError("no ordered presentation from native window")
    if app.poll() is not None or select.select([storage], [], [], 0)[0]:
        raise RuntimeError("session retired before Activity finish")
    await_line(server, logs / "managed.stdout", f"visual: finish accepted pid={app.pid}", 5, suffix=True)
    path = logs / "activity-probe.stdout"
    await_line(app, path, f"visual: destroyed finishing {package}", 6, suffix=True)
    events = [line for line in path.read_text().splitlines() if line.startswith("visual: ")]
    layouts = [line.removeprefix("visual: window layout ") for line in events
               if line.startswith("visual: window layout ")]
    requested = re.findall(r"^resize requested=(\d+x\d+)$", output, re.M)
    if layouts != requested or layouts != re.findall(r"^resize presented=(\d+x\d+) frame=\d+$", output, re.M):
        raise RuntimeError("unconfirmed visual resize")
    events = [line for line in events if not line.startswith("visual: window layout ")]
    if events != [f"visual: {event} {package}" for event in ("observing", "paused", "stopped", "destroyed finishing")]:
        raise RuntimeError("unexpected visual Activity lifecycle")
    print(f"{title} presented {len(frames)} Android frames", flush=True)


def preview_visual(endpoint, app, logs, binary, storage, broker, server, title):
    # The broker holds the original pending buffer until retirement. No path
    # or write handle enters AppKit. This is a snapshot, never a present fence.
    endpoint.settimeout(20)
    marker, fds, flags, _ = socket.recv_fds(endpoint, 1, 1)
    with ExitStack() as resources:
        for fd in fds:
            resources.callback(os.close, fd)
        if marker != b"\x01" or flags or len(fds) != 1:
            raise RuntimeError("missing visual frame grant")
        fd = fds[0]
        expected = 1200 * 2667 * 4
        meta = os.fstat(fd)
        if (endpoint.recv(4, socket.MSG_WAITALL) != struct.pack("<I", app.pid)
                or fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY
                or stat.S_IFMT(meta.st_mode) or meta.st_nlink or meta.st_size != (expected + 16383) // 16384 * 16384):
            raise RuntimeError("invalid visual frame grant")
        with mmap.mmap(fd, expected, access=mmap.ACCESS_READ) as mapping:
            pixels = mapping[:]
    if len(pixels) != expected or app.poll() is not None:
        raise RuntimeError("incomplete or retired visual frame")
    print("Visual RGBX SHA256", hashlib.sha256(pixels).hexdigest(), flush=True)
    activation_event(logs, "visual.snapshot.authorized", app)
    with process([binary, title], [], logs, "preview") as view:
        supervise_preview(view, (app, broker, server), storage, pixels, layer=endpoint)
    if app.poll() is not None or not re.fullmatch(
            r"window=[1-9][0-9]* source=APK RGBX=1200x2667\nrevoked\n",
            (logs / "preview.stdout").read_text()):
        raise RuntimeError("Visual preview did not complete")


def verify_activity_exit(transcript, pid):
    # A HandlerThread may die independently before or after onDestroy.
    if re.search(r'^Exception in thread "|FATAL EXCEPTION:', transcript, re.MULTILINE):
        raise RuntimeError("uncaught exception in Activity Probe")
    expected = (ROOT / "tests/fixtures/activity-probe/events.expected").read_text().splitlines()
    if activity_events(transcript, pid) != expected:
        raise RuntimeError("final Activity Probe events diverged from Android")


def activity_shutdown_control(logs, server, started, control):
    """Negative session controls never emit a successful activity-events file."""
    app = started.result(timeout=15)
    if server.poll() is not None or app.poll() is not None:
        raise RuntimeError("control requires live system and app processes")
    activation_event(logs, f"control.{control}.started", app)
    if control == "partial":
        await_line(app, logs / "activity-probe.stderr", "I AetherActivityProbe: application ", 15)
        app.terminate()
        check_status(app, -15, "partial application startup")
        events = activity_events((logs / "activity-probe.stderr").read_text(), app.pid)
        if not events or not events[0].startswith("application ") or any(
                event.startswith("destroy") for event in events):
            raise RuntimeError("partial control missed the interval before destruction")
        await_line(server, logs / "managed.stderr",
                   f"Process dev.aether.activityprobe (pid {app.pid}) has died", 5)
    elif control == "timeout":
        try:
            app.wait(timeout=0.001)
        except subprocess.TimeoutExpired:
            if app.poll() is not None:
                raise RuntimeError("application died at the deadline")
        else:
            raise RuntimeError("application exited before the deadline")
    else:
        raise ValueError(control)
    if (logs / "activity-events.txt").exists():
        raise RuntimeError("shutdown control counted as a lifecycle")
    activation_event(logs, f"control.{control}.observed", app)


def require_activity(logs, server, started):
    expected = (ROOT / "tests/fixtures/activity-probe/events.expected").read_text().splitlines()
    deadline = time.monotonic() + 15
    observed = []
    app_log = None
    with ExitStack() as stack:
        managed = stack.enter_context((logs / "managed.stderr").open("rb"))
        pending = b""
        while time.monotonic() < deadline:
            if not started.done():
                pending += managed.read()
                if b"Force stopping dev.aether.activityprobe appid=10009 user=0: start failure" in pending:
                    raise RuntimeError("Android rejected Activity Probe process creation after START")
                pending = pending[-128:]
            if server.poll() is not None:
                raise RuntimeError("SystemServer exited during Activity Probe")
            if started.done():
                app = started.result()
                if app_log is None:
                    app_log = stack.enter_context((logs / "activity-probe.stderr").open("rb"))
                    pending = b""
                # A write may straddle two observations. Compare complete lines only.
                lines = (pending + app_log.read()).split(b"\n")
                pending = lines.pop()
                for event in activity_events(b"\n".join(lines).decode(errors="replace"), app.pid):
                    observed.append(event)
                    if observed != expected[:len(observed)]:
                        raise RuntimeError("Activity Probe events diverged from Android")
                    activation_event(logs, f"activity.{event.split()[0]}.observed", app)
                if observed == expected:
                    (logs / "activity-events.txt").write_text("\n".join(observed) + "\n")
                    return
                if app.poll() is not None:
                    raise RuntimeError("Activity Probe exited before destroy")
            time.sleep(0.025)
    raise RuntimeError("missing Activity Probe process or callbacks")


def check_server_evidence(output, direct):
    required = ["headless: storage handler ready with vold"]
    if direct:
        required.extend(["headless: firewall RUN allowed DENIED blocked uid=10009",
                         "headless: display 0 trusted public access=10009 1080x2400 420dpi resources",
                         "headless: main idle, phase 600, no resumed activity"])
    if [line for line in output.splitlines() if line.startswith(
            ("headless: storage", "headless: firewall", "headless: display", "headless: main"))] != required:
        raise RuntimeError("unexpected headless server contract sequence")


def check_direct_windows(server, graphics):
    # The Activity can finish after losing the animator. Do not mistake
    # callbacks or a transition timeout for a healthy display session.
    if "surfaceflinger: completion delivery failed" in graphics:
        raise RuntimeError("transaction listener unavailable during direct launch")
    if any(f'Exception in thread "{thread}"' in server for thread in ("android.anim", "android.anim.lf", "android.ui")):
        raise RuntimeError("WindowAnimator thread died during direct launch")
    if "Unhandled exception while laying out windows" in server:
        raise RuntimeError("WindowManager layout failed during direct launch")


def direct_storage_order(server, history, replay=False):
    # Evidence only. Neither a log message nor the supervisor grants CE access.
    def ordered(text, markers):
        if any(text.count(marker) != markers.count(marker) for marker in set(markers)):
            return False
        at = 0
        for marker in markers:
            found = text.find(marker, at)
            if found == -1:
                return False
            at = found + len(marker)
        return True

    reset = "StorageManagerService: Reset vold"
    server_steps = ["SystemServiceManager: Starting phase 1000", reset,
                    "ActivityManager: Started unlocking user 0"]
    inventory = ["vold: reset user inventory, no volumes", "vold: added user 0 serial=0"]
    steps = [*inventory, "vold: prepareUserStorage internal CE user 0, layout verified"]
    if replay:
        server_steps += [reset, "Ignoring volume emulated;0 because user 0 does not support external storage."]
        steps += ["vold: application storage retired before replay", *inventory,
                  "vold: emulated;0 created unmounted", "vold: started user 0",
                  "vold: restored user 0 after keyguard replay"]
    return ("UNLOCK_USER lost from vold reset" not in server
            and "vold: rejected" not in history and ordered(server, server_steps)
            and ordered(history, [*steps, "vold: listener died"]))


def install_probe(driver, logs, framework, artifacts, peer, inputs, ready, serial, mode, boot_notice, server, setup, interactive=False):
    # No writable system data, property service or privileged credentials.
    activation_event(logs, "launch.prepare" if len(inputs) == 3 else "install.prepare")
    snapshot = logs / "installer-session"
    ARTIFACTS["clone"](ROOT / "target/differential/aet-029/property-snapshot", snapshot)
    areas = stage_readiness_areas(snapshot, artifacts)
    for area in (ready, serial):
        (areas / area.name).write_bytes(area.read_bytes())
    launch = len(inputs) == 3
    fd = peer.fileno()
    env = dict(AETHER_TEST_ANDROID_SNAPSHOT=str(snapshot),
               AETHER_TEST_MANAGED_BINDER_CONTEXT_FD=str(fd),
               AETHER_TEST_LAUNCH_MODE=mode,
               AETHER_TEST_ACTIVITY_INPUT=str(Path(inputs[0]).resolve()), AETHER_TEST_ACTIVITY_HASH=HOME_HASH if mode == "install-home" else inputs[-1])
    visual = VISUAL_FILES.get(inputs[1])
    if visual and mode == "direct":
        env["AETHER_TEST_VISUAL_DIGEST"] = inputs[1]
    if mode == "direct":
        env["AETHER_TEST_ACTIVITY_INPUT"] = str(ROOT / "target/differential/framework-probe/direct/client")
    args = [driver, "linux-launch", "dex-high-heap", "--no-trace", "framework",
            str(framework.resolve()), "launch-activity" if launch else "install-activity"]
    with process(args, [fd], logs, "installer", env) as client:
        peer.close()
        activation_event(logs, "shell.spawn", client)
        if mode in ("event", "window", "direct"):
            def signal_boot(_):
                try:
                    client.stdin.write(bytes([2 if setup else 1]))
                    client.stdin.flush()
                except (BrokenPipeError, ValueError):
                    # Exited or closed. The checked shell status remains authoritative.
                    return
            boot_notice.add_done_callback(signal_boot)
        if mode == "direct":
            await_line(client, logs / "installer.stdout", "direct: signed component waiting for user", suffix=True)
            activation_event(logs, "direct.request")
            request = 3 if os.getenv("AETHER_TEST_LATE_RESET") == "1" else 1
            if visual:
                request = {"hello.apk": 5, "counter.apk": 6, "input.apk": 7, "layout.apk": 8}[visual]
            if interactive:
                request += 4
            server.stdin.write(bytes([request]))
            server.stdin.flush()
            await_line(server, logs / "managed.stdout", "headless: main idle, phase 600, no resumed activity", suffix=True)
        try:
            client.wait(timeout=60)
        finally:
            activation_event(logs, "shell.wait.end", client)
        check_status(client, 0, "installer")
        marker = ("direct: provisioned user without application launch" if setup else
                  "PackageInstaller committed " + HOME if mode == "install-home" else
                  "no-home: user locked and component unavailable" if mode == "no-home" else
                  f"ActivityManager accepted {installed_package(inputs)}/dev.aether.visualprobes.{Path(visual).stem.capitalize()}Activity" if launch and visual else
                  "ActivityManager accepted dev.aether.activityprobe/.ProbeActivity" if launch else
                  "PackageInstaller committed " + installed_package(inputs))
        if mode == "transient" and "transient: user locked and component unavailable" in (logs / "installer.stdout").read_text().splitlines():
            marker = "transient: user locked and component unavailable"
        await_line(client, logs / "installer.stdout", marker, suffix=True)


def exercise_readiness(driver, logs, artifacts, managed=False, provider=False, failure=None,
                       framework=None, framework_mode="activity-thread", property_service=False,
                       property_store=None, native_system_server=None, expected_timeout=None,
                       system_server_no_trace=False, apex_archive=None,
                       expect_file_observer_stop=False, process_cpuset=False, compiler_properties=False, revoke_display=False, display_storage=False, user_store=None, reopen_users=False, permission_service=False,
                       role_apex=(), aosp_profile=None, installd_death=False, package_storage=False, lmkd_death=False, system_providers=False, device_config_service=False, hint_manager_service=False, vibrator_manager_service=False, alarm_service=False, system_clock_service=False,
                       window_manager_profile=None, window_manager_boundary=None, audio_client=False, audio_policy=False, audio_parameters=False, gatekeeper=False, keystore=None, install_activity=None, launch_mode="hosted", companions=False, module_metadata=False, fused_location=False, artd=False, persistent_data=False, artd_verify=False, core=None, setup=False, visual_window=None, vold=False, netd=False, connectivity_service=False, network_stats=False, dnsresolver=False):
    audio_defaults = False
    logs = logs.resolve()
    logs.mkdir(parents=True)
    activation_event(logs, "session.prepare")
    server = framework_mode in ("server-bootstrap", "server-rule-updates")
    if managed:
        fixture = ROOT / "target/differential/managed-probes/binder"
        for name, digest in (
            ("classes.dex", "d80e3fa99a6cce70d9908b569d5c59092a7af8e7c186252d325505c8435f5331"),
            ("files/data/local/tmp/aether-diff/libaether_binder_probe.so",
             "28a052b64400fbfc7025080df15c2f6eae5f7047da50c17936d158236a1ef4c0"),
        ):
            if hashlib.sha256((fixture / name).read_bytes()).hexdigest() != digest:
                raise RuntimeError(f"managed Binder Probe diverged: {name}")
            print(f"{digest} {Path(name).name}")
    snapshot = logs / "session"
    # Private APFS clone of the read-only base: writes diverge copy-on-write.
    ARTIFACTS["clone"](ROOT / "target/differential/aet-029/property-snapshot", snapshot)
    areas = stage_readiness_areas(snapshot, artifacts)
    ready_area = areas / "u:object_r:servicemanager_prop:s0"
    serial_area = areas / "properties_serial"
    system_area = areas / "u:object_r:system_prop:s0"
    if property_service:
        read_only_areas = {"fingerprint_prop": "544a37b93aea215d563c785f289ee23ba3f56b577fb652bb7335f4f4cbbbc2a6"}
        if native_system_server in ("incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi"):
            read_only_areas["build_vendor_prop"] = "ad2230d3173964bfca84b7006984b4021bfdeed77cdabbd3bb31b9ee2673989a"
        for context, digest in read_only_areas.items():
            payload = (framework / context).read_bytes()
            if hashlib.sha256(payload).hexdigest() != digest:
                raise RuntimeError(f"reference property area differs: {context}")
            guest = f"dev/__properties__/u:object_r:{context}:s0"
            (snapshot / guest).write_bytes(payload)
            with (snapshot / "manifest.txt").open("a") as manifest:
                manifest.write(f"file /{guest} {digest} 0 0\n")
        # A Bionic prop_area starts with a zeroed trie root and dirty backup.
        # Do not import live SystemServer counters from the emulator.
        empty_area = bytearray(128 * 1024)
        struct.pack_into("<IIII", empty_area, 0, 20 + 92, 0, 0x504F5250, 0xFC6ED0AB)
        cache_context = "binder_cache_system_server_prop"
        cache_area = areas / f"u:object_r:{cache_context}:s0"
        mutable = ["system_prop", "debug_prop", "dalvik_runtime_prop", "timezone_prop", cache_context]
        system_area.write_bytes(empty_area)
        cache_area.write_bytes(empty_area)
        if install_activity and len(install_activity) == 3:
            # No bootanimation process in this product. Let Bionic look up
            # init.svc.bootanim in an empty read-only trie. No state is published.
            status = "dev/__properties__/u:object_r:init_service_status_private_prop:s0"
            with (snapshot / status).open("xb") as area:
                area.write(empty_area)
            with (snapshot / "manifest.txt").open("a") as manifest:
                manifest.write(f"file /{status} {hashlib.sha256(empty_area).hexdigest()} 0 0\n")
            # Private, initially empty area. Only the supervisor can write,
            # and the product choice is write-once before service publication.
            for context in ("default_prop", "config_prop", "bootanim_system_prop", "boot_status_prop", "exported3_system_prop"):
                with (areas / f"u:object_r:{context}:s0").open("xb") as area:
                    area.write(empty_area)
                mutable.append(context)
        if companions:
            # Each new boot owns its volatile areas. PowerManagerService and
            # PackageWatchdog derive values from UserManager and uptime.
            for context in ("retaildemo_prop", "crashrecovery_prop"):
                mutable.append(context)
                with (areas / f"u:object_r:{context}:s0").open("xb") as area:
                    area.write(empty_area)
        if apex_archive:
            # Android init creates /data/system before SystemServer starts.
            (snapshot / "data/system").mkdir(mode=0o700)
            with (snapshot / "manifest.txt").open("a") as manifest:
                manifest.write("dir /data/system 1000 1000\n")
        if native_system_server in ("istats", "memtrack", "meminfo", "memory-pressure", "incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi"):
            guest = "/system/etc/vintf/manifest.xml"
            source = ROOT / "tests/fixtures/system-server/istats-framework-manifest.xml"
            target = snapshot / guest[1:]
            target.parent.mkdir(parents=True, exist_ok=True)
            payload = source.read_bytes()
            if keystore:
                # system/security/keystore2, android-15.0.0_r1, Apache 2.0.
                fragment = source.with_name("android.system.keystore2-service.xml").read_bytes()
                if hashlib.sha256(fragment).hexdigest() != "d6b3ec8fd3bff9f57fb0c845843b0bab6221368b9e9819f1cabdb45c56064be9":
                    raise RuntimeError("unexpected keystore2 VINTF declaration")
                vintf_manifest = ET.fromstring(payload)
                vintf_manifest.extend(ET.fromstring(fragment).findall("hal"))
                payload = ET.tostring(vintf_manifest, encoding="utf-8", xml_declaration=True)
            target.write_bytes(payload)
            with (snapshot / "manifest.txt").open("a") as manifest:
                manifest.write(f"file {guest} {hashlib.sha256(payload).hexdigest()}\n")
        if audio_policy:
            (snapshot / "proc").mkdir(exist_ok=True)  # mount inventory, live meminfo comes from procfs
        if not audio_policy and native_system_server in ("meminfo", "memory-pressure", "incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi"):
            # A captured input for the bootstrap fixture. Project only this file.
            meminfo = (ROOT / "tests/fixtures/system-server/meminfo.android15").read_bytes()
            digest = hashlib.sha256(meminfo).hexdigest()
            if digest != "4a9d52a7e48ac3a7c3b3edf4d96d363b9362a45b82dd92272c6eccc4535c4b17":
                raise RuntimeError("SystemServer meminfo input differs from the reference capture")
            (snapshot / "proc").mkdir(exist_ok=True)
            (snapshot / "proc/meminfo").write_bytes(meminfo)
            with (snapshot / "manifest.txt").open("a") as manifest:
                manifest.write(f"file /proc/meminfo {digest} 0 0\n")
        if native_system_server in ("memory-pressure", "incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi"):
            rules_dir = snapshot / "data/system/ifw"
            rules_dir.mkdir(mode=0o700)
            rule = rules_dir / "aether.xml"
            with open(rule, "xb", opener=lambda path, flags: os.open(path, flags, 0o600)) as stream:
                stream.write((ROOT / "tests/fixtures/system-server/intent-firewall.xml").read_bytes())
            project_icu_directory(snapshot)
            with (snapshot / "manifest.txt").open("a") as manifest:
                if apex_archive:
                    capture = (ROOT / "tests/fixtures/system-server/data-system-statfs.android15").read_bytes()
                    if hashlib.sha256(capture).hexdigest() != "8dd55617b758b245571d849c99754c0174e8cae3c26c72db279df436ffbe55dc":
                        raise RuntimeError("SystemServer statfs input differs from the reference capture")
                    info = bytearray.fromhex(capture.decode("ascii"))
                    # The snapshot has the reference geometry but the session mount is read-only.
                    flags, = struct.unpack_from("<Q", info, 80)
                    struct.pack_into("<Q", info, 80, flags | 1)  # ST_RDONLY
                    manifest.write(f"fs /data/system {info.hex()}\n")
        if package_storage:
            # Project only the HALs composed for this session.
            guest = "/vendor/etc/vintf/manifest.xml"
            payload = (ROOT / "tests/fixtures/health/device-manifest.xml").read_bytes()
            if install_activity and len(install_activity) == 3:
                device = ET.fromstring(payload)
                fragment = ET.parse(ROOT / "tests/fixtures/graphics-buffer/manifest.xml")
                device.extend(fragment.findall("hal"))
                payload = ET.tostring(device, encoding="utf-8", xml_declaration=True)
            target = snapshot / guest[1:]
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(payload)
            with (snapshot / "manifest.txt").open("a") as manifest:
                manifest.write(f"file {guest} {hashlib.sha256(payload).hexdigest()}\n")
            # lmkd announces itself and the limits it received.
            mutable.append("system_lmk_prop")
            (areas / "u:object_r:system_lmk_prop:s0").write_bytes(empty_area)
        if property_store:
            property_store = property_store.resolve()
            property_store.mkdir(mode=0o700, exist_ok=True)
            ready_context = "persistent_properties_ready_prop"
            (areas / f"u:object_r:{ready_context}:s0").write_bytes(empty_area)
            mutable.append(ready_context)
        (snapshot / "mutable-properties.txt").write_text("".join(
            f"/dev/__properties__/u:object_r:{name}:s0\n" for name in mutable))
    initial = serial_area.read_bytes()
    launching_activity = bool(install_activity and len(install_activity) == 3)
    visual_launch = bool(launching_activity and not setup and install_activity[1] in VISUAL_FILES)
    control_case = os.environ.get("AETHER_TEST_ACTIVITY_SHUTDOWN")
    transient_locked = False
    direct = launch_mode == "direct"
    window_barrier = (launch_mode == "window" and launching_activity
                      and os.environ.get("AETHER_TEST_WINDOW_BARRIER") == "1")
    recovering = os.getenv("AETHER_TEST_RECOVER_IMPORT") == "1"
    if recovering and (not user_store or not user_store.name.startswith("m05-interrupt-")
                       or not reopen_users or keystore != "reopen" or setup
                       or not install_activity or launching_activity):
        raise RuntimeError("recovery requires interrupted first install")
    late_reset = os.getenv("AETHER_TEST_LATE_RESET") == "1"
    restore = os.getenv("AETHER_TEST_RESTORE_RESET") == "1"
    if restore and (not late_reset or not reopen_users or setup):
        raise ValueError("restoration requires a late reset on a reopened session")
    if late_reset and (not direct or control_case or not user_store or not user_store.name.startswith("m05-close-")):
        raise ValueError("late reset requires a disposable direct control")
    observe_locked = launch_mode == "no-home"
    if observe_locked and control_case:
        raise ValueError("no-home cannot be combined with an application shutdown control")
    boot_notice = Future()
    if control_case is not None and (not launching_activity or control_case not in ("partial", "timeout")):
        raise ValueError("shutdown control requires a launch and partial or timeout")
    contract_errors = []
    env = dict(os.environ, AETHER_TEST_SESSION_PROPERTIES=str(snapshot))
    if apex_archive:
        env.update(stage_apex_inventory(logs, snapshot, apex_archive, role_apex))
    if aosp_profile:
        env.update(stage_aosp_profile(snapshot, aosp_profile.resolve(), system_providers, module_metadata, fused_location))
    if role_apex and framework:
        projection = runpy.run_path(str(ROOT / "tests/fixtures/aosp-profile/apex-tools/projection.py"))
        projection["check_classpaths"](framework / "classpaths.txt", role_apex)
    with ExitStack() as stack:
        preview = input_peer = None
        if visual_launch:
            if not direct or control_case or late_reset or not core:
                raise RuntimeError("visual launch requires an admitted direct session")
            receiver, preview = [stack.enter_context(end) for end in socket.socketpair()]
            if visual_window is not None:
                input_peer, host_input = [stack.enter_context(end) for end in socket.socketpair()]
            binary = logs / "visual-preview"
            mac = ROOT / "src/platforms/macos"
            sources = ([mac / "surface.swift", ROOT / "tests/fixtures/graphics-buffer/live.swift"]
                       if visual_window is None else
                       ["-import-objc-header", mac / "frame_reader.h", mac / "android_window.swift"])
            sequence = os.environ.get("AETHER_LAB_KEY_SEQUENCE")
            if visual_window is not None and sequence in {"input.apk", "selection"}:
                if VISUAL_FILES[install_activity[1]] != "input.apk":
                    raise RuntimeError("keyboard control requires Input")
                source = "key_sequence.swift" if sequence == "input.apk" else "selection.swift"
                sources.extend(["-D", "AETHER_KEY_SEQUENCE", ROOT / "tests/fixtures/graphics-buffer" / source])

            if visual_window is not None and os.environ.get("AETHER_LAB_PAIR") in {"A", "B"}:
                if sequence or visual_window < 6:
                    raise RuntimeError("invalid window pair control")
                sources.extend(["-D", "AETHER_PAIR", ROOT / "tests/fixtures/graphics-buffer/pair.swift"])

            if visual_window is not None and os.getenv("AETHER_LAB_DRAWABLE") == "1":
                sources.extend(["-D", "AETHER_DRAWABLE_EVIDENCE",
                                ROOT / "tests/fixtures/graphics-buffer/drawable_evidence.swift"])

            def compile_window():
                start = time.monotonic()
                subprocess.run(["xcrun", "swiftc", "-warnings-as-errors", "-parse-as-library",
                                *sources, "-o", binary], check=True)
                return time.monotonic() - start

            # The host adapter has no dependency on guest readiness. Join before
            # spawning the presenter and on all failure paths before cleaning up.
            builder = stack.enter_context(ThreadPoolExecutor(max_workers=1))
            window_build = builder.submit(compile_window)
        address, manager_address = socket.socketpair()
        stack.enter_context(address)
        stack.enter_context(manager_address)
        roles = ("servicemanager", "shell")
        if managed or framework:
            roles = (*roles, "system_server" if server else "shell")
        if provider:
            roles = (*roles, "system_server")
        if apex_archive:
            roles = (*roles, "apexd") if framework else (*roles, *APEX_ROLES)
        if package_storage:
            roles = (*roles, *HEALTH_ROLES, "lmkd", "lmkd")
        if audio_policy:
            roles = (*roles, *AUDIO_ROLES)
        if gatekeeper:
            roles = (*roles, *GATEKEEPER_ROLES)
        if keystore:
            roles = (*roles, "keystore")
        ui_control = None
        if install_activity:
            if len(install_activity) == 3:
                ui_control, ui_requests = [stack.enter_context(end) for end in socket.socketpair()]
                if not direct:
                    roles = (*roles, "hal_graphics_allocator_default",
                             "home-probe" if launch_mode in ("transient", "window") else "android-ui")
                if visual_launch:
                    roles = (*roles, "hal_graphics_allocator_default", "visual-" + Path(VISUAL_FILES[install_activity[1]]).stem)
                else:
                    roles = (*roles, "activity-probe")
            roles = (*roles, "shell")
        if netd:
            roles = (*roles, *NETD_ROLES)
        if restore:
            roles = (*roles, "storaged")
        if vold:
            roles = (*roles, *VOLD_ROLES)
        if aosp_profile:
            roles = (*roles, *INSTALLD_ROLES)
        query_power = expected_timeout in ("surface-control-jni", "color-space-jni", "display-events-jni", "display-enumeration-jni", "display-charset-jni", "compiler-settings")
        query_display = expected_timeout in ("display-events-jni", "display-enumeration-jni", "display-charset-jni", "compiler-settings")
        query_peers = 2 * (int(query_power) + int(query_display))
        roles += ("shell",) * query_peers
        if artd_verify:
            roles += ("system_server",) * 3
        properties = None
        if property_service:
            property_peer, property_client = [
                stack.enter_context(end) for end in socket.socketpair()
            ]
            shell_channels = [
                [stack.enter_context(end) for end in socket.socketpair()]
                for _ in range(3)
            ]
            # The second one is for an lmkd that takes the place of a dead one.
            lmkd_channels = [[stack.enter_context(end) for end in socket.socketpair()]
                             for _ in range(2 if package_storage else 0)]
            properties = (areas, [(property_peer, "system_server"),
                                  *((peer, "lmkd") for peer, _ in lmkd_channels),
                                  *((peer, "shell") for peer, _ in shell_channels)],
                          property_store)
        artd_control = None
        if artd:
            stage_artd_mounts(snapshot, bool(install_activity))
            artd_control, supervisor = [stack.enter_context(end) for end in socket.socketpair()]
            manager_peer, control_client = [stack.enter_context(end) for end in socket.socketpair()]
            properties[1].append((manager_peer, "servicemanager"))
        host_control, broker_control = ([stack.enter_context(end) for end in socket.socketpair()]
                                        if revoke_display else (None, None))
        with ready_area.open("r+b") as context, serial_area.open("r+b") as serial:
            broker, peers, notify = domain(
                driver, roles, logs, stack, manager_notify=True,
                readiness=(address, context, serial), properties=properties, display_control=broker_control, artd_control=artd_control,
                activity_channel=ui_control, direct=direct, preview=preview, input_peer=input_peer,
                display_owner=roles.index("system_server") if native_system_server in ("private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi") else None)
        if artd:
            artd_control.close()
            manager_peer.close()
            pool = stack.enter_context(ThreadPoolExecutor(max_workers=1))
            artd_env = dict(env)
            artd_env.pop("AETHER_TEST_ARTD_VERIFY", None)
            artd_env.pop("AETHER_TEST_ARTD_DATA", None)
            if install_activity:
                artd_env["AETHER_TEST_ARTD_DATA"] = str(user_store.resolve() / "data")
            if artd_verify:
                artd_env["AETHER_TEST_ARTD_VERIFY"] = "1"
            exits = Queue()
            artd_worker = pool.submit(supervise_artd, supervisor, driver, framework.resolve(), logs, artd_env, exits)
            def stop_artd():
                if not artd_worker.done():
                    try:
                        supervisor.shutdown(socket.SHUT_RDWR)
                    except OSError as error:
                        if error.errno != errno.ENOTCONN:
                            raise
            stack.callback(stop_artd)
        if broker_control is not None:
            broker_control.close()
            host_control.settimeout(3)
        if property_service:
            property_peer.close()
            for shell_peer, _ in (*lmkd_channels, *shell_channels):
                shell_peer.close()
        owner, observer, *managed_peers = peers
        if artd_verify:
            maintenance = [managed_peers.pop() for _ in range(3)]
        if query_power:
            service_peers = managed_peers[-query_peers:]
            del managed_peers[-query_peers:]
            def check_service(name, state):
                peer = service_peers.pop(0)
                fd = peer.fileno()
                stage = state if name == "power" else name + "-" + state
                prefix = name + "-" + state
                worker = stack.enter_context(process(
                    [driver, "linux-launch", "power-query", str(fd), stage], [fd], logs, prefix, env))
                peer.close()
                check_status(worker, 0, name + " service " + state)
                print((logs / (prefix + ".stdout")).read_text().strip())
        address.close()
        deadline = time.monotonic() + 5
        while serial_area.read_bytes() == initial:
            if broker.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError("property authority did not initialize the session")
            time.sleep(0.025)
        initialized = (ready_area.read_bytes(), serial_area.read_bytes())
        # The negative control uses its own channel. Begin its unchanged
        # deadline while the manager and authorized property clients start.
        if property_service and not failure:
            _, stalled_client = shell_channels.pop()
            stalled_client.settimeout(3)
            stalled_client.sendall(b"\x01")
            marker, ancillary, flags, _ = stalled_client.recvmsg(1, socket.CMSG_SPACE(4))
            assert marker == b"\x01" and not flags & socket.MSG_CTRUNC and len(ancillary) == 1
            level, message, data = ancillary[0]
            assert (level, message, len(data)) == (socket.SOL_SOCKET, socket.SCM_RIGHTS, 4)
            native = array("i", data)[0]
            stalled = stack.enter_context(socket.socket(fileno=native))
            stalled.settimeout(3)
            stalled.sendall(struct.pack("<I", 0x00020001))
            activation_event(logs, "property.incomplete.sent")
        args, fds = command(driver, observer, "shell", "readiness")
        reader_env=dict(env)
        if permission_service:
            reader_env["AETHER_TEST_PACKAGE_BOOT_READER"]="1"
        client = stack.enter_context(process(args, fds, logs, "reader", reader_env))
        observer.close()
        await_line(client, logs / "reader.stdout", "readiness initial=false unauthorized write rejected")
        fd, poll_fd, prop_fd = owner.fileno(), notify.fileno(), manager_address.fileno()
        if failure == "partial":
            args = [driver, "linux-launch", "binder-service-manager", "remote",
                    str(fd), "-1", str(prop_fd)]
            manager = stack.enter_context(process(args, [fd, prop_fd], logs, "manager", env))
            owner.close()
            notify.close()
            manager_address.close()
            check_status(manager, 4, "manager without a valid event descriptor")
            assert "canal Binder inválido" in (logs / "manager.stderr").read_text()
        elif failure == "timeout":
            owner.close()
            notify.close()
            manager_address.close()
        if failure:
            try:
                client.wait(timeout=0.3)
            except subprocess.TimeoutExpired:
                client.terminate()
                check_status(client, -15, "property reader after bootstrap deadline")
            else:
                raise RuntimeError("property reader escaped the startup deadline")
            check_status(broker, 0, "authority cleanup")
            assert "readiness published=true" not in (logs / "reader.stdout").read_text()
            assert (ready_area.read_bytes(), serial_area.read_bytes()) == initialized
            print(f"binder session: cleanup verified after {failure}")
            return
        args = [driver, "linux-launch", "binder-service-manager", "remote", *map(str, (fd, poll_fd, prop_fd))]
        inherited = [fd, poll_fd, prop_fd]
        if artd:
            inherited.append(control_client.fileno())
            args.append(str(control_client.fileno()))
        manager = stack.enter_context(process(args, inherited, logs, "manager", env))
        if artd:
            control_client.close()
        owner.close()
        notify.close()
        manager_address.close()
        await_line(client, logs / "reader.stdout", "readiness published=true and manager answered")
        if launching_activity:
            ui_pool = stack.enter_context(ThreadPoolExecutor(max_workers=1))
        if property_service:
            def launch_property(stage):
                if stage == "observe":
                    fd = "-"
                    inherited = []
                    channel = None
                else:
                    _, channel = shell_channels.pop(0)
                    fd = str(channel.fileno())
                    inherited = [channel.fileno()]
                args = [driver, "linux-launch", "session-properties", fd, stage]
                worker = stack.enter_context(process(
                    args, inherited, logs, f"properties-{stage}", env))
                if channel is not None:
                    channel.close()
                return worker
            check_property_wire(launch_property, logs, stack)
            limit = time.monotonic() + 3
            if launching_activity:
                # No UI request can arrive before the managed worker starts.
                # Reuse its single worker while the owner prepares dependencies.
                timeout_check = ui_pool.submit(verify_property_timeout, stalled, stalled_client, limit, logs)
            else:
                verify_property_timeout(stalled, stalled_client, limit, logs)
        apex_provider = None
        installd = None
        volume = None
        if user_store:
            user_store = user_store.resolve()
            if not reopen_users:
                user_store.mkdir(mode=0o700)
                for sub in ("anchor", "objects"):
                    (user_store / sub).mkdir(mode=0o700)
            if persistent_data:
                # Also serialize installd, which starts before IntegrityEnvironment opens.
                lock = os.open(user_store, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
                stack.callback(os.close, lock)
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                volume = user_store / "data"
                if not reopen_users:
                    volume.mkdir(mode=0o700)
                if not stat.S_ISDIR(volume.lstat().st_mode) or stat.S_IMODE(volume.lstat().st_mode) != 0o700:
                    raise RuntimeError("invalid persistent installd volume")
                fused_installed = fused_location and (volume / "user_de/0" / FUSED["PACKAGE"]).is_dir()
                metadata_installed = module_metadata and (volume / "user_de/0" / MODULE["PACKAGE"]).is_dir()
                secure = volume / "system/users/0/settings_secure.xml"
                if launch_mode == "direct" and reopen_users and audio_policy:
                    audio_defaults = default_audio_volume(secure.with_name("settings_system.xml").read_bytes())
                if reopen_users and system_providers:
                    previous = secure.read_bytes()
                    if not previous.startswith(b"ABX\x00") or b"android_id" not in previous:
                        raise RuntimeError("missing original secure settings")
        if aosp_profile:
            installd, observe_installd = start_installd(
                driver, logs, stack, [managed_peers.pop() for _ in INSTALLD_ROLES][::-1], volume, reopen_users)
        storage = admission = None
        if direct or window_barrier:
            if not vold:
                raise RuntimeError("missing IVold for protected launch")
            storage, admission = [stack.enter_context(end) for end in socket.socketpair()]
        if vold:
            inventory = directory_boot(snapshot, volume, bool(install_activity))
            if install_activity and len(install_activity) == 3:
                if "installd: internal CE layout verified for user 0" not in (
                        logs / "installd.stdout").read_text().splitlines():
                    raise RuntimeError("launch requires a provisioned CE layout")
                inventory.append("verified-ce")
            with ExitStack() as scope:
                media = storage_directory(scope, volume, ("media", "0")) if restore else None
                volume_service, observe_vold = start_vold(
                    driver, logs, stack, [managed_peers.pop() for _ in VOLD_ROLES][::-1],
                    inventory, admission, media)
            if restore:
                history_service = start_history(driver, logs, stack, managed_peers.pop(), volume)
            if admission is not None:
                admission.close()
        if netd:
            network_service, observe_netd = start_netd(
                driver, logs, stack, [managed_peers.pop() for _ in NETD_ROLES][::-1], dnsresolver)
        if install_activity:
            install_peer = managed_peers.pop()
            if ui_control is not None:
                ui_control.close()
                app_peer = managed_peers.pop()
                ui_peer = None if direct else managed_peers.pop()
                allocator_peer = None if direct and not visual_launch else managed_peers.pop()
                allocator = Future()
                launched = Future()
                app_started = Future()
                ui_task = ui_pool.submit(supervise_ui, ui_requests, driver, framework.resolve(), logs,
                                         ui_peer, user_store.resolve(), ready_area, serial_area, artifacts,
                                         window_manager_profile, snapshot,
                                         {k: env[k] for k in ("AETHER_TEST_ROLE_APEX",
                                                              "AETHER_TEST_TETHERING_APEX") if k in env}, launched,
                                         app_peer, app_started, install_activity[1], allocator_peer, allocator, boot_notice, launch_mode, storage, core, setup)
                def stop_ui():
                    try:
                        ui_requests.shutdown(socket.SHUT_RDWR)
                    except OSError as error:
                        if error.errno != errno.ENOTCONN:
                            raise
                    ui_task.result(timeout=6)
                stack.callback(stop_ui)
        if keystore:
            keystore_peer = managed_peers.pop()
        if gatekeeper:
            gatekeeper_peers = [managed_peers.pop() for _ in GATEKEEPER_ROLES][::-1]
        if audio_policy:
            audio_peers = [managed_peers.pop() for _ in AUDIO_ROLES][::-1]
        lmkd = None
        if package_storage:
            lmkd_peers = [managed_peers.pop() for _ in lmkd_channels]
            lmkd = start_lmkd(driver, logs, stack, lmkd_peers.pop(), areas, lmkd_channels[0][1])
            health, observe_health = start_health(
                driver, logs, stack, [managed_peers.pop() for _ in HEALTH_ROLES][::-1])
        if apex_archive and framework:
            apex_provider = start_apex_provider(driver, logs, env, stack, managed_peers.pop())
        if apex_archive and not framework:
            apex_service(driver, logs, env, stack, managed_peers,
                         expected=[tuple(l.split("\t")) for l in (logs / "projected-apex.tsv").read_text().splitlines()])
        elif managed_peers:
            peer, *provider_peers = managed_peers
            if provider_peers:
                [provider_peer] = provider_peers
                grant = provider_peer.fileno()
                args = [driver, "linux-launch", "binder-provider", str(grant)]
                service = stack.enter_context(process(args, [grant], logs, "provider", env))
                provider_peer.close()
                await_line(service, logs / "provider.stdout", "registered upstream Binder endpoint")
            env = dict(env, AETHER_TEST_ANDROID_SNAPSHOT=str(snapshot),
                       AETHER_TEST_MANAGED_BINDER_CONTEXT_FD=str(peer.fileno()))
            if framework:
                args = [driver, "linux-launch", "dex-high-heap", "framework",
                        str(framework.resolve()), framework_mode]
            else:
                args = [driver, "linux-launch", "dex-high-heap", "binder"]
            if permission_service and native_system_server in ("package-signature", "package-abi"):
                env["AETHER_TEST_PLATFORM_SCAN"] = "1"
                (snapshot / "system/framework").mkdir(mode=0o700, exist_ok=fused_location)
            if permission_service:
                env["AETHER_TEST_PERMISSION_SERVICE"]="1"
            if user_store:
                (snapshot / "data/system/users").mkdir(mode=0o700)
                (snapshot / "data/system/users/0").mkdir(mode=0o700)
                env["AETHER_TEST_USER_STORE"] = str(user_store)
                if reopen_users:
                    env["AETHER_TEST_REOPEN_USERS"] = "1"
            if display_storage:
                env["AETHER_TEST_DISPLAY_STORAGE"] = "1"
            if package_storage:
                env["AETHER_TEST_PACKAGE_STORAGE"] = "1"
                env["AETHER_TEST_DATA_VOLUME"] = str(volume or (logs / "installd-data").resolve())
                boot = logs / "boot-id"
                boot.write_text(f"{uuid.uuid4()}\n")
                env["AETHER_TEST_BOOT_ID"] = str(boot.resolve())
            env.pop("AETHER_TEST_NETWORK_STATS", None)
            if network_stats:
                env["AETHER_TEST_NETWORK_STATS"] = "1"
            env.pop("AETHER_TEST_COMPANIONS", None)
            if companions:
                env["AETHER_TEST_COMPANIONS"] = "1"
            if connectivity_service:
                env["AETHER_TEST_CONNECTIVITY_SERVICE"] = "1"
            if device_config_service:
                env["AETHER_TEST_DEVICE_CONFIG_SERVICE"] = "1"
            if alarm_service:
                env["AETHER_TEST_ALARM_SERVICE"] = "1"
                if install_activity:
                    env["AETHER_TEST_SESSION_ALARMS"] = "1"
            if system_clock_service:
                device_root = logs / "devices"
                device_root.mkdir(mode=0o700)
                env["AETHER_TEST_DEVICE_ROOT"] = str(device_root.resolve())
            if compiler_properties:
                env["AETHER_TEST_COMPILER_PROPERTIES"] = "1"
            if system_server_no_trace:
                args.insert(3, "--no-trace")
            inherited = [peer.fileno()]
            if property_service:
                inherited.append(property_client.fileno())
                env["AETHER_TEST_SESSION_PROPERTY_CLIENT_FD"] = str(property_client.fileno())
            if native_system_server:
                # Labelling packages.list takes the SELinux JNI on top of the profile.
                env["AETHER_TEST_NATIVE_SYSTEM_SERVER_JNI"] = (
                    "audio-policy" if audio_policy else
                    "audio-client" if audio_client else
                    "window-manager" if window_manager_profile else
                    "package-clock" if system_clock_service else
                    "package-vibrator" if vibrator_manager_service else
                    "package-hint" if hint_manager_service else
                    "package-settings" if package_storage else native_system_server)
            if window_manager_profile:
                env["AETHER_TEST_WINDOW_MANAGER_PROFILE"] = str(window_manager_profile.resolve())
            if process_cpuset:
                env["AETHER_TEST_PROCESS_CPUSET"] = "1"
            revoke_at = time.monotonic() + 7
            if direct or window_barrier:
                env["AETHER_TEST_DIRECT_SERVER"] = "1"
                if install_activity and install_activity[1] in VISUAL_FILES:
                    env["AETHER_TEST_VISUAL_SERVER"] = "1"
                if os.environ.get("AETHER_TEST_LOCAL_CODECS") == "1":
                    env["AETHER_TEST_LOCAL_CODECS"] = "1"
            activation_event(logs, "managed.prepare")
            probe = stack.enter_context(process(args, inherited, logs, "managed", env))
            activation_event(logs, "managed.spawn", probe)
            peer.close()
            if property_service and launching_activity:
                timeout_check.result()
            if property_service:
                property_client.close()
            if installd_death:
                await_line(probe, logs / "managed.stderr", "changed; collecting certs")
                installd.kill()
                check_status(installd, -9, "installd")
            if lmkd_death:
                await_line(probe, logs / "managed.stderr", "Connection with lmkd established", 60)
                # It registers a moment later, and does not do it again by itself.
                await_line(probe, logs / "lmkd.stderr", f"({probe.pid}) at -900")
                lmkd.kill()
                check_status(lmkd, -9, "lmkd")
                await_line(probe, logs / "managed.stderr", "Lost connection to lmkd")
                lmkd = start_lmkd(driver, logs, stack, lmkd_peers.pop(), areas, lmkd_channels[1][1],
                                  name="lmkd-restarted")
            if framework_mode == "server-rule-updates":
                stderr = logs / "managed.stderr"
                # The constructor returns only after startWatching. The next AMS
                # step is an independent synchronization point, even without tracing.
                await_line(probe, stderr, "android.os.Process.setThreadGroupAndCpuset(int, int)")
                empty = "IntentFirewall: Read new rules (A:0 B:0 S:0)"
                loaded = "IntentFirewall: Read new rules (A:1 B:0 S:0)"
                probe.stdin.write(b"1")
                probe.stdin.flush()
                await_line(probe, stderr, empty)
                probe.stdin.write(b"2")
                probe.stdin.flush()
                await_line(probe, logs / "managed.stdout", "framework: restored private rule by rename")
                limit = time.monotonic() + 3
                while time.monotonic() < limit:
                    counts = [line.split("IntentFirewall: ")[-1] for line in stderr.read_text().splitlines()
                              if "IntentFirewall: Read new rules" in line]
                    if counts == [value.split(": ", 1)[1] for value in (loaded, empty, loaded)]:
                        break
                    time.sleep(0.025)
                else:
                    raise RuntimeError(f"unexpected IFW reload sequence {counts}")
                print("IntentFirewall: original RuleObserver reloaded private rules 1 -> 0 -> 1")
            if package_storage:
                # What the boot needs and the session does not have yet.
                if window_manager_profile:
                    stderr = logs / "managed.stderr"
                    started = "StartWindowManagerService took to complete"
                    attached = "D SystemServerTiming: SetWindowManagerService"
                    await_line(probe, stderr, attached, 180)
                    probe_lines = stderr.read_text()
                    if started not in probe_lines or probe_lines.index(started) > probe_lines.index(attached):
                        raise RuntimeError("WindowManager never completed its start before display attachment")
                    if audio_policy:
                        prepare = (launching_activity and audio_parameters
                                   and os.environ.get("AETHER_TEST_PREPARE_AUDIO") == "1")
                        # The activity profile needs logical policy. Overlap its
                        # registration with display attachment and other services.
                        if not prepare:
                            await_line(probe, stderr, AUDIO_POLICY_WAIT, 180)
                            check_audio_policy_wait(stderr.read_text(), probe.pid)
                        activation_event(logs, "audio.prepare" if prepare else "audio.delayed")
                        shutdown_audio = start_audio_policy(driver, logs, stack, audio_peers, audio_parameters,
                                                           launching_activity, bool(install_activity), audio_defaults,
                                                           secure.with_name("settings_system.xml") if visual_launch else None)
                    if gatekeeper:
                        shutdown_gatekeeper = start_gatekeeper(driver, logs, stack, gatekeeper_peers, volume)
                    if keystore:
                        shutdown_keystore = start_keystore(driver, logs, stack, keystore_peer, user_store, keystore)
                    if audio_policy and prepare:
                        await_line(probe, stderr, "StartAudioService took to complete", 180)
                        transcript = stderr.read_text()
                        start = transcript.index("D SystemServerTiming: StartAudioService\n")
                        end = transcript.index("StartAudioService took to complete", start)
                        if (AUDIO_POLICY_WAIT in transcript or AUDIO_FLINGER_WAIT in transcript
                                or "Starting com.android.server.audio.AudioService$Lifecycle\n" not in transcript[start:end]):
                            raise RuntimeError("AudioService did not acquire its dependencies on first lookup")
                    failure_marker = window_manager_boundary
                elif system_clock_service:
                    failure_marker = ("No implementation found for long com.android.server.input."
                                      "NativeInputManagerService$NativeImpl.init(")
                elif alarm_service:
                    failure_marker = "No implementation found for long com.android.server.SystemClockTime.init()"
                elif vibrator_manager_service:
                    failure_marker = 'dlopen failed: library "libalarm_jni.so" not found'
                elif hint_manager_service:
                    failure_marker = ("No implementation found for long com.android.server.vibrator."
                                      "VibratorManagerService.nativeInit(")
                elif device_config_service:
                    failure_marker = ("No implementation found for void com.android.server.power.hint."
                                      "HintManagerService$NativeWrapper.nativeInit()")
                elif system_providers:
                    failure_marker = ("ClassNotFoundException: "
                                      "com.android.server.deviceconfig.DeviceConfigInit$Lifecycle")
                else:
                    failure_marker = "Failed to find provider info for settings"
                # ART is interpreted and the extended profile initializes SQLite.
                # Allow for a loaded host while still requiring the exact boot marker.
                stage_marker = bool(window_manager_profile and failure_marker.startswith("D SystemServerTiming: "))
                try:
                    await_line(probe, logs / "managed.stderr", failure_marker,
                               180 if system_providers else 90, suffix=stage_marker)
                    if install_activity:
                        await_line(probe, logs / "managed.stderr", "V SystemServerTiming: StartServices took to complete", 45)
                        transcript = (logs / "managed.stderr").read_text()
                        if ("timerfd_create(8) failed: Operation not permitted" not in transcript
                                or "timerfd_create(9) failed: Operation not permitted" not in transcript
                                or "Failed to open alarm driver" in transcript
                                or 'Exception in thread "main"' in transcript):
                            raise RuntimeError("session alarm delivery unavailable")
                        if launching_activity:
                            activation_event(logs, "authority.before_launch", broker)
                        activation_event(logs, "managed.services.observed", probe)
                        if window_barrier:
                            probe.stdin.write(bytes([2]))
                            probe.stdin.flush()
                            await_line(probe, logs / "managed.stdout", "headless: storage handler ready with vold", suffix=True)
                            activation_event(logs, "storage.handler.ready")
                        try:
                            install_probe(driver, logs, framework, artifacts, install_peer,
                                          install_activity, ready_area, serial_area, launch_mode, boot_notice, probe, setup, visual_window is not None)
                        finally:
                            activation_event(logs, "managed.after.shell", probe)
                        if len(install_activity) == 3:
                            if launch_mode in ("transient", "window"):
                                callbacks = re.findall(r"AetherHomeProbe: (.*)", (logs / "home-probe.stderr").read_text())
                                if callbacks[:3] != ["create uid=10010 unlocked=false", "start", "resume"]:
                                    raise RuntimeError(f"invalid HOME callbacks {callbacks}")
                                transient_locked = launch_mode == "transient" and "transient: user locked and component unavailable" in (logs / "installer.stdout").read_text().splitlines()
                            if transient_locked:
                                if (not launched.done() or any(f.done() for f in (allocator, app_started, boot_notice))
                                        or callbacks[3:] != ["pause", "stop", "destroy finishing=true"]):
                                    raise RuntimeError(f"unexpected transient control {callbacks}")
                                activation_event(logs, "control.transient.observed")
                            elif observe_locked:
                                if any(f.done() for f in (launched, allocator, app_started, boot_notice)):
                                    raise RuntimeError("unexpected activation without a HOME request")
                                activation_event(logs, "control.locked.observed")
                            elif setup:
                                if app_started.done() or not boot_notice.done() or not consume_storage(storage):
                                    raise RuntimeError("invalid storage admission during setup")
                                activation_event(logs, "user.setup")
                            elif control_case:
                                activity_shutdown_control(logs, probe, app_started, control_case)
                            elif visual_launch:
                                app = app_started.result(timeout=15)
                                title = Path(VISUAL_FILES[install_activity[1]]).stem.capitalize()
                                wait = time.monotonic()
                                elapsed = window_build.result()
                                print(f"window build_ms={elapsed*1000:.3f} wait_ms={(time.monotonic()-wait)*1000:.3f}", flush=True)
                                if visual_window is None:
                                    preview_visual(receiver, app, logs, binary, storage, broker, probe, title)
                                else:
                                    try:
                                        present_visual(receiver, app, logs, binary, storage, broker, probe,
                                                       title, visual_window, host_input)
                                    except (RuntimeError, BrokenPipeError) as error:
                                        if app.poll() is None:
                                            raise
                                        # Keep the failure and withdraw the remaining services.
                                        activation_event(logs, "visual.guest.lost", app)
                                        contract_errors.append(error)
                                if app.poll() is None:
                                    activation_event(logs, "visual.preview.closed", app)
                            else:
                                require_activity(logs, probe, app_started)
                        if probe.poll() is not None or 'Exception in thread "main"' in (logs / "managed.stderr").read_text():
                            raise RuntimeError("SystemServer did not survive installation")
                except (RuntimeError, subprocess.TimeoutExpired):
                    # Preserve the failed WaitResult and the original deadline.
                    # A diagnostic run can observe the already launched child
                    # after rejection to distinguish a late crash from teardown.
                    if (install_activity and ui_control is not None and launched.done()
                            and os.environ.get("AETHER_TEST_OBSERVE_LATE_HOME") == "1"
                            and (logs / "installer.stdout").is_file()
                            and "HOME WaitResult result=0 timeout=" in (logs / "installer.stdout").read_text()):
                        try:
                            status = launched.result().wait(timeout=50)
                            print(f"HOME after failed launch: exit={status}", flush=True)
                        except subprocess.TimeoutExpired:
                            print("HOME still active 50s after failed launch", flush=True)
                    if install_activity and reopen_users and secure.is_file():
                        current = secure.read_bytes()
                        if current != previous:
                            runpy.run_path(str(HERE / "secure-settings.py"))["diagnose"](previous, current)
                    # Exercise revocation even when the next boot boundary fails.
                    if keystore:
                        shutdown_keystore()
                    if gatekeeper:
                        shutdown_gatekeeper()
                    raise
                if audio_policy and failure_marker == AUDIO_FLINGER_WAIT:
                    history = (logs / "managed.stderr").read_text()
                    policy_wait = history.index(AUDIO_POLICY_WAIT, history.index("D SystemServerTiming: StartAudioService"))
                    section = history[policy_wait:]
                    if (not re.search(rf"\s{probe.pid}\s+{probe.pid} D {re.escape(AUDIO_FLINGER_WAIT)}$", section, re.M)
                            or "UnsatisfiedLinkError" in section or "Failure starting system services" in section):
                        raise RuntimeError("expected AudioFlinger lookup after the strategy query")
                elif audio_client and failure_marker == AUDIO_POLICY_WAIT:
                    check_audio_policy_wait((logs / "managed.stderr").read_text(), probe.pid)
                elif not window_manager_profile or not failure_marker.startswith(
                    ("linux: syscall pendente ", "D SystemServerTiming: ")
                ):
                    await_line(probe, logs / "managed.stderr", "FrameworkProbe.main", 5)
                if connectivity_service:
                    marker = "framework: standalone connectivity class loader verified"
                    if (logs / "managed.stdout").read_text().splitlines().count(marker) != 1:
                        raise RuntimeError("standalone class ownership was not verified")
                if window_manager_profile:
                    probe_lines = (logs / "managed.stderr").read_text()
                    if failure_marker not in probe_lines[probe_lines.index(attached):]:
                        raise RuntimeError("boot boundary preceded WindowManager attachment")
                    if network_stats and failure_marker in {
                        "D SystemServerTiming: StartNetworkPolicyManagerService",
                        "D SystemServerTiming: StartConnectivityService",
                        "D SystemServerTiming: StartSecurityStateManagerService",
                        "DnsResolverServiceManager.getService()",
                        "No connectivity resource package found",
                    }:
                        stats_start = probe_lines.index("D SystemServerTiming: StartNetworkStatsService")
                        end = probe_lines.index(failure_marker, stats_start)
                        if failure_marker == "DnsResolverServiceManager.getService()":
                            connectivity = probe_lines.index("D SystemServerTiming: StartConnectivityService", stats_start, end)
                            if "No service published for: dnsresolver" not in probe_lines[connectivity:end]:
                                raise RuntimeError("missing dnsresolver lookup failure")
                            end = connectivity
                        if failure_marker == "No connectivity resource package found":
                            connectivity = probe_lines.index("D SystemServerTiming: StartConnectivityService", stats_start, end)
                            if (not dnsresolver or "No service published for: dnsresolver" in probe_lines
                                    or "DeviceConfigUtils.getConnectivityResourcesPackageName" not in probe_lines):
                                raise RuntimeError("unexpected ConnectivityService failure")
                            end = connectivity
                        network = probe_lines[stats_start:end]
                        required = [
                            "NetworkStatsServiceInitializer: Registering netstats",
                            "Load libframework-connectivity-tiramisu-jni.so using APEX ns "
                            "com_android_tethering for caller /apex/com.android.tethering/"
                            "javalib/framework-connectivity-t.jar: ok",
                            "StartNetworkStatsService took to complete",
                        ]
                        if not failure_marker.endswith("StartNetworkPolicyManagerService"):
                            required.append("StartNetworkPolicyManagerService took to complete")
                        if failure_marker.endswith("StartSecurityStateManagerService"):
                            required.append("StartConnectivityService took to complete")
                        if (any(entry not in network for entry in required)
                                or "starting NetworkPolicy Service" in network
                                or "nativeBpfFdGet failed" in network
                                or "Failure starting system services" in network):
                            raise RuntimeError("incomplete network service startup")
                    if len(role_apex) == 4 and "D SystemServerTiming: StartSecurityStateManagerService" in probe_lines:
                        check_connectivity_registration(probe_lines)
                    scene = (logs / "authority.stderr").read_text()
                    if not re.search(r'updated layer "Display Overlays#\d+" .*hidden_by_policy=false', scene):
                        raise RuntimeError("WindowManager never applied the real display hierarchy")
                expected = health_answers()
                check_health(observe_health("active", "system_server", expected), expected)
                if launching_activity:
                    # destroy finishes an Activity, not a cached Android process.
                    # Require all seven callbacks or a separate negative control.
                    if transient_locked:
                        activation_event(logs, "home.before_stop", launched.result())
                        app_peer.close()
                    elif not observe_locked:
                        await_user_commit(user_store, boot_notice.result(timeout=1), logs,
                                          packages=package_storage)
                        # Darwin discards proc_pid_rusage counters once a child exits.
                        if direct:
                            if launched.done() or allocator.done() != visual_launch:
                                raise RuntimeError("unexpected direct UI activation")
                        else:
                            activation_event(logs, "home.before_stop", launched.result())
                        if visual_launch or launch_mode not in ("transient", "direct"):
                            activation_event(logs, "allocator.before_stop", allocator.result())
                        elif allocator.done():
                            raise RuntimeError("unexpected transient HOME allocator")
                    if HOME_PROFILE or direct:
                        for role, worker in (("manager", manager), ("health", health), ("lmkd", lmkd),
                                             ("netd", network_service)):
                            activation_event(logs, role + ".before_stop", worker)
                    activation_event(logs, "authority.before_stop", broker)
                    if late_reset:
                        app = app_started.result()
                        if app.poll() is not None:
                            raise RuntimeError("application already gone before reset")
                        activation_event(logs, "storage.reset.requested")
                        probe.stdin.write(bytes([4]))
                        probe.stdin.flush()
                        # Only the live revocation channel may stop the app here.
                        check_status(app, -15, "late reset revocation")
                        if probe.poll() is not None:
                            raise RuntimeError("server died before revocation")
                        activation_event(logs, "storage.reset.reaped", app)
                        if restore:
                            await_line(volume_service, logs / "vold.stderr",
                                       "vold: restored user 0 after keyguard replay")
                            await_line(history_service, logs / "storaged.stderr", "storaged: started user 0")
                            await_line(probe, logs / "managed.stderr", "Ignoring volume emulated;0 because user 0 does not support external storage.")
                            if probe.poll() is not None:
                                raise RuntimeError("lost server during storage replay")
                            activation_event(logs, "storage.reset.restored", probe)
                        else:
                            contract_errors.append(RuntimeError("late reset control is never a valid session"))
                    if storage is not None and not setup and not late_reset and not control_case and app_started.result().poll() is not None:
                        contract_errors.append(RuntimeError("cached application lost before session shutdown"))
                    # SystemServer withdrawal may itself terminate the app.
                    # Snapshot loss before revocation, then check -15 normally.
                    visual_lost = visual_launch and app_started.result().poll() is not None
                    activation_event(logs, "session.stop.requested", probe)
                    probe.terminate()
                    check_status(probe, -15, "session SystemServer")
                    children = []
                    if not (observe_locked or transient_locked or setup):
                        if visual_lost:
                            contract_errors.append(RuntimeError("visual guest exited before shutdown"))
                        else:
                            children.append((app_started.result(), "Visual preview" if visual_launch else "cached Activity Probe"))
                    if not (observe_locked or direct):
                        children.append((launched.result(), "HOME"))
                    if launch_mode == "transient":
                        allocator_peer.close()
                    elif visual_launch or not (observe_locked or direct):
                        children.append((allocator.result(), "allocator"))
                    for child, role in children:
                        if control_case != "partial" or child is not app_started.result():
                            child.terminate()
                        check_status(child, -15, role)
                        if role == "cached Activity Probe" and not control_case and (not late_reset or restore):
                            try:
                                verify_activity_exit((logs / "activity-probe.stderr").read_text(
                                    errors="replace"), child.pid)
                            except RuntimeError as error:
                                contract_errors.append(error)
                    stop_ui()
                    if setup:
                        app_peer.close()
                        if app_started.done() or (logs / "activity-probe.stdout").exists():
                            raise RuntimeError("application started during setup")
                    if observe_locked:
                        for peer in (ui_peer, allocator_peer, app_peer):
                            peer.close()
                        if any(f.done() for f in (launched, allocator, app_started, boot_notice)):
                            raise RuntimeError("late UI activation in no-home control")
                    activation_event(logs, "session.ui.released")
                elif install_activity:
                    probe.terminate()
                    check_status(probe, -15, "installation SystemServer")
                else:
                    # Nothing ends the process that failed, as init would.
                    probe.kill()
                await_line(health, logs / "health.stderr", "died")
            try:
                # In the forced-timeout control, revoke before the independent
                # readiness observer reaches its own fixed ten-second deadline.
                if query_display:
                    # The readiness client has its own 10s deadline. As soon as the
                    # original display adapter reaches the boundary, start teardown.
                    stderr_path = logs / "managed.stderr"
                    with stderr_path.open() as log:
                        remaining = set(BOOTSTRAP_TIMEOUTS[expected_timeout])
                        while remaining and probe.poll() is None and time.monotonic() < revoke_at:
                            for line in log:
                                remaining.difference_update([m for m in remaining if m in line])
                            if remaining:
                                time.sleep(0.025)
                    revoke_at = time.monotonic()
                status = probe.wait(timeout=max(0, revoke_at - time.monotonic()) if expected_timeout else (90 if permission_service else 12))
            except subprocess.TimeoutExpired:
                if not expected_timeout:
                    raise
                missing = set(BOOTSTRAP_TIMEOUTS[expected_timeout])
                with (logs / "managed.stderr").open() as stderr:
                    for line in stderr:
                        if expected_timeout in ("ams-cpuset-jni", "incremental-jni", "suspend-blocker-jni", "power-init-jni", "auto-suspend-jni", "surface-control-jni", "color-space-jni", "display-events-jni", "display-enumeration-jni", "display-charset-jni", "compiler-settings") and "Driver returned error (BAD_VALUE)" in line:
                            raise RuntimeError("unexpected Binder BAD_VALUE")
                        if expected_timeout == "memtrack-jni" and "Cannot register AIDL android.frameworks.stats." in line:
                            raise RuntimeError("SystemServer could not register IStats")
                        missing.difference_update([marker for marker in missing if marker in line])
                if missing:
                    raise RuntimeError(f"unexpected bootstrap timeout, missing {sorted(missing)}")
                if expected_timeout in ("power-init-jni", "auto-suspend-jni", "surface-control-jni", "color-space-jni", "display-events-jni", "display-enumeration-jni", "display-charset-jni", "compiler-settings"):
                    observe = runpy.run_path(str(HERE / "suspend-blocker.py"))["observe"]
                    observe(broker.pid, 1)
                if query_power:
                    check_service("power", "active")
                if query_display:
                    check_service("display", "active")
                if host_control is not None:
                    # This descriptor is inherited only by the host broker. Require a
                    # real removal in the original adapter before stopping SystemServer.
                    host_control.sendall(b"\x01")
                    assert host_control.recv(1) == b"\x01"
                    await_line(probe, logs / "managed.stderr", "DisplayDeviceRepository: Display device removed:")
                    print("Original DisplayDeviceRepository observed compositor revocation while SystemServer was alive")
                probe.kill()
                status = probe.wait(timeout=3)
                if expected_timeout in ("power-init-jni", "auto-suspend-jni", "surface-control-jni", "color-space-jni", "display-events-jni", "display-enumeration-jni", "display-charset-jni", "compiler-settings"):
                    observe(broker.pid, 0)
                if query_power:
                    check_service("power", "revoked")
                if query_display:
                    check_service("display", "revoked")
                assert status == -9
                print(f"SystemServer: expected {expected_timeout} timeout, worker reaped")
            else:
                if expected_timeout:
                    raise RuntimeError(f"expected {expected_timeout} timeout, SystemServer exit={status}")
            if expected_timeout == "permission-class":
                data=(logs / "managed.stderr").read_text(errors="replace")
                if "Failed to verity-protect" in data or "Failed to write reserve copy" in data:
                    raise RuntimeError("the upstream integrity or reserve operation failed")
                if reopen_users and "userlist.xml not found" in data:
                    raise RuntimeError("the existing user catalog was not read")
                check_sealed_records(snapshot, user_store, USER_RECORDS)
            if framework and server:
                print(f"SystemServer confined startup: exit={status}")
                if display_storage:
                    system = snapshot / "data/system"
                    state = system / "display-manager-state.xml"
                    metadata = state.lstat()
                    if (not stat.S_ISREG(metadata.st_mode) or stat.S_IMODE(metadata.st_mode) != 0o600
                            or metadata.st_nlink != 1 or metadata.st_size != 271):
                        raise RuntimeError("unexpected private display state metadata")
                    if hashlib.sha256(state.read_bytes()).hexdigest() != "65c0b67ebc6b1e4517da989d29b5a72d5cb81f0b45b57128c8b3716120d0204c":
                        raise RuntimeError("display state differs from the ABX decoded by Android")
                    expected = {"ifw", state.name}
                    if user_store:
                        expected.add("users")
                    if package_storage:
                        expected |= {"packages.xml", "packages.xml.reservecopy", "packages.list"}
                    if {entry.name for entry in system.iterdir()} != expected:
                        raise RuntimeError("unexpected write in the private system directory")
                    print("DisplayManager committed the Android-verified 271-byte ABX with mode 0600")
                if compiler_properties:
                    with (logs / "managed.stderr").open() as stderr:
                        required = {"WaitForDisplay took to complete", "PackageManagerTiming: createSubComponents"}
                        for line in stderr:
                            if 'Access denied finding property "pm.dexopt.' in line or "PMS compiler filter settings are bad." in line:
                                raise RuntimeError("PackageManager rejected the projected compiler configuration")
                            required.difference_update([mark for mark in required if mark in line])
                        if required:
                            raise RuntimeError(f"PackageManager did not reach {sorted(required)}")
                    print("PackageManager validated compiler settings and entered createSubComponents")
                if aosp_profile:
                    transcript = (logs / "managed.stderr").read_text(errors="replace")
                    scanned = {line.split("PackageManager: ", 1)[1].split(" changed; collecting certs")[0]
                               for line in transcript.splitlines() if " changed; collecting certs" in line}
                    release = "@AP3A.240905.015.A2"
                    expected = {f"/system/apex/{module}.apex" for module in ("com.android.art", *ROLE_APEX)} | {
                        "/system/framework/framework-res.apk", "/system/app/ExtShared",
                        "/system/priv-app/PackageInstaller",
                        f"/apex/com.android.permission/priv-app/PermissionController{release}",
                        f"/apex/com.android.permission/priv-app/SafetyCenterResources{release}",
                        f"/apex/com.android.extservices/priv-app/ExtServices-sminus{release}",
                        f"/apex/com.android.adservices/priv-app/AdServicesApk{release}",
                        f"/apex/com.android.adservices/app/SdkSandbox{release}"}
                    if len(role_apex) == 4:
                        expected.update({"/system/apex/com.android.tethering.apex",
                                         f"/apex/com.android.tethering/priv-app/ServiceConnectivityResources{release}"})
                    if system_providers:
                        expected.update(f"/{Path(apk).parent}" for apk in SYSTEM_PROVIDERS)
                    if module_metadata:
                        metadata_dir = "/" + str(Path(MODULE["DEST"]).parent)
                        expected.add(metadata_dir)
                    if fused_location:
                        fused_dir = "/" + str(Path(FUSED["DEST"]).parent)
                        expected.add(fused_dir)
                    package_count = len(expected)
                    if package_storage and reopen_users:
                        # The stored settings vouch for every application that did not
                        # change. They never hold an APEX, and the platform package
                        # is staged anew each session.
                        expected = {path for path in expected
                                    if path.endswith((".apex", "/framework-res.apk"))}
                        if module_metadata and not metadata_installed:
                            expected.add(metadata_dir)
                        if fused_location and not fused_installed:
                            expected.add(fused_dir)
                        if "[firstBoot]" in transcript:
                            raise RuntimeError("PackageManager did not recognize its own settings")
                    if scanned != expected:
                        raise RuntimeError(f"unexpected package set: {sorted(scanned ^ expected)}")
                    # The constructor aborts unless each of its six required roles resolves.
                    missing = [marker for marker in (f"packageCount: {package_count} ", "Time to scan packages:",
                                                     "reconcileAppsData for null u0") if marker not in transcript]
                    if missing:
                        raise RuntimeError(f"PackageManager did not pass its role lookups: {missing}")
                    # Packages that are not core get their data after the settings.
                    provider_ran = system_providers and package_storage and not installd_death
                    deferred = ["com.android.adservices.api", "com.android.packageinstaller"] if package_storage else []
                    if package_storage and len(role_apex) == 4:
                        deferred.append("com.android.connectivity.resources")
                    if module_metadata:
                        deferred.append(MODULE["PACKAGE"])
                    check_installd_boot(logs, transcript, installd_death, system_providers, provider_ran,
                                        deferred=deferred, volume=volume, fused_location=fused_location, activity=install_activity)
                    print(f"PackageManager scanned {package_count} packages and resolved its required roles")
                    if provider_ran:
                        created = "SettingsProvider: Generated and saved new ANDROID_ID"
                        if "InstallSystemProviders took to complete" not in transcript:
                            raise RuntimeError("SettingsProvider did not finish")
                        if volume and reopen_users:
                            current = secure.read_bytes()
                            if recovering:
                                if created in transcript:
                                    raise RuntimeError("recovery replaced Android identity")
                                runpy.run_path(str(HERE / "secure-settings.py"))["recovered_defaults"](previous, current)
                            elif setup:
                                if created in transcript:
                                    raise RuntimeError("provisioning replaced Android identity")
                                runpy.run_path(str(HERE / "secure-settings.py"))["provision_defaults"](previous, current, transcript)
                            elif created in transcript or current != previous:
                                runpy.run_path(str(HERE / "secure-settings.py"))["diagnose"](previous, current)
                                mismatch = RuntimeError("SettingsProvider replaced the saved secure settings")
                                if not HOME_PROFILE or created in transcript:
                                    raise mismatch
                                # Fail the same byte oracle after supervised withdrawal.
                                contract_errors.append(mismatch)
                        elif created not in transcript:
                            raise RuntimeError("SettingsProvider did not initialize ANDROID_ID")
                        print("The original SettingsProvider initialized user 0 during InstallSystemProviders")
                        if device_config_service:
                            lifecycle = "com.android.server.deviceconfig.DeviceConfigInit$Lifecycle"
                            if (f"Starting {lifecycle}" not in transcript
                                    or f"ClassNotFoundException: {lifecycle}" in transcript
                                    or "StartHintManager took to complete" not in transcript):
                                raise RuntimeError("the original DeviceConfig service did not reach HintManager")
                            print("The original DeviceConfig lifecycle started from the reference service jar")
                        if hint_manager_service:
                            hint_start = transcript.index("SystemServerTiming: StartHintManager")
                            hint_end = transcript.index("StartHintManager took to complete", hint_start)
                            if ("Trying to get transport of android.hardware.power@1.0::IPower/default without hwservicemanager"
                                    not in transcript[hint_start:hint_end]
                                    or "Unable to start service com.android.server.power.hint.HintManagerService"
                                    in transcript
                                    or "StartRoleManagerService took to complete" not in transcript
                                    or "StartVibratorManagerService took to complete" not in transcript):
                                raise RuntimeError("HintManager did not complete the headless boot path")
                            print("The original HintManager started without a declared Power HAL")
                        if vibrator_manager_service:
                            if ("StartVibratorManagerService took to complete" not in transcript
                                    or "StartDynamicSystemService took to complete" not in transcript
                                    or "Starting com.android.server.alarm.AlarmManagerService" not in transcript):
                                raise RuntimeError("VibratorManager did not advance to AlarmManager")
                            print("The original VibratorManager started and boot reached AlarmManager")
                        if alarm_service:
                            if ("timerfd_create(8) failed: Operation not permitted" not in transcript
                                    or "StartAlarmManagerService took to complete" not in transcript):
                                raise RuntimeError("AlarmManager did not reach the clock service after denying wake alarms")
                            print("AlarmManager observed EPERM for wake timers and reached SystemClockTime")
                        if system_clock_service:
                            if ("SystemServerTiming: StartInputManagerService" not in transcript
                                    or "No implementation found for long com.android.server.SystemClockTime.init()" in transcript
                                    or "Setting time of day to sec=" in transcript):
                                raise RuntimeError("SystemClockTime did not initialize without changing the clock")
                            print("SystemClockTime initialized and boot reached InputManager without a clock write")
                    if package_storage and reopen_users:
                        print("PackageManager recognized the settings of the previous session")
                    if package_storage:
                        check_package_settings(logs, snapshot, user_store, transcript, system_providers, len(role_apex) == 4, module_metadata, fused_location, install_activity)
                        check_lmkd_boot(logs, areas, transcript, probe.pid, int(lmkd_death))
                    elif "unlinkat fora do diretório concedido" not in transcript:
                        raise RuntimeError("the boot did not stop at the PackageManager settings")
                    else:
                        print("PackageManager reached its own settings; the session grants no storage for them")
                if permission_service and native_system_server == "package-abi" and not aosp_profile:
                    transcript = (logs / "managed.stderr").read_text(errors="replace")
                    markers = (
                        "/system/framework/framework-res.apk changed; collecting certs",
                        "Finished scanning system apps.",
                        "Finished scanning non-system apps.",
                        "There must be exactly one installer; found []",
                    )
                    missing = [marker for marker in markers if marker not in transcript]
                    if missing or not re.search(r"Finished scanning system apps\.[^\n]*packageCount: 2\b", transcript):
                        raise RuntimeError(f"incomplete two-package scan: {missing}")
                    print("PackageManager scanned the ART APEX and platform APK and required an installer")
                if expect_file_observer_stop:
                    check_status(probe, 3, "FileObserver boundary")
                    markers = {
                        "MemtrackProxyService took to complete",
                        "Unable to load Power.Stats.HAL. Setting rail availability to false",
                        "IntentFirewall: Read new rules (A:1 B:0 S:0)",
                        "inotify_add_watch: máscara fora do contrato de arquivos concedidos",
                    }
                    watch_mask_verified = False
                    with (logs / "managed.stderr").open() as stderr:
                        for line in stderr:
                            if re.search(r"syscall pendente nr=27 args=\[[0-9a-f]+, [0-9a-f]+, 3c8,", line):
                                watch_mask_verified = True
                            if "Driver returned error (BAD_VALUE)" in line:
                                raise RuntimeError("unexpected Binder BAD_VALUE")
                            markers.difference_update([m for m in markers if m in line])
                    if markers or not watch_mask_verified:
                        raise RuntimeError(f"unexpected watch mask or bootstrap stop, missing {markers}")
                    print("FileObserver requested a named directory watch (mask 0x3c8); Activity Manager is not ready")
                if native_system_server:
                    with (logs / "managed.stderr").open() as stderr:
                        native_result = next((line for line in stderr
                                              if "nativeloader: Load /system/lib64/libandroid_servers.so" in line), "")
                    if native_system_server == "stock":
                        assert 'android.hardware.power-V5-ndk.so' in native_result
                    else:
                        assert native_result.rstrip().endswith(": ok")
                    print(native_result.strip())
                if property_service:
                    data = system_area.read_bytes()
                    for key in ("start_count", "start_elapsed", "start_uptime"):
                        name = f"sys.system_server.{key}".encode()
                        value = property_value(data, name)
                        assert value.isdigit(), (key, value)
                        if key == "start_count":
                            assert value == b"1", value
                        print(f"Bionic SystemServer published {name.decode()}={value.decode()}")
                    if apex_archive:
                        nonce = property_value(cache_area.read_bytes(), b"cache_key.is_compat_change_enabled")
                        assert nonce.removeprefix(b"-").isdigit(), nonce
                        print(f"Bionic SystemServer published cache invalidation nonce={nonce.decode()}")
                    if property_store:
                        persistent = (property_store / "persistent_properties").read_bytes()
                        assert b"persist.sys.timezone\x12\x03GMT" in persistent
                        print("private userdata: original SystemServer persisted the session time zone")

            elif framework:
                check_status(probe, 1, "ActivityThread without an Activity Manager")
                with (logs / "managed.stderr").open() as stderr:
                    if not any("IActivityManager.attachApplication" in line
                               and "null object reference" in line for line in stderr):
                        raise RuntimeError(f"unexpected ActivityThread failure; see {logs}")
                print("ActivityThread found no activity service in the admitted Binder domain")
            elif provider:
                print(f"binder probe against stock Service Manager with isolated provider=True: exit={status}")
                check_status(probe, 0, "managed Binder Probe")
                assert "binder: activity=present ping=ok absent=not-found" in (logs / "managed.stdout").read_text()
                service.terminate()
                check_status(service, -15, "fixture Binder provider")
            else:
                print(f"binder probe against stock Service Manager with isolated provider=False: exit={status}")
                check_status(probe, 1, "managed Binder Probe without activity")
                assert "java.lang.AssertionError: Binder probe status 2" in (logs / "managed.stderr").read_text()
        if launching_activity and not artd_verify:
            activation_event(logs, "session.app_only")
            if list(logs.glob("artd-*.stdout")):
                raise RuntimeError("unexpected artd activation on unchanged installed profile")
        if artd_verify:
            before = len(list(logs.glob("artd-*.stdout")))
            print(f"artd launches before maintenance={before}", flush=True)
            # On a new volume the initial dexopt worker can already have
            # retired before PackageInstaller requests another one. Drain
            # these generations before testing concurrent maintenance clients.
            provisioning = recovering or bool(install_activity and not reopen_users)
            if provisioning:
                if before not in (1, 2):
                    raise RuntimeError("unexpected provision activation count")
                for number in range(1, before + 1):
                    if exits.get(timeout=15) != (number, 0):
                        raise RuntimeError("provisioning artd failed to retire")
            elif before != int(not reopen_users):
                raise RuntimeError("unexpected boot activation count for unchanged Android profile")
            shared = before + 1 if provisioning else 1
            clients = []
            for index, channel in enumerate(maintenance[:2]):
                fd = channel.fileno()
                clients.append(stack.enter_context(process(
                    [driver, "artd-observer", str(fd)], [fd], logs, f"maintenance-{index}")))
                channel.close()
            for index, child in enumerate(clients):
                check_status(child, 0, "artd maintenance")
                print((logs / f"maintenance-{index}.stdout").read_text().strip())
            if len(list(logs.glob("artd-*.stdout"))) != shared:
                raise RuntimeError("concurrent requests launched more than one artd")
            # LazyServiceRegistrar polls its actual client holds every five seconds.
            if exits.get(timeout=15) != (shared, 0):
                raise RuntimeError("artd did not exit normally after losing clients")
            channel = maintenance[2]
            fd = channel.fileno()
            child = stack.enter_context(process(
                [driver, "artd-observer", str(fd)], [fd], logs, "maintenance-restart"))
            channel.close()
            check_status(child, 0, "reactivated artd")
            if len(list(logs.glob("artd-*.stdout"))) != shared + 1:
                raise RuntimeError("missing artd reactivation")
            if (launching_activity or provisioning) and exits.get(timeout=15) != (shared + 1, 0):
                raise RuntimeError("reactivated artd failed to release its final client")
        if installd:
            if lmkd:
                lmkd.terminate()
                check_status(lmkd, -15, "lmkd at session shutdown")
                # The places of an lmkd that did not need one hold the session.
                for end in (*lmkd_peers, *(client for _, client in lmkd_channels)):
                    end.close()
                health.terminate()
                check_status(health, -15, "battery HAL at session shutdown")
                if observe_health("revoked", "system_server", [HEALTH_INFO]) != {HEALTH_INFO: "not found"}:
                    raise RuntimeError("the battery HAL outlived its process")
                print("battery HAL: refused to another role, hidden from installd, told BatteryService "
                      "about the battery and withdrawn after its death")
            if keystore:
                shutdown_keystore()
            if gatekeeper:
                shutdown_gatekeeper()
            if audio_policy:
                shutdown_audio(probe.pid, contract_errors)
            if netd:
                await_line(network_service, logs / "netd.stderr", "died, remaining 0")
                history = (logs / "netd.stderr").read_text()
                system = (logs / "managed.stderr").read_text()
                if ("netd: rejected" in history or "netd: watching listener" not in history
                        or "StartNetworkManagementService took to complete" not in system
                        or "Failure starting NetworkManagement Service" in system):
                    contract_errors.append(RuntimeError("INetd listener registration or startup failed"))
                network_service.terminate()
                check_status(network_service, -15, "netd at session shutdown")
                observe_netd("revoked", "system_server", "false")
            if vold:
                await_line(volume_service, logs / "vold.stderr", "vold: listener died")
                history = (logs / "vold.stderr").read_text()
                system = (logs / "managed.stderr").read_text()
                if ("vold: rejected" in history or 'Exception in thread "StorageManagerService"' in system
                        or "vold: unlocked CE policies 0" not in history):
                    contract_errors.append(RuntimeError("IVold failed during SystemServer bootstrap"))
                if direct:
                    if any(stage in system for stage in ("StartOtaDexOptService", "StartNetworkTimeUpdateService")):
                        contract_errors.append(RuntimeError("unexpected device service on direct launch"))
                    inventory = [line for line in (logs / "managed.stdout").read_text().splitlines()
                                 if line.startswith(("headless: sRegularCodecInfos=", "headless: sAllCodecInfos="))]
                    if inventory != ["headless: sRegularCodecInfos=0", "headless: sAllCodecInfos=0"]:
                        contract_errors.append(RuntimeError("changed M05 codec inventory"))
                    if os.environ.get("AETHER_TEST_LOCAL_CODECS") == "1" and (
                            "Waiting for service 'media.player'" in system
                            or "MediaCodecList: Allowing only non-surface-encoder OMX codecs" not in system):
                        contract_errors.append(RuntimeError("unexpected M05 codec discovery"))
                if direct or window_barrier:
                    check_server_evidence((logs / "managed.stdout").read_text(), direct)
                if (direct or window_barrier) and not direct_storage_order(system, history, restore):
                    contract_errors.append(RuntimeError("unverified direct storage reset or CE preparation"))
                if "Running fstrim idle maintenance" in system:
                    required = ("vold: needsCheckpoint false", "vold: fstrim finished without block targets")
                    if any(event not in history for event in required):
                        contract_errors.append(RuntimeError("incomplete IVold maintenance"))
                if restore:
                    history_service.terminate()
                    check_status(history_service, -15, "storaged at shutdown")
                    usage = (logs / "storaged.stderr").read_text()
                    if ("storaged: rejected" in usage or "storaged: loaded empty CE history" not in usage
                            or "vold: emulated;0 created unmounted" not in history
                            or history.count("vold: reset user inventory") != 2
                            or history.count("vold: added user 0 serial=0") != 2
                            or history.count("vold: application storage retired") != 1):
                        contract_errors.append(RuntimeError("invalid storage replay"))
                volume_service.terminate()
                check_status(volume_service, -15, "vold at session shutdown")
                observe_vold("revoked", "system_server", 62, "None")
            if not installd_death:
                installd.terminate()
                check_status(installd, -15, "installd at session shutdown")
            observe_installd("revoked", "system_server", "not found")
            print("installd: refused to another role, hidden from shell, answered system_server "
                  "and withdrawn after its death")
        if apex_provider:
            apex_provider.terminate()
            check_status(apex_provider, -15, "APEX provider at session shutdown")
        if install_activity:
            manager.terminate()
            check_status(manager, -15, "session Service Manager")
        else:
            manager.kill()
            check_status(manager, -9, "original Service Manager")
        if artd:
            artd_worker.result(timeout=6)
        check_status(client, 0, "property reader")
        check_status(broker, 0, "context authority")
        assert "readiness withdrawn=false" in (logs / "reader.stdout").read_text()
    print("binder readiness: Bionic observed false, true after context admission, and false after revocation")
    if launching_activity:
        activation_event(logs, "session.readiness.withdrawn")
        if direct:
            try:
                check_direct_windows((logs / "managed.stderr").read_text(errors="replace"),
                                     (logs / "authority.stderr").read_text(errors="replace"))
            except RuntimeError as failure:
                contract_errors.append(failure)
        if control_case:
            print(f"shutdown control {control_case}: readiness revoked, no lifecycle verdict")
    if contract_errors:
        raise RuntimeError("\n".join(str(error) for error in contract_errors))
    if server and status != 0 and not property_service:
        raise RuntimeError(f"SystemServer did not complete, status={status}; see {logs}")
    if server and property_service:
        print(f"SystemServer completion remains a separate result: exit={status}; see {logs}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--visual-window",type=int)
    parser.add_argument("--core-admission", action="store_true")
    parser.add_argument("--prepare-user", action="store_true")
    parser.add_argument("--logs", required=True, type=Path)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--scheduler", action="store_true")
    modes.add_argument("--surface-compositor", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--surface-layers", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--parcels", action="store_true")
    modes.add_argument("--manager-threads", action="store_true")
    modes.add_argument("--manager-ping", action="store_true")
    modes.add_argument("--manager-lookup", action="store_true")
    modes.add_argument("--transfer", action="store_true")
    modes.add_argument("--oneway", action="store_true")
    modes.add_argument("--callback", action="store_true")
    modes.add_argument("--wide-parcel", action="store_true")
    modes.add_argument("--registered-service", action="store_true")
    modes.add_argument("--apex-service", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--files", action="store_true")
    modes.add_argument("--reference-properties", action="store_true")
    modes.add_argument("--readiness", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--managed", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--managed-with-provider", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--session-lifecycle", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--activity-thread-no-service", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    modes.add_argument("--system-server-bootstrap", type=Path, metavar="ANDROID_PROPERTY_AREAS")
    parser.add_argument("--apex-archive", type=Path, metavar="ART_0004_APEX")
    parser.add_argument("--aosp-profile", type=Path, metavar="PROFILE",
                        help="profile published by aosp-profile/build.py, with the r1 platform package")
    parser.add_argument("--installd-death", action="store_true",
                        help="kill installd while PackageManager scans the packages")
    parser.add_argument("--tethering-apex", type=Path, help="verified M05 connectivity projection")
    parser.add_argument("--role-apex", type=Path, nargs=3, default=(),
                        metavar=("PERMISSION", "EXTSERVICES", "ADSERVICES"),
                        help="verified projections from apex-tools/projection.py, in this order")
    parser.add_argument("--framework-assets", type=Path)
    parser.add_argument("--user-store", type=Path, metavar="HOST_ENVIRONMENT")
    parser.add_argument("--permission-service", action="store_true")
    parser.add_argument("--reopen-users", action="store_true")
    parser.add_argument("--display-storage", action="store_true")
    parser.add_argument("--package-storage", action="store_true",
                        help="let PackageManager rewrite its settings under the integrity store")
    parser.add_argument("--lmkd-death", action="store_true",
                        help="kill lmkd after the ActivityManager connects, and start another")
    parser.add_argument("--revoke-display", action="store_true")
    parser.add_argument("--compiler-properties", action="store_true")
    parser.add_argument("--system-providers", action="store_true")
    parser.add_argument("--device-config-service", action="store_true")
    parser.add_argument("--hint-manager-service", action="store_true")
    parser.add_argument("--vibrator-manager-service", action="store_true")
    parser.add_argument("--alarm-service", action="store_true")
    parser.add_argument("--system-clock-service", action="store_true")
    parser.add_argument("--artd-verify", action="store_true")
    parser.add_argument("--artd", action="store_true")
    parser.add_argument("--netd", action="store_true")
    parser.add_argument("--dnsresolver", action="store_true")
    parser.add_argument("--network-stats", action="store_true")
    parser.add_argument("--connectivity-service", action="store_true")
    parser.add_argument("--vold", action="store_true")
    parser.add_argument("--persistent-data", action="store_true")
    parser.add_argument("--fused-location", action="store_true")
    parser.add_argument("--module-metadata", action="store_true")
    parser.add_argument("--companions", action="store_true")
    activity = parser.add_mutually_exclusive_group()
    parser.add_argument("--launch-mode", choices=("hosted", "event", "direct", "no-home", "install-home", "transient", "window"), default="hosted")
    activity.add_argument("--launch-activity", nargs=2, metavar=("DIRECTORY", "SHA256"))
    activity.add_argument("--install-activity", nargs=2, metavar=("DIRECTORY", "SHA256"))
    parser.add_argument("--keystore", choices=("create", "reopen"))
    parser.add_argument("--gatekeeper", action="store_true")
    parser.add_argument("--audio-parameters", action="store_true")
    parser.add_argument("--audio-policy", action="store_true")
    parser.add_argument("--audio-client", action="store_true", help="use the verified routing and volume JNI")
    parser.add_argument("--window-manager-profile", type=Path, metavar="VERIFIED_PROFILE")
    parser.add_argument("--window-manager-boundary", metavar="BOOT_LOG_MARKER")
    parser.add_argument("--process-cpuset", action="store_true")
    parser.add_argument("--exercise-rule-updates", action="store_true")
    parser.add_argument("--property-service", action="store_true")
    parser.add_argument("--property-store", type=Path, metavar="PRIVATE_USERDATA")
    parser.add_argument("--system-server-native",
                        choices=("stock", "selective", "hwui-policy", "power-stats", "istats", "memtrack", "meminfo", "memory-pressure", "incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi"))
    timeouts = parser.add_mutually_exclusive_group()
    timeouts.add_argument("--expect-ui-thread-timeout", dest="expected_timeout",
                          action="store_const", const="ui-thread")
    timeouts.add_argument("--expect-apex-service-timeout", dest="expected_timeout",
                          action="store_const", const="apex-service")
    timeouts.add_argument("--expect-istats-jni-timeout", dest="expected_timeout",
                          action="store_const", const="istats-jni")
    timeouts.add_argument("--expect-memtrack-jni-timeout", dest="expected_timeout",
                          action="store_const", const="memtrack-jni")
    parser.add_argument("--system-server-no-trace", action="store_true")
    timeouts.add_argument("--expect-permission-class-timeout", dest="expected_timeout", action="store_const", const="permission-class")
    timeouts.add_argument("--expect-compiler-settings-timeout", dest="expected_timeout",
                          action="store_const", const="compiler-settings")
    timeouts.add_argument("--expect-display-charset-jni-timeout", dest="expected_timeout",
                          action="store_const", const="display-charset-jni")
    timeouts.add_argument("--expect-display-enumeration-jni-timeout", dest="expected_timeout",
                          action="store_const", const="display-enumeration-jni")
    timeouts.add_argument("--expect-display-events-jni-timeout", dest="expected_timeout",
                          action="store_const", const="display-events-jni")
    timeouts.add_argument("--expect-color-space-jni-timeout", dest="expected_timeout",
                          action="store_const", const="color-space-jni")
    timeouts.add_argument("--expect-surface-control-jni-timeout", dest="expected_timeout",
                          action="store_const", const="surface-control-jni")
    timeouts.add_argument("--expect-auto-suspend-jni-timeout", dest="expected_timeout",
                          action="store_const", const="auto-suspend-jni")
    timeouts.add_argument("--expect-power-init-jni-timeout", dest="expected_timeout",
                          action="store_const", const="power-init-jni")
    timeouts.add_argument("--expect-suspend-blocker-jni-timeout", dest="expected_timeout",
                          action="store_const", const="suspend-blocker-jni")
    timeouts.add_argument("--expect-incremental-jni-timeout", dest="expected_timeout",
                          action="store_const", const="incremental-jni")
    timeouts.add_argument("--expect-ams-cpuset-jni-timeout", dest="expected_timeout",
                          action="store_const", const="ams-cpuset-jni")
    timeouts.add_argument("--expect-file-observer-stop", action="store_true")
    args = parser.parse_args()
    if args.prepare_user and (args.core_admission or not args.launch_activity or args.launch_mode != "direct"
                              or not args.reopen_users or os.getenv("AETHER_TEST_LATE_RESET")):
        parser.error("setup requires a dedicated direct session")
    if args.visual_window is not None and not (
            args.core_admission and args.launch_activity
            and args.launch_activity[1] in VISUAL_FILES and 0 <= args.visual_window <= 300):
        parser.error("a native window requires an admitted visual fixture")
    if args.core_admission:
        if not args.launch_activity or args.launch_mode != "direct":
            parser.error("Core admission requires a direct launch")
        args.core_admission = socket.socket(fileno=os.dup(0))
        with open(os.devnull, "rb") as empty:
            os.dup2(empty.fileno(), 0)
    if args.reference_properties:
        reference_properties(args.logs)
        return
    if args.installd_death and not args.aosp_profile:
        parser.error("--installd-death requires --aosp-profile")
    if args.system_providers and not args.package_storage:
        parser.error("--system-providers requires --package-storage")
    if args.system_clock_service and not args.alarm_service:
        parser.error("--system-clock-service requires --alarm-service")
    if args.network_stats and not args.connectivity_service:
        parser.error("--network-stats requires --connectivity-service")
    if args.connectivity_service and not (args.netd and args.device_config_service):
        parser.error("--connectivity-service requires --netd and --device-config-service")
    if args.dnsresolver and not args.netd:
        parser.error("--dnsresolver requires --netd")
    if args.netd and not args.vold:
        parser.error("--netd follows the IVold bootstrap boundary")
    if args.vold and not (args.persistent_data and args.artd):
        parser.error("--vold requires the persistent directory and verified mount inventory")
    if args.persistent_data and not (args.package_storage and args.user_store and args.aosp_profile):
        parser.error("--persistent-data requires --package-storage, --user-store and --aosp-profile")
    if args.artd_verify and not (args.artd and args.persistent_data):
        parser.error("--artd-verify requires --artd and --persistent-data")
    if args.artd and not (args.window_manager_profile and args.property_service and args.apex_archive):
        parser.error("--artd requires the WindowManager session, property service and ART archive")
    if args.fused_location and not args.module_metadata:
        parser.error("--fused-location requires the module metadata profile")
    if args.module_metadata and not (args.companions and args.aosp_profile and args.persistent_data):
        parser.error("--module-metadata requires the persistent companion profile")
    if args.companions and not (args.connectivity_service and args.role_apex):
        parser.error("--companions requires connectivity and verified role APEXes")
    if args.launch_mode in ("install-home", "transient", "window") and not HOME_PROFILE:
        parser.error("requires separate HOME profile")
    if args.launch_mode == "install-home" and (not args.install_activity or not args.reopen_users):
        parser.error("install HOME after provisioning the reference APK")
    if args.launch_mode not in ("hosted", "install-home") and (not args.launch_activity or args.artd_verify):
        parser.error("event and no-home require a launch without synthetic maintenance")
    if args.launch_activity:
        if not args.reopen_users:
            parser.error("launch requires the previously installed environment")
        args.install_activity = args.launch_activity
    if args.install_activity:
        if not args.keystore or args.window_manager_boundary != "D SystemServerTiming: UpdateWatchdogTimeout":
            parser.error("installation requires the persistent SystemServer after startup")
        if HOME_PROFILE:
            verify_home(Path(args.install_activity[0]))
        if args.install_activity[1] in VISUAL_FILES:
            fresh = not args.launch_activity and args.launch_mode == "hosted" and not args.reopen_users
            opening = (args.core_admission and args.launch_mode == "direct"
                       and args.install_activity[1] in VISUAL_FILES
                       and not os.getenv("AETHER_TEST_ACTIVITY_SHUTDOWN") and not os.getenv("AETHER_TEST_LATE_RESET"))
            if HOME_PROFILE or not (fresh or args.prepare_user or opening):
                parser.error("visual profile requires isolated installation or user preparation")
        certificate = verify_activity(Path(args.install_activity[0]), args.install_activity[1])
        if args.launch_activity:
            args.install_activity = [*args.install_activity, certificate]
    if args.keystore and not (args.gatekeeper and (args.reopen_users or args.keystore == "create") and args.system_server_no_trace):
        parser.error("--keystore requires GateKeeper, a persistent user and disabled guest traces")
    if args.gatekeeper and not (args.audio_parameters and args.persistent_data):
        parser.error("--gatekeeper requires persistent data and audio parameters")
    if args.audio_parameters and (not args.audio_policy or args.window_manager_boundary == AUDIO_FLINGER_WAIT):
        parser.error("--audio-parameters requires --audio-policy and a later boundary")
    if args.audio_policy and (not args.audio_client or args.window_manager_boundary == AUDIO_POLICY_WAIT):
        parser.error("--audio-policy requires --audio-client and a boundary after policy lookup")
    if args.audio_client and not args.tethering_apex:
        parser.error("--audio-client requires --tethering-apex")
    if args.window_manager_profile and not (args.system_server_bootstrap and args.system_clock_service):
        parser.error("--window-manager-profile requires --system-server-bootstrap and --system-clock-service")
    if bool(args.window_manager_profile) != bool(args.window_manager_boundary):
        parser.error("--window-manager-profile and --window-manager-boundary must be supplied together")
    if args.alarm_service and not args.vibrator_manager_service:
        parser.error("--alarm-service requires --vibrator-manager-service")
    if args.vibrator_manager_service and not args.hint_manager_service:
        parser.error("--vibrator-manager-service requires --hint-manager-service")
    if args.hint_manager_service and not args.device_config_service:
        parser.error("--hint-manager-service requires --device-config-service")
    if args.device_config_service and not args.system_providers:
        parser.error("--device-config-service requires --system-providers")
    if args.lmkd_death and not args.package_storage:
        parser.error("--lmkd-death requires --package-storage")
    if args.package_storage and not (args.aosp_profile and args.display_storage and args.user_store):
        parser.error("--package-storage requires --aosp-profile, --display-storage and --user-store")
    if args.aosp_profile and not (args.role_apex and args.permission_service
                                  and args.system_server_native == "package-abi"):
        parser.error("--aosp-profile requires --role-apex and the package-abi profile with --permission-service")
    if args.tethering_apex:
        if not (args.role_apex and args.network_stats and args.dnsresolver and args.window_manager_profile):
            parser.error("--tethering-apex requires the WindowManager profile with role APEX, NetworkStats and DNS")
        args.role_apex.append(args.tethering_apex)
    if args.role_apex and not args.apex_archive:
        parser.error("--role-apex requires --apex-archive")
    if args.apex_service and not args.apex_archive:
        parser.error("--apex-service requires --apex-archive")
    if args.apex_archive and not (
        args.apex_service or args.system_server_native in ("hwui-policy", "power-stats", "istats", "memtrack", "meminfo", "memory-pressure", "incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi")
    ):
        parser.error("--apex-archive requires the isolated service or an advanced SystemServer profile")
    if args.apex_archive and args.expected_timeout in ("ui-thread", "apex-service"):
        parser.error("--apex-archive cannot be combined with a historical bootstrap timeout control")
    if args.property_service and not args.system_server_bootstrap:
        parser.error("--property-service requires --system-server-bootstrap")
    if (args.property_store or args.system_server_native) and not args.property_service:
        parser.error("--property-store and --system-server-native require --property-service")
    if args.expected_timeout in ("ui-thread", "apex-service") and args.system_server_native != "hwui-policy":
        parser.error("bootstrap timeout controls require --system-server-native hwui-policy")
    if args.expected_timeout == "istats-jni" and not (
        args.system_server_native == "power-stats" and args.apex_archive
    ):
        parser.error("--expect-istats-jni-timeout requires the power-stats profile and --apex-archive")
    if args.expected_timeout == "memtrack-jni" and not (
        args.system_server_native == "istats" and args.apex_archive
    ):
        parser.error("--expect-memtrack-jni-timeout requires the istats profile and --apex-archive")
    if args.expected_timeout == "permission-class" and not (args.user_store and args.system_server_native == "user-verity"):
        parser.error("--expect-permission-class-timeout requires --user-store and its JNI profile")
    if args.permission_service and (args.system_server_native not in ("user-verity", "package-signature", "package-abi") or not args.user_store or args.expected_timeout=="permission-class"):
        parser.error("--permission-service requires the user-verity profile and user store")
    if args.reopen_users and not args.user_store:
        parser.error("--reopen-users requires --user-store")
    if args.user_store and not (args.system_server_bootstrap and args.compiler_properties):
        parser.error("--user-store requires SystemServer and the compiler properties")
    if args.display_storage and (not args.system_server_bootstrap or args.system_server_native not in ("display-xml", "user-verity", "package-signature", "package-abi")):
        parser.error("--display-storage requires the display-xml SystemServer")
    if args.revoke_display and (not args.system_server_bootstrap or args.expected_timeout != "compiler-settings"):
        parser.error("--revoke-display requires the compiler-settings control after phase 100")
    if args.compiler_properties and (not args.system_server_bootstrap or args.system_server_native not in ("display-xml", "user-verity", "package-signature", "package-abi")):
        parser.error("--compiler-properties requires the display-xml SystemServer")
    if args.expected_timeout == "compiler-settings" and (args.system_server_native != "display-xml" or args.compiler_properties):
        parser.error("--expect-compiler-settings-timeout requires the display-xml profile")
    if args.expected_timeout == "display-charset-jni" and args.system_server_native != "display-device":
        parser.error("--expect-display-charset-jni-timeout requires the display-device profile")
    if args.expected_timeout == "display-enumeration-jni" and args.system_server_native != "display-events":
        parser.error("--expect-display-enumeration-jni-timeout requires the display-events profile")
    if args.expected_timeout == "display-events-jni" and args.system_server_native != "display-color":
        parser.error("--expect-display-events-jni-timeout requires the display-color profile")
    if args.expected_timeout == "color-space-jni" and args.system_server_native != "private-display":
        parser.error("--expect-color-space-jni-timeout requires the private-display profile")
    if args.expected_timeout == "surface-control-jni" and args.system_server_native != "power-bootstrap":
        parser.error("--expect-surface-control-jni-timeout requires the power-bootstrap profile")
    if args.expected_timeout == "auto-suspend-jni" and args.system_server_native != "power-init":
        parser.error("--expect-auto-suspend-jni-timeout requires the power-init profile")
    if args.expected_timeout == "power-init-jni" and args.system_server_native != "suspend-blocker":
        parser.error("--expect-power-init-jni-timeout requires the suspend-blocker profile")
    if args.expected_timeout == "suspend-blocker-jni" and args.system_server_native != "incremental":
        parser.error("--expect-suspend-blocker-jni-timeout requires the incremental profile")
    if args.system_server_native in ("incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi") and (not args.process_cpuset or args.expected_timeout == "incremental-jni"):
        parser.error("incremental requires --process-cpuset and a compatible oracle")
    if args.expected_timeout == "incremental-jni" and not args.process_cpuset:
        parser.error("--expect-incremental-jni-timeout requires --process-cpuset")
    if args.process_cpuset and (args.system_server_native not in ("memory-pressure", "incremental", "suspend-blocker", "power-init", "power-bootstrap", "private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi") or not args.apex_archive or args.expected_timeout == "ams-cpuset-jni"):
        parser.error("--process-cpuset requires the advanced bootstrap and a compatible oracle")
    if args.exercise_rule_updates and args.expected_timeout != "ams-cpuset-jni":
        parser.error("--exercise-rule-updates requires the AMS cpuset diagnostic")
    if args.system_server_no_trace and not args.system_server_bootstrap:
        parser.error("--system-server-no-trace requires --system-server-bootstrap")
    if (args.expect_file_observer_stop or args.expected_timeout == "ams-cpuset-jni") and not (
        args.system_server_native == "memory-pressure" and args.apex_archive
    ):
        parser.error("the IntentFirewall controls require the memory-pressure profile and --apex-archive")
    driver = runpy.run_path(str(HERE / "art-high-heap-bench.py"))["driver"](keystore=bool(args.keystore))
    if args.surface_compositor:
        surface_compositor(driver, args.logs, args.surface_compositor)
        return
    if args.surface_layers:
        isolation = Barrier(2)
        with ThreadPoolExecutor(max_workers=2) as peers:
            release = peers.submit(surface_compositor, driver, args.logs / "release",
                                   args.surface_layers, True, False, isolation)
            revocation = peers.submit(surface_compositor, driver, args.logs / "revocation",
                                      args.surface_layers, True, True, isolation)
        failures = [error for result in (release, revocation) if (error := result.exception())]
        if failures:
            raise ExceptionGroup("logical layer isolation", failures)
        return
    if args.scheduler:
        scheduler(driver, args.logs)
        return
    if args.parcels:
        parcels(driver, args.logs / "reply")
        parcels(driver, args.logs / "normal", "normal")
        parcels(driver, args.logs / "abrupt", "abrupt")
        return
    if args.transfer:
        transfer(driver, args.logs)
        return
    if args.oneway:
        oneway(driver, args.logs)
        return
    if args.callback:
        callback(driver, args.logs)
        return
    if args.wide_parcel:
        wide_parcel(driver, args.logs)
        return
    if args.files:
        binder_files(driver, args.logs / "accept", True)
        binder_files(driver, args.logs / "reject", False)
        return
    LOCAL["prepare_status"]()
    if args.apex_service:
        exercise_readiness(driver, args.logs, args.apex_service, apex_archive=args.apex_archive,
                           role_apex=args.role_apex)
        return
    if args.readiness:
        exercise_readiness(driver, args.logs, args.readiness)
        return
    if args.managed:
        exercise_readiness(driver, args.logs, args.managed, managed=True)
        return
    if args.managed_with_provider:
        exercise_readiness(driver, args.logs, args.managed_with_provider, managed=True, provider=True)
        return
    if args.session_lifecycle:
        artifacts = args.session_lifecycle
        exercise_readiness(driver, args.logs / "success", artifacts, managed=True, provider=True)
        exercise_readiness(driver, args.logs / "partial", artifacts, failure="partial")
        exercise_readiness(driver, args.logs / "timeout", artifacts, failure="timeout")
        return
    if args.activity_thread_no_service:
        if args.framework_assets is None:
            parser.error("--activity-thread-no-service requires --framework-assets")
        exercise_readiness(driver, args.logs, args.activity_thread_no_service,
                           framework=args.framework_assets)
        return
    if args.system_server_bootstrap:
        if args.framework_assets is None:
            parser.error("--system-server-bootstrap requires --framework-assets")
        exercise_readiness(driver, args.logs, args.system_server_bootstrap,
                           framework=args.framework_assets,
                           framework_mode="server-rule-updates" if args.exercise_rule_updates else "server-bootstrap",
                           property_service=args.property_service,
                           property_store=args.property_store, native_system_server=args.system_server_native,
                           expected_timeout=args.expected_timeout,
                           system_server_no_trace=args.system_server_no_trace, apex_archive=args.apex_archive,
                           expect_file_observer_stop=args.expect_file_observer_stop, process_cpuset=args.process_cpuset,
                           compiler_properties=args.compiler_properties, revoke_display=args.revoke_display,
                           display_storage=args.display_storage, user_store=args.user_store, reopen_users=args.reopen_users, permission_service=args.permission_service,
                           role_apex=args.role_apex, aosp_profile=args.aosp_profile, installd_death=args.installd_death,
                           package_storage=args.package_storage, lmkd_death=args.lmkd_death,
                           system_providers=args.system_providers, device_config_service=args.device_config_service,
                           hint_manager_service=args.hint_manager_service,
                           vibrator_manager_service=args.vibrator_manager_service, alarm_service=args.alarm_service,
                           system_clock_service=args.system_clock_service,
                           window_manager_profile=args.window_manager_profile, audio_client=args.audio_client, audio_policy=args.audio_policy, audio_parameters=args.audio_parameters, gatekeeper=args.gatekeeper, keystore=args.keystore, install_activity=args.install_activity, launch_mode=args.launch_mode, companions=args.companions, module_metadata=args.module_metadata, fused_location=args.fused_location,
                           window_manager_boundary=args.window_manager_boundary, artd=args.artd, persistent_data=args.persistent_data, artd_verify=args.artd_verify, core=args.core_admission, setup=args.prepare_user, visual_window=args.visual_window, vold=args.vold, netd=args.netd, connectivity_service=args.connectivity_service, network_stats=args.network_stats, dnsresolver=args.dnsresolver)
        return
    if args.registered_service:
        registered_service(driver, args.logs / "normal", False)
        registered_service(driver, args.logs / "abrupt", True)
        return
    if args.manager_ping or args.manager_lookup or args.manager_threads:
        stage = "manager-threads" if args.manager_threads else "manager-lookup" if args.manager_lookup else "manager-ping"
        manager_probe(driver, args.logs, stage)
        return
    overlap = Barrier(2, timeout=15)
    with ThreadPoolExecutor(max_workers=2) as jobs:
        normal = jobs.submit(exercise, driver, args.logs / "normal", False, overlap)
        abrupt = jobs.submit(exercise, driver, args.logs / "abrupt", True, overlap)
        normal.result()
        abrupt.result()
    print("binder domains: independent context owners remained active concurrently")


if __name__ == "__main__":
    main()
