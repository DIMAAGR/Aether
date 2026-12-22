#!/usr/bin/env python3
"""Shared hosted Android session. The differential entry owns synthetic scenarios."""
import argparse
import errno
import fcntl
from array import array
from collections import Counter
from concurrent.futures import Future, ThreadPoolExecutor
from contextlib import ExitStack, closing, contextmanager, nullcontext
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
from threading import Barrier, Lock
import time
import uuid
import zipfile
import xml.etree.ElementTree as ET

HOSTED = globals().get("HOSTED")
LAB = HOSTED is None
HERE = Path(__file__).resolve().parents[2] / "tests/differential"
ROOT = HERE.parents[1]


def check_volume_lease(store, lease):
    fd, dev, ino = lease
    root = store.lstat()
    data = (store / "data").lstat()
    if (os.get_inheritable(fd) or not stat.S_ISDIR(root.st_mode)
            or not os.path.samestat(os.fstat(fd), root)
            or not stat.S_ISDIR(data.st_mode) or (data.st_dev, data.st_ino) != (dev, ino)):
        raise RuntimeError("hosted volume changed")


def lab_script(path):
    if not LAB:
        raise RuntimeError("laboratory script unavailable in hosted session")
    return runpy.run_path(path)



if LAB:
    LOCAL = lab_script(str(HERE / "binder-policy.py"))
    wait_marker = lab_script(str(HERE / "host/hosted_log.py"))["wait_marker"]
    inode_identity = lab_script(str(HERE / "host/hosted_inode.py"))["inode_identity"]
else:
    def observation(fd, data, timeout):
        channel = OBSERVERS.get(timeout=timeout)
        try:
            channel.settimeout(timeout)
            if socket.send_fds(channel, [b"\x01"], [fd]) != 1:
                raise RuntimeError("observation descriptor missing")
            channel.sendall(data)
            with channel.makefile("rb") as response:
                size = int.from_bytes(response.read(2), "little")
                result = response.read(size)
                if not 0 < size <= 1024 or len(result) != size:
                    raise RuntimeError("incomplete observation")
        except BaseException:
            channel.close()
            raise
        OBSERVERS.put(channel)
        return result

    def inode_identity(path):
        fd = os.open(path, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW)
        try:
            result = observation(fd, b"I", 5)
            if not 0 < len(result) <= 1024:
                raise OSError("missing or invalid Android inode metadata")
            return result
        finally:
            os.close(fd)

    def wait_marker(worker, path, expected, timeout, suffix, fail_main):
        marker = expected.encode()
        flags = int(suffix) | (int(fail_main) << 1)
        data = struct.pack("<cIIBH", b"W", worker.pid, int(timeout * 1000), flags, len(marker))
        with path.open("rb") as log:
            outcome = observation(log.fileno(), data + marker, timeout + 1)
        if outcome != b"ok":
            raise RuntimeError(f"{outcome.decode(errors='replace')}: expected {expected!r}, "
                               f"exit={worker.poll()}; see {path}")

if LAB:
    ARTIFACTS = lab_script(str(ROOT / "tests/support/artifacts.py"))


def activation_event(logs, event, child=None):
    """Host observations only. Never infer a guest callback from process creation."""
    counters = os.environ.get("AETHER_TEST_ACTIVATION_TRACE") == "1"
    if not counters and not HOME_PROFILE:
        return
    import ctypes
    entry = dict(event=event, monotonic_ns=time.monotonic_ns())
    if event == "session.prepare" and not LAB and counters:
        raw = os.environ.pop("AETHER_TEST_CORE_UPTIME", None)
        if raw:
            entry["core_uptime_ns"] = [int(x) for x in raw.split(",")]
    if child is not None:
        entry["pid"] = child.pid
        if not counters and child.poll() is not None:
            entry.update(unavailable="exited", returncode=child.returncode)
    if child is not None and counters:
        # Darwin sys/resource.h: V6 (464 bytes) preserves the V2 prefix.
        # Energy is optional and sampled only at owned-child transitions.
        host = ctypes.CDLL(None, use_errno=True)
        scale = (ctypes.c_uint32 * 2)()
        usage = (ctypes.c_uint64 * 58)()
        if child.poll() is not None:
            entry["unavailable"] = "exited"
            entry["returncode"] = child.returncode
        elif host.mach_timebase_info(ctypes.byref(scale)):
            entry["unavailable"] = "timebase"
        else:
            has_energy = host.proc_pid_rusage(child.pid, 6, ctypes.byref(usage)) == 0
            if not has_energy and host.proc_pid_rusage(child.pid, 2, ctypes.byref(usage)):
                entry["errno"] = ctypes.get_errno()
            elif child.poll() is not None:
                entry["unavailable"] = "exited during sample"
            else:
                entry["timebase"] = list(scale)
                entry.update(zip(("user_ticks", "system_ticks", "idle_wakeups", "interrupt_wakeups",
                                  "pageins", "wired_bytes", "resident_bytes", "footprint_bytes",
                                  "start_ticks"), usage[2:11], strict=True))
                entry.update(disk_read=usage[18], disk_write=usage[19])
                if has_energy:
                    entry["energy_nj"] = usage[42]  # ri_energy_nj at byte 336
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
    if not LAB and command[0] == HOSTED[0]:
        if name in HOSTED_SERVICES:
            marker, program, flags = HOSTED_SERVICES[name]
            if (len(descriptors) != 1 or command[1:] != [program, str(descriptors[0]), *flags]
                    or env is not None or cwd != ROOT):
                raise RuntimeError("unexpected hosted service request")
            with socket.socket(fileno=os.dup(descriptors[0])) as control:
                control.settimeout(5)
                control.sendall(marker)
                with hosted_worker(control, logs, name) as child:
                    yield child
            return
        command = [command[0], "__hosted", *command[1:]]
        if command[2] == "linux-launch" and command[4] != "--no-trace":
            command.insert(4, "--no-trace")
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
    # Attachment waits use substring matching. A fatal main exception makes
    # these future milestones impossible even if Binder threads stay alive.
    fail_main = expected.startswith(("D SystemServerTiming: ", "V SystemServerTiming: ")) or expected in (
        AUDIO_POLICY_WAIT, "StartAudioService took to complete")
    wait_marker(worker, path, expected, timeout, suffix, fail_main)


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


class VisualRequest:
    """One private Core channel. Planning never grants storage or execution."""
    def __init__(self, channel, digest, interactive):
        channel.settimeout(5)
        self.channel = channel
        self.generation = channel.recv(16, socket.MSG_WAITALL)
        if len(self.generation) != 16 or digest not in VISUAL_FILES:
            raise RuntimeError("invalid Core session")
        channel.sendall(self.generation + digest.encode("ascii") + bytes([interactive]))
        selector = channel.recv(1)
        if len(selector) != 1 or selector[0] != (9 if interactive else 5):
            raise RuntimeError("Core refused visual request")
        self.selector = selector
        self.digest = digest
        self.dispatch = Future()

    def register_installd(self, worker):
        # ICE1 and APP1 travel directly from installd to the Core.
        self.channel.settimeout(15)
        try:
            self.channel.sendall(self.generation + b"I")
            if self.channel.recv(1) != b"I" or worker.poll() is not None:
                raise RuntimeError("unverified installd registration or CE volume")
        finally:
            self.channel.settimeout(5)

    def couple(self, digest):
        # Called once by the private shell supervisor. A failed dispatch
        # consumes the attempt. No Binder, CE or worker right is granted here.
        if digest != self.digest or not self.dispatch.set_running_or_notify_cancel():
            raise RuntimeError("invalid visual dispatch")
        self.channel.sendall(self.generation + self.selector)
        if self.channel.recv(1) != bytes([3]):
            raise RuntimeError("Core refused dispatch")
        self.dispatch.set_result(digest)

    def permits(self, digest):
        return self.dispatch.done() and not self.dispatch.cancelled() and self.dispatch.result() == digest

    def lifecycle(self, stage, app, logs):
        if not self.permits(self.digest) or app.poll() is not None:
            raise RuntimeError("lost visual owner")
        self.channel.sendall(self.generation + struct.pack("<ci", stage, app.pid))
        if self.channel.recv(1) != stage or app.poll() is not None:
            raise RuntimeError("Core refused visual lifecycle")
        name = {b"A": "attached", b"F": "finish", b"D": "destroyed"}[stage]
        activation_event(logs, "core.visual." + name, app)

    def lost(self, app, logs):
        if not self.permits(self.digest) or app.poll() is None:
            raise RuntimeError("unconfirmed visual loss")
        self.channel.sendall(self.generation + struct.pack("<ci", b"L", app.pid))
        if self.channel.recv(1) != b"L":
            raise RuntimeError("Core refused visual loss")
        activation_event(logs, "core.visual.lost", app)

    def proof(self, seq, tag, apk, ce, de):
        return self.generation + struct.pack("<5Q", seq, tag, apk, ce, de)


def consume_storage(channel):
    # The Binder call must already have completed before the launch request.
    # Missing, duplicate and stale grants all fail closed, even on buffered EOF.
    try:
        if channel.recv(2, socket.MSG_DONTWAIT) != bytes([1]):
            return False
    except BlockingIOError:
        return False
    return not select.select([channel], [], [], 0)[0]


def acquire_angle(scope, gpu, logs, own=False):
    # One channel per admitted producer. Preserve the request for ANGLE's
    # protocol validator. No SDK access or library hashing on unused channels.
    sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
    angle = sdk / "emulator/lib64/gles_angle"
    for library, expected in [
        ("libEGL.dylib", "8cfac25908b0b6e0a708a4fbd3500243c08c8ade3af776ea74b03542d558eee2"),
        ("libGLESv2.dylib", "6793f51493ba9482014a1a6138e14ee2610a3f72944abd12aeb09d1c9234856d"),
    ]:
        if hashlib.sha256((angle / library).read_bytes()).hexdigest() != expected:
            raise RuntimeError("unexpected ANGLE provider")
    provider = scope.enter_context(process(
        [ROOT / "target/m05-gles/angle_display", str(gpu.fileno())],
        [gpu.fileno()], logs, "home-angle" if own else "angle-display", env={}, cwd=angle))
    # ExitStack unwinds the app first, then closes our duplicate
    # even if spawn failed. Let ANGLE observe EOF and release Metal
    # before falling back to process()'s forced cleanup on timeout.
    scope.callback(check_status, provider, 0, "ANGLE display release")
    gpu.close()


def angle_requested(gpu):
    # Sole reader until handoff. EOF is withdrawal, never an acquisition.
    return bool(gpu.recv(1, socket.MSG_PEEK))


def acknowledge_boot(control, user, logs, boot_notice):
    if not boot_notice.done():
        records = sealed_inventory(user)
        previous = records.get(USER_ZERO) or records.get(USER_ZERO + ".backup")
        if not previous:
            raise RuntimeError("missing protected user before boot")
        activation_event(logs, "zygote.boot_completed")
        boot_notice.set_result(previous)
    control.sendall(struct.pack("<i", 0))


def supervise_setup(control, user, logs, boot_notice):
    # The setup session has no application endpoint or launch authority.
    while frame := control.recv(32, socket.MSG_WAITALL):
        if len(frame) != 32:
            raise RuntimeError("truncated setup notification")
        if frame == bytes(32):
            acknowledge_boot(control, user, logs, boot_notice)
        else:
            control.sendall(struct.pack("<i", -1))
            raise RuntimeError("unexpected process request during setup")


def supervise_ui(control, driver, framework, logs, peer, user, ready, serial, artifacts, profile,
                 session, role_env, launched, app_peer, app_started, digest, allocator_peer, allocator, boot_notice, mode, storage, core, setup, installd_owner=None):
    # One process grant per profile. Neither paths nor executable arguments are
    # supplied by the guest. Closing the session reaps even a blocked VM.
    with ExitStack() as running:
        used = False
        completed = False
        monitoring = False
        pending_angle = None
        sandbox_launch = None
        if os.getenv("AETHER_TEST_SANDBOX_APP") == "1":
            sandbox_launch = lab_script(str(HERE / "host/hosted_profile.py"))["prepare"](
                running, driver, framework, profile, ARTIFACTS["clone"])
        while True:
            if monitoring:
                sources = [control, storage]
                if pending_angle is not None:
                    sources.append(pending_angle)
                readable = select.select(sources, [], [])[0]
            if monitoring and storage in readable:
                if pending_angle is not None:
                    pending_angle.close()
                    pending_angle = None
                # Listener death, reset or worker loss retires this generation.
                # The supervisor still collects status and checks the transcript.
                activation_event(logs, "storage.revoked")
                app_started.result().terminate()
                monitoring = False
            elif monitoring and control not in readable:
                if angle_requested(pending_angle):
                    activation_event(logs, "angle.request")
                    acquire_angle(angle_scope, pending_angle, logs)
                else:
                    pending_angle.close()
                    activation_event(logs, "angle.withdrawn")
                pending_angle = None
                continue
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
                acknowledge_boot(control, user, logs, boot_notice)
                continue
            seq, *inodes = struct.unpack("<4Q", frame)
            visual = VISUAL_FILES.get(digest)
            # Zygote's storage tag: 2 plus the fixture's row in signed.lock.
            app = inodes[1:] == [0, 2 + list(VISUAL_FILES).index(digest) if visual else 0]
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
                        or (app and (setup or not (
                            core.permits(digest) if visual and core and storage is not None
                            else completed and not visual)))
                        or (app and mode != "direct" and
                            (not launched.done() or launched.result().poll() is not None))
                        or app_started.done() or not 0 < seq < 2**63
                        or not stat.S_ISDIR(directory.lstat().st_mode) or directory.resolve() != directory
                        or device.resolve() != device or not stat.S_ISDIR(device.lstat().st_mode)
                        or inode_identity(device) != identity
                        or inodes[0] != directory.lstat().st_ino
                        or inode_identity(directory) != identity
                        or (installd_owner.poll() is not None if installd_owner is not None
                            else activity_uid((logs / "installd.stderr").read_text(), 3, package) != str(uid))):
                    control.sendall(struct.pack("<i", -1))
                    continue
                apk, = (user / "data/app").glob(f"~~*/{package}-*/base.apk")
                if (not stat.S_ISREG(apk.lstat().st_mode) or apk.lstat().st_nlink != 1
                        or apk.resolve() != apk or hashlib.sha256(apk.read_bytes()).hexdigest() != (HOME_HASH if own else digest)
                        or inode_identity(apk)
                        != b"1000 1000 644 u:object_r:apk_data_file:s0"):
                    raise RuntimeError("invalid installed Activity Probe")
                if own:
                    used = True
                if app and storage is not None:
                    if not consume_storage(storage):
                        control.sendall(struct.pack("<i", -1))
                        continue
                    if core:
                        channel = core.channel if visual else core
                        with nullcontext() if visual else channel:
                            record = (user / "identity").read_bytes()
                            if len(record) != 16:
                                raise RuntimeError("invalid environment identity")
                            channel.settimeout(5)
                            if visual:
                                record = core.proof(seq, inodes[2], apk.lstat().st_ino,
                                                    inodes[0], device.lstat().st_ino) + record
                            channel.sendall(record)
                            if (channel.recv(1) != bytes([1])
                                    or (installd_owner is not None and installd_owner.poll() is not None)):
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
                        or any(inode_identity(d)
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
            if not LAB:
                if not (app and monitoring and visual and core and not sandbox_launch):
                    raise RuntimeError("unexpected hosted visual worker")
                core.channel.sendall(core.generation + b"J")
                if core.channel.recv(1) != b"+":
                    raise RuntimeError("visual projection refused")
                if select.select([storage], [], [], 0)[0]:
                    raise RuntimeError("CE retired while preparing application")
                gpu, client = [running.enter_context(end) for end in socket.socketpair()]
                angle_scope = running.enter_context(ExitStack())
                pending_angle = gpu
                activation_event(logs, "angle.pending")
                name = "activity-probe"
                endpoint = app_peer
                for grant in (endpoint, client):
                    if socket.send_fds(core.channel, [b"\x01"], [grant.fileno()]) != 1:
                        raise RuntimeError("incomplete visual grant")
                controller = running.enter_context(socket.socket(fileno=broker_descriptor(core.channel)))
                controller.settimeout(5)
                child = running.enter_context(hosted_worker(controller, logs, name))
                if core.selector[0] >= 9:
                    controller.sendall(b"R")
                    child.stdin = running.enter_context(os.fdopen(broker_descriptor(controller), "wb", buffering=0))
            else:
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
                    gpu, client = [running.enter_context(end) for end in socket.socketpair()]
                    # Install the provider scope *before* the app, even when its
                    # contents are acquired later. EOF must precede provider wait.
                    angle_scope = running.enter_context(ExitStack())
                    if not LAB and app and visual and monitoring:
                        pending_angle = gpu
                        activation_event(logs, "angle.pending")
                    else:
                        acquire_angle(angle_scope, gpu, logs, own)
                    running.callback(client.close)
                    handles.append(client.fileno())
                    env["AETHER_TEST_EGL_FD"] = str(client.fileno())
                    env.update(AETHER_TEST_PROBE_DEVICE_DATA=str(device),
                               AETHER_TEST_PROBE_DATA=str(directory), AETHER_TEST_PROBE_SEQUENCE=str(seq),
                               AETHER_TEST_INSTALLED_PATH="/" + str(apk.relative_to(user)))
                    if own:
                        env["AETHER_TEST_HOME_SEQUENCE"] = env.pop("AETHER_TEST_PROBE_SEQUENCE")
                        env["AETHER_TEST_INSTALLED_HASH"] = HOME_HASH
                        del env["AETHER_TEST_PROBE_DATA"]
                    elif visual:
                        env["AETHER_TEST_INSTALLED_HASH"] = digest
                    else:
                        # verify_activity checked the historical fixture payload
                        # and certificate; it has no admitted visual catalog row.
                        env["AETHER_TEST_ACTIVITY_PROBE_INSTALLED_HASH"] = digest
                        if LAB and os.getenv("AETHER_TEST_OWN_JNI_INVENTORY") == "1":
                            pins = dict((name, sha) for sha, name in map(str.split,
                                        (ROOT / "tests/fixtures/activity-probe-denials/sha256.lock").read_text().splitlines()))
                            if digest != pins["signed"]:
                                raise RuntimeError("JNI inventory requires the own denial APK")
                            env["AETHER_TEST_OWN_JNI_INVENTORY"] = "1"
                else:
                    env["AETHER_TEST_SYSTEM_UI_SEQUENCE"] = str(seq)
                env.update(role_env)
                command = [driver, "linux-launch", "dex-high-heap", "--no-trace",
                           "framework", str(framework), "activity-thread"]
                name = "activity-probe" if app else "home-probe" if own else "android-ui"
                if app and monitoring and select.select([storage], [], [], 0)[0]:
                    raise RuntimeError("CE retired while preparing application")
                if (app and visual == "counter.apk" and not LAB
                        and os.getenv("AETHER_TEST_COUNTER_CLICKS") == "1"
                        and os.getenv("AETHER_TEST_COUNTER_TEXT") == "1"):
                    env["AETHER_TEST_COUNTER_TEXT"] = "1"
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


HOSTED_SERVICES = {
    "health": (b"H", "health", ()),
    "netd": (b"N", "netd", ("--dnsresolver",)),
    "audio": (b"A", "audioserver", ("--parameters",)),
    "graphics-allocator": (b"G", "graphics-allocator", ()),
}


class HostedWorker:
    """Only the Core owns and reaps the child. PID is for observation."""
    def __init__(self, control):
        self.control = control
        self.lock = Lock()
        self.pid = self.number()
        if self.pid <= 0:
            raise RuntimeError("invalid Binder PID")
        self.returncode = None

    def number(self):
        data = bytearray()
        while len(data) < 4:
            chunk = self.control.recv(4 - len(data))
            if not chunk:
                raise RuntimeError("incomplete Binder reply")
            data.extend(chunk)
        return int.from_bytes(data, "little", signed=True)

    def query(self, op, timeout):
        with self.lock:
            return self._query(op, timeout)

    def _query(self, op, timeout):
        if self.returncode is None:
            self.control.settimeout(timeout)
            self.control.sendall(op)
            result = self.number()
            if result != 2147483647:
                self.returncode = result
            elif op != b"P":
                raise RuntimeError("unfinished Binder wait")
        return self.returncode

    def poll(self):
        return self.query(b"P", 5)

    def verify_settings(self, logs):
        self.control.settimeout(5)
        self.control.sendall(b"U")
        with self.control.makefile("rb") as reply:
            size = reply.read(2)
            if len(size) != 2:
                raise RuntimeError("missing settings verification")
            length = int.from_bytes(size, "little")
            changes = reply.read(length)
            if len(changes) != length:
                raise RuntimeError("incomplete settings verification")
        for event in changes.decode("ascii").splitlines():
            activation_event(logs, event)

    def terminate(self):
        self.query(b"T", 13)

    def signal_step(self, action):
        # S waits in the Core for the framework's own shutdown (AET-157).
        self.control.settimeout(95 if action == b"V" else 35 if action == b"S" else 5)
        self.control.sendall(action)
        if self.control.recv(1) != b"+":
            raise RuntimeError("worker refused signal")

    def wait(self, timeout):
        if self.returncode is not None:
            return self.returncode
        if timeout == 60:
            return self.query(b"W", 61)
        if timeout != 12:
            raise ValueError("invalid Binder deadline")
        return self.query(b"W", timeout + 1)


def activate_owned(stack, logs, name, channel, marker, extra=None):
    # The endpoint is a private one-shot controller for this role, not a
    # Binder client. The Core supplies the program, identity and storage.
    channel.settimeout(5)
    channel.sendall(marker)
    if extra is not None:
        if channel.recv(1) != b"+" or socket.send_fds(channel, [b"\x01"], [extra.fileno()]) != 1:
            raise RuntimeError("incomplete service grant")
    return stack.enter_context(hosted_worker(channel, logs, name))


def broker_descriptor(control):
    marker, fds, flags, _ = socket.recv_fds(control, 1, 1)
    try:
        if marker != b"\x01" or len(fds) != 1 or flags & (socket.MSG_TRUNC | socket.MSG_CTRUNC):
            raise RuntimeError("missing Binder descriptor")
        os.set_inheritable(fds[0], False)
        return fds.pop()
    finally:
        for fd in fds:
            os.close(fd)


@contextmanager
def hosted_worker(control, logs, name):
    child = HostedWorker(control)
    try:
        if name != "managed":
            activation_event(logs, f"worker.{name}.started", child)
        yield child
    except BaseException:
        # The Core owns every live guard. Disconnecting triggers their cleanup
        # without replacing the first failure with a secondary broken pipe.
        control.close()
        raise
    else:
        try:
            activation_event(logs, f"worker.{name}.before_cleanup", child)
        finally:
            forced = child.poll() is None
            if forced:
                child.query(b"K", 4)
        outcome = "kill_requested" if forced else "already_exited"
        activation_event(logs, f"worker.{name}.{outcome}.reaped", child)


def hosted_domain(roles, logs, stack, control, properties, address, artd, activity, signal, preview, input_peer):
    control.settimeout(5)
    _, grants, store = properties
    expected = f"{int(input_peer is not None)}|{','.join(roles)}|{','.join(role for _, role in grants)}\n".encode()
    with control.makefile("rb", buffering=0) as reader:
        if store is not None or reader.readline(1024) != expected:
            raise RuntimeError("unexpected hosted Binder roles")
    if (artd is not None or address is not None or len(grants) != 4
            or grants[0] != (None, "system_server") or grants[-1] != (None, "servicemanager")):
        raise RuntimeError("unexpected manager grants")
    for endpoint in (preview, input_peer, activity, signal, *(peer for peer, _ in grants[1:-1])):
        if endpoint is not None and socket.send_fds(control, [b"\x01"], [endpoint.fileno()]) != 1:
            raise RuntimeError("incomplete Binder grant")
    clients = [stack.enter_context(socket.socket(fileno=broker_descriptor(control))) for _ in roles]
    broker = stack.enter_context(hosted_worker(control, logs, "authority"))
    for endpoint in (preview, input_peer):
        if endpoint is not None:
            endpoint.close()
    return broker, clients, None


def domain(driver, roles, logs, stack, manager_notify=False, readiness=None, properties=None,
           display_owner=None, display_control=None, artd_control=None, activity_channel=None, direct=False, preview=None, input_peer=None, package_signal=None, install_no_metrics=False):
    if LAB:
        policy, _ = stack.enter_context(LOCAL["authority"]())
    else:
        if install_no_metrics and activity_channel is None and not direct and preview is None:
            phase = b"I"
        elif (not install_no_metrics and activity_channel is not None and direct
              and package_signal is not None):
            phase = b"P" if preview is None else b"V"
        else:
            raise RuntimeError("unknown hosted Binder profile")
        if (not manager_notify or not properties or not readiness or artd_control is not None
                or display_owner != 1 or display_control is not None
                or (preview is None and input_peer is not None)
                or (install_no_metrics and package_signal is not None)):
            raise RuntimeError("invalid hosted Binder topology")
        control = stack.enter_context(ACQUIRE_BROKER(phase))
        return hosted_domain(roles, logs, stack, control, properties, readiness[0], artd_control,
                             activity_channel, package_signal, preview, input_peer)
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
    if install_no_metrics:
        if (activity_channel is not None or direct or preview is not None or not properties
                or not readiness or artd_control is None):
            raise RuntimeError("invalid installation property profile")
        if LAB:
            target = "u:r:system_server:s0 u:object_r:default_prop:s0 file"
            LOCAL["expect"](policy, f"{target} write", 0)
            for perm in ("read", "open", "getattr", "map"):
                LOCAL["expect"](policy, f"{target} {perm}", 1)
        args.append("--install-no-metrics")
    if activity_channel:
        provision = direct and package_signal is not None and preview is None and not LAB
        if LAB:
            status = "u:r:system_server:s0 u:object_r:init_service_status_private_prop:s0 file"
            LOCAL["expect"](policy, f"{status} write", 0)
            for perm in ("read", "open", "getattr", "map"):
                LOCAL["expect"](policy, f"{status} {perm}", 1)
                LOCAL["expect"](policy, f"u:r:system_server:s0 u:object_r:default_prop:s0 file {perm}", 1)
                for domain in ("system_server", "system_app"):
                    LOCAL["expect"](policy, f"u:r:{domain}:s0 u:object_r:config_prop:s0 file {perm}", 1)
        no_metrics = (direct or HOME_PROFILE) and os.getenv("AETHER_TEST_NO_MEDIA_METRICS") == "1"
        flag = "--direct-activity" if direct else "--system-user-home"
        if provision:
            flag = "--direct-provision"
        elif direct and preview is not None and not LAB:
            flag = "--direct-visual"
        args.extend((flag + ("-no-metrics" if no_metrics else ""), str(activity_channel.fileno())))
        extra.append(activity_channel.fileno())
        if flag in ("--direct-visual", "--direct-provision"):
            args.append(str(package_signal.fileno()))
            extra.append(package_signal.fileno())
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




APEX_ROLES = ("apexd", "shell", "system_server", "system_server")
ART_APEX = ("com.android.art", "352090000", "/system/apex/com.android.art.apex")


ROLE_APEX = ("com.android.permission", "com.android.extservices", "com.android.adservices")
TETHERING = "com.android.tethering"
# Bind extracted metadata (including labels and statfs) to the verified M05 projection.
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
    # The NsdService thread writes the refusal, before or after the main thread closes the section.
    refusal = transcript.find("SocketNetlinkMonitor] ERROR Failed to create rtnetlink socket: "
                              "socket failed: EAFNOSUPPORT", start)
    if refusal < 0 or transcript.find("SocketNetlinkMonitor.startMonitoring", refusal) < 0:
        raise RuntimeError("missing NSD address monitor refusal")
    print("ConnectivityServiceInitializer registered services. Network feature gate is separate.")
    for line in section.splitlines():
        if "nativeBpfFdGet failed" in line or "Unable to create DscpPolicyTracker" in line:
            print("unavailable network feature:", line)


def stage_role_apex(logs, snapshot, projections, framework=None):
    """Project the verified role APEX into the private session snapshot.

    projection.py rechecks the pins and every byte of each projection. The
    payload replaces whatever the base image had under /apex/<module>: one
    module never mixes the reference image with the AOSP build. Every node
    keeps the owner and mode the payload records."""
    projection = lab_script(str(ROOT / "tests/fixtures/aosp-profile/apex-tools/projection.py"))
    pins = projection["load_pins"]()
    records = []
    for directory in projections:
        directory = Path(directory).resolve()
        record = json.loads((directory / "record.json").read_text())
        # Validate the complete ordered module set before deriving any target.
        projection["check_record_pins"](record, pins)
        records.append((directory, record))
    modules = tuple(record["module"] for _, record in records)
    if modules not in (ROLE_APEX, (*ROLE_APEX, TETHERING)):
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
    listing, verified = [], []
    for directory, record in records:
        module = record["module"]
        guest_root = f"/apex/{module}"
        target = snapshot / guest_root[1:]
        if target.exists():
            # The base snapshot is a private clone: the projection replaces the module root.
            shutil.rmtree(target)
        source = directory / "tree"
        if source.is_symlink() or not source.is_dir():
            raise RuntimeError("invalid APEX source tree")
        ARTIFACTS["clone"](source, target)
        try:
            entries = projection["verify_existing"](directory, record, pins, tree=target)
        except projection["Refused"] as error:
            raise RuntimeError(f"role APEX projection refused: {error}") from None
        if module == TETHERING:
            # LAB and the Rust worker consume the same pinned projection.
            lock = ROOT / "src/core/app/activity/role_apex.lock"
            pin, = [row.split() for row in lock.read_text().splitlines() if row.startswith(TETHERING + " ")]
            _, root, record_digest, entries_digest, container_digest, _ = pin
            metadata = (directory / "record.json").read_bytes()
            if (directory.name != root or record["hashtree_root"] != root
                    or record["container_sha256"] != container_digest or json.loads(metadata) != record
                    or hashlib.sha256(metadata).hexdigest() != record_digest
                    or hashlib.sha256(entries).hexdigest() != entries_digest):
                raise RuntimeError("tethering projection changed")
        verified.append((target, record))
        for line in entries.decode().splitlines():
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
    if framework:
        projection["check_verified_classpaths"](framework / "classpaths.txt", verified)
    # Re-check revocation and metadata after staging, before publication.
    current = projection["load_pins"]()
    for directory, record in records:
        projection["check_record_pins"](record, current)
        if json.loads((directory / "record.json").read_text()) != record:
            raise RuntimeError("APEX identity changed during staging")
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


if LAB:
    FUSED = lab_script(str(ROOT / "tests/fixtures/aosp-profile/fused_location.py"))
    MODULE = lab_script(str(ROOT / "tests/fixtures/aosp-profile/module_metadata.py"))
else:
    FUSED = {"PACKAGE": "com.android.location.fused", "DEST": "system/priv-app/FusedLocation/FusedLocation.apk"}
    MODULE = {"PACKAGE": "com.android.modulemetadata", "DEST": "product/app/ModuleMetadata/ModuleMetadata.apk"}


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
    # AET-170: use the very same pinned platform and ART XMLs as the Core.
    # The historical LAB did not publish them, so CompatConfig enabled
    # changes that the reference product disables.
    art_compat = {}
    compat_lock = ROOT / "src/core/app/activity/compat_config.lock"
    for row in compat_lock.read_text().splitlines():
        relative, digest = row.split()
        if (not re.fullmatch(r"(?:system/etc|apex/com\.android\.art/etc)/compatconfig/[\w.-]+\.xml", relative, re.ASCII)
                or not re.fullmatch(r"[a-f0-9]{64}", digest)
                or relative in staged or relative in packages or relative in art_compat):
            raise RuntimeError("invalid pinned compatibility configuration")
        (art_compat if relative.startswith("apex/") else staged)[relative] = digest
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
    if art_compat:
        [art_fs] = [row.split()[2] for row in manifest if row.startswith("fs /apex/com.android.art/lib64/libart.so ")]
        art_etc = "/apex/com.android.art/etc"
        if any(row.split()[1].startswith(art_etc) for row in manifest if len(row.split()) > 1):
            raise RuntimeError("ART compatibility configuration already published")
        for directory in (art_etc, art_etc + "/compatconfig"):
            lines += [f"dir {directory} 0 2000 0755", f"fs {directory} {art_fs}"]
        for relative, digest in art_compat.items():
            ARTIFACTS["Store"]().materialize(digest, snapshot / relative)
            lines += [f"file /{relative} {digest} 1000 1000 0644", f"fs /{relative} {art_fs}"]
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


def stage_apex_inventory(logs, snapshot, archive, role_apex=(), framework=None):
    rows, env = [ART_APEX], {}
    if role_apex:
        roles, role_list = stage_role_apex(logs, snapshot, role_apex, framework)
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
    if LAB:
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
    else:
        service = activate_owned(stack, logs, "keystore", peer, b"S")
    await_line(service, logs / "keystore.stdout", "keystore: registered")

    def shutdown():
        activation_event(logs, "keystore.before_stop", service)
        service.terminate()
        check_status(service, -15, "keystore at shutdown")
    return shutdown


def owners(roles):
    # Only the first endpoint owns the service. The rest exercise denials,
    # lookups and post-mortem probes in the differential runner.
    return roles if LAB else roles[:1]


GATEKEEPER_ROLES = ("gatekeeperd", "shell", "system_server", "system_server")


def start_gatekeeper(driver, logs, stack, peers, volume):
    peer, *checks = peers
    if LAB:
        shell, system, revoked = checks

    def observe(channel, role, name, expected):
        fd = channel.fileno()
        child = stack.enter_context(process([driver, "gatekeeperd", str(fd), role, "observe"],
                                            [fd], logs, name))
        channel.close()
        check_status(child, 0, name)
        if (logs / (name + ".stdout")).read_text().strip() != expected:
            raise RuntimeError("unexpected GateKeeper visibility: " + name)

    if LAB:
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
    else:
        service = activate_owned(stack, logs, "gatekeeper", peer, b"D")
    await_line(service, logs / "gatekeeper.stdout", "gatekeeper: registered")
    if LAB:
        observe(shell, "shell", "gatekeeper-shell", "not found")
        observe(system, "system_server", "gatekeeper-active", "found")

    def shutdown():
        activation_event(logs, "gatekeeper.before_stop", service)
        service.terminate()
        check_status(service, -15, "gatekeeper at shutdown")
        if LAB:
            observe(revoked, "system_server", "gatekeeper-revoked", "not found")
        if "gatekeeper: rejected" in (logs / "gatekeeper.stderr").read_text():
            raise RuntimeError("incomplete GateKeeper operation")
    return shutdown


AUDIO_ROLES = ("audioserver", "shell", "shell", "system_server")


def default_audio_volume(data):
    """Select a pinned oracle from the pre-boot input, never the observed count."""
    settings = lab_script(str(HERE / "secure-settings.py"))["records"](data, secure=False)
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
    owner, *checks = peers
    if LAB:
        intruder, observer, revoked = checks

    def launch(channel, name, *args):
        fd = channel.fileno()
        child = stack.enter_context(process([driver, "audioserver", str(fd), *args], [fd], logs, name))
        channel.close()
        return child

    if LAB:
        check_status(launch(intruder, "audio-intruder"), 1, "audio policy registration by shell")
        if "permission denied" not in (logs / "audio-intruder.stderr").read_text():
            raise RuntimeError("expected denial of audio policy registration")
    service = launch(owner, "audio", *(["--parameters"] if parameters else []))
    await_line(service, logs / "audio.stdout", "audio: registered")
    activation_event(logs, "audio.registered", service)
    if LAB:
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
        if parameters and installing and LAB:
            check_no_output(history, (logs / "managed.stderr").read_text(errors="replace"),
                            defaults_only=not launching_activity or defaults_only,
                            volume_transition=bool(visual_settings and defaults_only
                                                   and not default_audio_volume(visual_settings.read_bytes())))
        elif rejected:
            # DEVICE_NONE is a real denial. Bind each rejection to its own
            # immediately preceding no-output request, without replaying the AVD.
            lines = history.splitlines()
            for index, line in enumerate(lines):
                if "audio: rejected" not in line:
                    continue
                match = re.fullmatch(r"audio: no output code=(19|21) stream=\d+ index=\d+", lines[index-1]) if index else None
                if (LAB or not parameters or not installing or not match or
                        line != f"audio: rejected node=1 code={match[1]} exception=-3"):
                    raise RuntimeError(f"unexpected audio rejection: {line}")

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
        if LAB:
            check_status(launch(revoked, "audio-revoked", "system_server"), 0, "audio revocation")
            if (logs / "audio-revoked.stdout").read_bytes() or (logs / "audio-revoked.stderr").read_bytes():
                raise RuntimeError("audio policy survived shutdown")

    return shutdown


NETD_ROLES = ("netd", "shell", "shell", "system_server", "system_server")


def start_netd(driver, logs, stack, peers, dnsresolver):
    owner, *observers = peers
    if LAB:
        intruder = observers.pop(0)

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

    if LAB:
        check_status(launch(intruder, "netd-intruder"), 1, "netd registered by shell")
        if "netd: permission denied" not in (logs / "netd-intruder.stderr").read_text():
            raise RuntimeError("expected Service Manager to refuse netd registration")
    service = launch(owner, "netd", *(["--dnsresolver"] if dnsresolver else []))
    await_line(service, logs / "netd.stdout", "netd: registered")
    if LAB:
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
    owner, *observers = peers
    if LAB:
        intruder = observers.pop(0)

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

    if LAB:
        check_status(launch(intruder, "vold-intruder", inventory), 1, "vold registered by shell")
        if "vold: permission denied" not in (logs / "vold-intruder.stderr").read_text():
            raise RuntimeError("expected Service Manager to refuse vold registration")
    if LAB:
        service = launch(owner, "vold", inventory)
    else:
        if media is not None or bool(admission) != (inventory == ["verified-ce"]):
            raise RuntimeError("invalid hosted storage admission")
        service = activate_owned(stack, logs, "vold", owner, b"V", admission)
        print("vold inventory: slot=absent metadata=absent trim-targets=0 CE-policies=0")
    await_line(service, logs / "vold.stdout", "vold: registered")
    if LAB:
        observe("hidden", "shell", 62, "None")
        observe("supports", "system_server", 62, "Some([0, 0, 0, 0, 0, 0, 0, 0])")
        observe("monitor", "system_server", 3, "Some([0, 0, 0, 0])")
    return service, observe


INSTALLD_ROLES = ("installd", "shell", "shell", "system_server", "system_server")


def package_cache_decision(channel, logs):
    decision = channel.recv(2, socket.MSG_WAITALL)
    if len(decision) != 2 or decision[0] > 4 or decision[1] > 2:
        raise RuntimeError("invalid Core package cache decision")
    preserved, status = decision
    activation_event(logs, f"platform.framework.cache.{status}")
    if preserved:
        activation_event(logs, f"platform.directories.preserved.{preserved}")
    return status == 2


def start_installd(driver, logs, stack, peers, volume=None, reopen=False, visual_request=None, provision=False):
    if hashlib.sha256(SEAPP_CONTEXTS.read_bytes()).hexdigest() != SEAPP_CONTEXTS_DIGEST:
        raise RuntimeError("seapp_contexts differs from the reference image")
    owner, *observers = peers
    if LAB:
        intruder = observers.pop(0)

    def launch(channel, name):
        storage = volume if name == "installd" else None
        if storage is None:
            storage = logs / f"{name}-data"
            storage.mkdir(mode=0o700)
        fd = channel.fileno()
        args = [driver, "installd", str(fd), str(storage), str(SEAPP_CONTEXTS)]
        if volume and reopen and name == "installd":
            args.append("--reopen")
        descriptors = [fd]
        worker = stack.enter_context(process(args, descriptors, logs, name))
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

    if LAB:
        check_status(launch(intruder, "installd-intruder"), 1, "installd registered by another role")
        if "installd: permission denied" not in (logs / "installd-intruder.stderr").read_text():
            raise RuntimeError("the Service Manager did not refuse the intruder")
    unchanged = False
    if LAB:
        service = launch(owner, "installd")
    elif provision:
        if not reopen or visual_request is not None:
            raise RuntimeError("invalid setup volume")
        owner.settimeout(5)
        owner.sendall(b"I")
        unchanged = package_cache_decision(owner, logs)
        service = stack.enter_context(hosted_worker(owner, logs, "installd"))
    else:
        service = activate_owned(stack, logs, "installd", owner, b"I")
    if visual_request is not None:
        visual_request.register_installd(service)
    else:
        await_line(service, logs / "installd.stdout", "installd: registered")
    if LAB:
        observe("hidden", "shell", "not found")
        observe("active", "system_server", "status 0")
    return service, observe, unchanged


# The service, an intruder that runs the same program, and three observers.
HEALTH_INFO = 12
HEALTH_ROLES = ("hal_health_default", "installd", "installd", "system_server", "system_server")


def start_health(driver, logs, stack, peers):
    """Run the battery HAL of the session, and give what observes it."""
    owner, *observers = peers
    if LAB:
        intruder = observers.pop(0)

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

    if LAB:
        check_status(launch(intruder, "health-intruder"), 1, "battery HAL registered by another role")
        if "health: permission denied" not in (logs / "health-intruder.stderr").read_text():
            raise RuntimeError("the Service Manager did not refuse the intruder")
    service = launch(owner, "health")
    await_line(service, logs / "health.stdout", "health: registered")
    if LAB:
        if observe("hidden", "installd", [HEALTH_INFO]) != {HEALTH_INFO: "not found"}:
            raise RuntimeError("the battery HAL was shown to a role that cannot find it")
    return service, observe


def start_lmkd(driver, logs, stack, channel, areas="-", properties=None, script=None, budget=(), name="lmkd"):
    """Run the lmkd of the session until its channel closes."""
    if LAB:
        granted = [end.fileno() for end in (channel, properties, script) if end]
        number = lambda end: str(end.fileno()) if end else "-"
        worker = stack.enter_context(process(
            [driver, "lmkd", number(channel), str(areas), number(properties), number(script),
             *map(str, budget)], granted, logs, name))
        for end in (channel, properties, script):
            if end:
                end.close()
    else:
        if script or budget or properties is None or name != "lmkd":
            raise RuntimeError("invalid hosted lmkd request")
        worker = activate_owned(stack, logs, name, channel, b"L", properties)
        properties.close()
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


def drain_packages(server, logs):
    if LAB:
        server.stdin.write(b"P")
        server.stdin.flush()
    else:
        server.signal_step(b"Q")
    await_line(server, logs / "managed.stdout", "headless: package queue drained", 10, suffix=True)
    if server.poll() is not None:
        raise RuntimeError("lost package manager at withdrawal")
    activation_event(logs, "package.drained")


SHUTDOWN_DEADLINE = 30


def verify_drained(system):
    """An interrupted JournaledFile or AtomicFile write leaves its .tmp or .new."""
    found = []
    for directory, subdirectories, files in os.walk(system):
        if len(Path(directory).relative_to(system).parts) >= 3:
            subdirectories.clear()
        found += [Path(directory, name) for name in files if name.endswith((".tmp", ".new"))]
    if found:
        raise RuntimeError(f"drenagem incompleta: {len(found)} escrita(s) interrompida(s), "
                           f"primeira {found[0].relative_to(system)}")



def power_notice(area):
    data = area.read_bytes() if area.exists() else b""
    try:
        return property_value(data, b"sys.powerctl") if b"sys.powerctl\0" in data else b""
    except AssertionError:
        return b""  # being written


def request_shutdown(server, logs, interrupt=False):
    """Gate OUT of the session (AET-157). The original PowerManagerService
    runs ShutdownThread to its last write, sys.powerctl. Neither that value
    nor the return of shutdown proves the drain: it is checked separately.
    The Rust owner does both for its SystemServer; the LAB process here."""
    activation_event(logs, "session.shutdown.requested", server)
    if isinstance(server, HostedWorker):
        if interrupt:
            raise RuntimeError("shutdown interruption outside own LAB")
        server.signal_step(b"S")
    else:
        area = logs / "session/dev/__properties__/u:object_r:powerctl_prop:s0"
        initial_power = area.read_bytes() if interrupt else None
        if interrupt and b"sys.powerctl\0" in initial_power:
            raise RuntimeError("power command already present before interruption")
        server.stdin.write(b"S")
        server.stdin.flush()
        await_line(server, logs / "managed.stdout", "headless: shutdown requested", 10, suffix=True)
        if interrupt:
            await_line(server, logs / "managed.stderr", "Writing app ops before shutdown...", 10)
            if server.poll() is not None or power_notice(area):
                raise RuntimeError("shutdown interruption reached too late")
            activation_event(logs, "control.shutdown.interrupt.requested", server)
            server.kill()
            check_status(server, -9, "owned SystemServer shutdown interruption")
            # After the process ends there can be no pending publication from it.
            if area.read_bytes() != initial_power:
                raise RuntimeError("power area changed during interruption")
            activation_event(logs, "control.shutdown.interrupted", server)
            return
        deadline = time.monotonic() + SHUTDOWN_DEADLINE
        while True:
            if server.poll() is not None:
                raise RuntimeError("SystemServer exited before sys.powerctl")
            if power_notice(area):
                break
            if time.monotonic() > deadline:
                raise RuntimeError("drenagem expirada")
            time.sleep(0.02)
        verify_drained(logs / "session/data/system")
    activation_event(logs, "session.drain.completed", server)


def foreground_entry(user_store, records):
    """When user 0 last entered the foreground, as its sealed record says."""
    record = records.get(USER_ZERO)
    if not record:
        return 0
    data = (user_store / "objects" / ("b-" + record[0])).read_bytes()
    name = b"lastEnteredForeground"
    at = data.find(name) + len(name)
    if at < len(name) or len(data) < at + 8:
        raise RuntimeError("user record without a foreground entry")
    return struct.unpack_from(">Q", data, at)[0]


def await_user_commit(user_store, previous, logs, timeout=5, *, packages=False, entered=None):
    # UserManagerService.onUserLoggedIn schedules a deferred write. Observe
    # the directory, because each commit atomically replaces anchor/head.
    # Register before reading to cover publication during observer setup.
    # An installation has no boot notice: it compares the foreground entry
    # read before the start (`entered`), which the same write renews.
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
                    and (entered is None or foreground_entry(user_store, records) != entered)
                    and (not packages or package_commit_complete(records))):
                activation_event(logs, "user.login.committed" if entered is None else "user.foreground.committed")
                return
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not queue.control(None, 1, remaining):
                # Distinguish a writer failure from delayed publication. Never
                # expose record contents or accept an unfinished replacement.
                if packages and not package_commit_complete(records):
                    diagnostic = logs / "managed.stderr"
                    if diagnostic.is_file() and 'Exception in thread "PackageManager"' in diagnostic.read_text(errors="replace"):
                        raise RuntimeError("PackageManager writer failed with incomplete protected records")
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
                 rf'flags: {flags}, app: (\d+), .*?target_sdk: \d+ .*?status: Ok\(\(\)\)', service)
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
        # The image's packages target 35. Before the compat config was
        # published (AET-170), SELINUX_LATEST_CHANGES made every seinfo 10000.
        expected[package] = (f"/data/{parent}/0/{package}", f"{seinfo}:targetSdkVersion=35:partition=system")
    if system_providers:
        for package in PROVIDER_PACKAGES:
            expected[package] = (f"/data/user_de/0/{package}", "platform:privapp:targetSdkVersion=35:partition=system")
    if tethering:
        expected["com.android.connectivity.resources"] = (
            "/data/user_de/0/com.android.connectivity.resources", "default:privapp:targetSdkVersion=35:partition=system")
    if module_metadata:
        expected[MODULE["PACKAGE"]] = ("/data/user/0/" + MODULE["PACKAGE"],
                                       "default:targetSdkVersion=35:partition=product")
    if fused_location:
        expected[FUSED["PACKAGE"]] = ("/data/user_de/0/" + FUSED["PACKAGE"],
                                      "platform:privapp:targetSdkVersion=35:partition=system")
    probe = installed_package(activity)
    reopened_probe = bool(activity and (len(activity) == 3 or HOME_PROFILE))
    if activity:
        target = VISUAL_ROWS[activity[1]][6] if activity[1] in VISUAL_ROWS else "35"
        expected[probe] = ("/data/user/0/" + probe, f"default:targetSdkVersion={target}")
        apps[probe] = activity_uid(service, 3 if reopened_probe else 1, probe)
    if HOME_PROFILE:
        expected[HOME] = ("/data/user/0/" + HOME, "default:targetSdkVersion=35")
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
        version = VISUAL_ROWS[activity[1]][4] if activity and package == probe and activity[1] in VISUAL_ROWS else "1"
        if activity and package in (probe, HOME) and extra != ["none", "0", version, "1", "@null"]:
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
        if activity and probe in expected and probe in found and not installing:
            # The admitted app may create its own entries (getFilesDir and the
            # like). They must carry its uid and level, never another one.
            app = int(probe_uid)
            label = f"u:object_r:app_data_file:s0:c{(app - 10000) % 256},c{256 + (app - 10000) // 256},c512,c768"
            for name in found[probe] - expected[probe]:
                owner = inode_identity(data / parent / probe / name).split(b" ")
                if owner[0] != str(app).encode() or owner[-1] != label.encode():
                    raise RuntimeError(f"{parent}/{probe}/{name}: not created by the app")
            found[probe] &= expected[probe]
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
            if inode_identity(data / path) != identity.encode():
                raise RuntimeError(f"{path}: unexpected Android inode identity")
    print(f"installd prepared the app data of {len(packages)} packages for PackageManager, "
          "with the owners, modes and labels of the reference Android")


def start_apex_provider(driver, logs, env, stack, provider):
    if LAB:
        service = launch_apex_worker(driver, logs, env, stack, provider, "apex-service", "apexd", "-", "provider")
    else:
        service = activate_owned(stack, logs, "provider", provider, b"E")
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
ADMITTED = ROOT / "src/subsystems/android/admitted-apps.lock"


def admitted_rows():
    """The Core's admission registry (admission.rs), in the same order: the
    signed SDK fixtures, then the reviewed third-party rows. Each row is
    digest, file, signer, package, versionCode, launcher and targetSdkVersion;
    the fixtures have no seventh column and target the platform, 35."""
    pins = [row.split(" ") for row in (VISUAL_ROOT / "verified.lock").read_text().splitlines()]
    rows = {}
    for digest, file in map(str.split, (VISUAL_ROOT / "signed.lock").read_text().splitlines()):
        row, = [pin for pin in pins if pin[:2] == [digest, file]]
        rows[digest] = row + ["35"]
    for line in ADMITTED.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        row = line.split(" ")
        if (len(row) != 7 or row[0] in rows or row[3].startswith("dev.aether.")
                or not re.fullmatch(r"[1-9][0-9]{0,4}", row[6]) or int(row[6]) > 10000):
            raise RuntimeError("admitted-apps.lock row")
        rows[row[0]] = row
    return rows


VISUAL_ROWS = admitted_rows()
VISUAL_FILES = {digest: row[1] for digest, row in VISUAL_ROWS.items()}
# Only the SDK fixtures are rebuilt from source. A third-party row is pinned
# by digest and signer alone.
FIXTURE_FILES = dict(map(str.split, (VISUAL_ROOT / "signed.lock").read_text().splitlines()))


# One Core catalog record per adapter process. Outside LAB, preparation and
# launch take the package name from it. Installation and LAB keep deriving the
# fixture name. The fixture table remains a consistency oracle in read_catalog.
CORE_CATALOG = {}


def pin_catalog(digest, package):
    if CORE_CATALOG or LAB or digest not in VISUAL_FILES:
        raise RuntimeError("catalog record already pinned or not admitted")
    CORE_CATALOG.update(digest=digest, package=package)


def short_component(package, name):
    """ComponentName.flattenToShortString: a class inside the package keeps
    only the leading dot, as the installer client prints it."""
    if name.startswith(package + ".") and len(name) > len(package) + 1:
        return f"{package}/{name[len(package):]}"
    return f"{package}/{name}"


def installed_package(activity):
    if CORE_CATALOG:
        if not activity or activity[1] != CORE_CATALOG["digest"]:
            raise RuntimeError("package outside the pinned Core catalog record")
        return CORE_CATALOG["package"]
    row = VISUAL_ROWS.get(activity[1]) if activity else None
    return row[3] if row else "dev.aether.activityprobe"


def read_catalog(channel, digest):
    # A bounded record from the same private channel as the generation.
    # Never take a launch class or a certificate from CLI options.
    channel.settimeout(5)
    size = channel.recv(2, socket.MSG_WAITALL)
    if len(size) != 2 or not 1 <= int.from_bytes(size, "big") <= 512:
        raise ValueError("invalid catalog header")
    size = int.from_bytes(size, "big")
    data = channel.recv(size, socket.MSG_WAITALL)
    if len(data) != size:
        raise ValueError("short catalog record")
    code, signer, pkg, target = data.decode("ascii").split(" ")
    row = VISUAL_ROWS.get(digest)
    # Oracle only: the admission registry must agree before the record is pinned.
    if (code != digest or row is None or CORE_CATALOG
            or [signer, pkg, target] != [row[2], row[3], row[5]]
            or not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_$]*)+", target)):
        raise ValueError("catalog identity mismatch")
    return signer, target, pkg


def catalog_reader(args, core_visual):
    """Which source names the fixture: a Core record on stdin, the admission
    channel, or the independent LAB and Activity Probe verification."""
    visual = args.install_activity[1] in VISUAL_FILES
    if LAB or not visual:
        return "verify"
    hosted_install = (not args.launch_activity and not args.prepare_user and not args.reopen_users
                      and args.launch_mode == "hosted")
    if hosted_install or args.prepare_user:
        return "prepared"
    return "admission" if core_visual else "verify"


def prepared_catalog(channel, digest):
    record = read_catalog(channel, digest)
    if channel.recv(1):
        raise ValueError("unexpected setup grant")
    return record


def visual_identity(digest, component):
    """HeadlessServer's package and launcher frames (Java writeUTF). Outside
    LAB both come from the pinned Core record; LAB reads the same pin file."""
    package = installed_package((None, digest))
    if component is None and LAB:
        row = VISUAL_ROWS.get(digest)
        component = row[5] if row and row[3] == package else None
    if (component is None or not re.fullmatch(r"[A-Za-z][A-Za-z0-9_]*(\.[A-Za-z][A-Za-z0-9_]*)+", package)
            or not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_$]*)+", component)
            or max(len(package), len(component)) > 255):
        raise ValueError("visual identity outside the pinned record")
    return b"".join(len(name).to_bytes(2, "big") + name.encode("ascii") for name in (package, component))


def verify_activity(directory, digest):
    if digest in VISUAL_FILES and digest not in FIXTURE_FILES:
        return verify_admitted(directory / VISUAL_FILES[digest], digest)
    if digest in VISUAL_FILES:
        name = VISUAL_FILES[digest]
        original = name.removesuffix(".apk") + "-unsigned.apk"
        pins = {file: sha for sha, file in map(str.split, (VISUAL_ROOT / "sha256.lock").read_text().splitlines())}
        return verify_fixture(directory / name, digest, VISUAL_ROOT / "build" / original, pins[original],
                              {"META-INF/VISUAL-P.EC", "META-INF/VISUAL-P.SF"})
    apk = directory / "activity-probe.apk"
    if LAB:
        # AET-169: independent own historical SDK consumers. Keep exact,
        # separate unsigned, signed and signer pins for the LAB only.
        for name in ("activity-probe-appsearch", "activity-probe-services", "activity-probe-denials"):
            variant = ROOT / "tests/fixtures" / name
            pins = {key: value for value, key in
                    map(str.split, (variant / "sha256.lock").read_text().splitlines())}
            if digest == pins["signed"]:
                signer = verify_fixture(apk, digest, variant / "build/activity-probe-unsigned.apk",
                                        pins["unsigned"], {"META-INF/ACTIVITY.EC", "META-INF/ACTIVITY.SF"})
                if signer != pins["signer"]:
                    raise ValueError("unexpected historical fixture signer")
                return signer
    base = ROOT / "tests/fixtures/activity-probe/build/activity-probe-unsigned.apk"
    return verify_fixture(apk, digest, base,
                          "cb669a1bbbe7d8b9d90abe5591e6dc56d387cf95c09b7081e7c65fda44c871d3",
                          {"META-INF/ACTIVITY.EC", "META-INF/ACTIVITY.SF"})


def certificate(apk):
    sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
    output = subprocess.check_output([sdk / "build-tools/36.1.0/apksigner", "verify",
                                      "--min-sdk-version", "35", "--print-certs", apk], text=True)
    signer, = [row.split(": ")[-1] for row in output.splitlines()
               if row.startswith("Signer #") and " certificate SHA-256 digest: " in row]
    if len(signer) != 64 or any(c not in "0123456789abcdef" for c in signer):
        raise ValueError("invalid certificate digest")
    return signer


def verify_admitted(apk, digest):
    """A reviewed third-party row: the exact APK and its pinned signer."""
    if hashlib.sha256(apk.read_bytes()).hexdigest() != digest:
        raise ValueError("unexpected admitted APK")
    signer = certificate(apk)
    if signer != VISUAL_ROWS[digest][2]:
        raise ValueError("admitted APK signer differs")
    return signer


def verify_fixture(apk, digest, base, expected, signatures):
    if hashlib.sha256(apk.read_bytes()).hexdigest() != digest:
        raise ValueError("unexpected signed APK")
    if hashlib.sha256(base.read_bytes()).hexdigest() != expected:
        raise ValueError("unexpected Activity fixture")
    signer = certificate(apk)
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
    audit = not LAB and os.environ.get("AETHER_TEST_COUNTER_CLICKS") == "1"
    if audit:
        import threading
        gesture = 0
    pending = memoryview(pixels)
    pipe = view.stdin.fileno()
    os.set_blocking(pipe, False)
    with ExitStack() as resources:
        events = resources.enter_context(closing(select.kqueue()))
        stalled = None
        if host_input is not None:
            display_width, display_height, _ = visual_display()
            if LAB:
                server_sink = owners[2].stdin.fileno()
            else:
                # One write end, only for an attached interactive session.
                server = owners[2].control
                server.sendall(b"R")
                server_sink = broker_descriptor(server)
                resources.callback(os.close, server_sink)
            sink = server_sink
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
        presented = False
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
                    if audit:
                        started_ns = time.monotonic_ns()
                        cpu = time.thread_time_ns()
                    packet = data[:13]
                    action, pid, x, y = struct.unpack(">BIII", packet)
                    if action == 7:
                        if presented or x or y or worker_sink is None:
                            raise RuntimeError("invalid window presentation")
                        sink = worker_sink
                    elif action == 8:
                        if worker_sink is None or not (240 <= x <= 1200 and 240 <= y <= 2667):
                            raise RuntimeError("invalid resize")
                        sink = worker_sink
                    else:
                        sink = server_sink
                        if (action > 5 and action != 9) or x >= display_width or y >= display_height:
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
                    if audit and action in (0, 1):
                        forwarded = time.monotonic_ns()
                        elapsed_cpu = time.thread_time_ns() - cpu
                        gesture += int(action == 0)
                        print(f"relay id={gesture} action={action} pid={os.getpid()} tid={threading.get_native_id()} "
                              f"begin_ns={started_ns} forwarded_ns={forwarded} cpu_ns={elapsed_cpu}", flush=True)
                    if stalled is not None:
                        changes.append(select.kevent(host_input.fileno(), filter=select.KQ_FILTER_READ,
                                                     flags=select.KQ_EV_ENABLE))
                        stalled = None
                    del data[:13]
                    presented |= action == 7
                    close_requested = action == 9
            if pending:
                try:
                    pending = pending[os.write(pipe, pending):]
                except BlockingIOError:
                    continue
                if not pending:
                    view.stdin.close()  # closing removes this write filter


def present_visual(endpoint, app, logs, binary, storage, broker, server, title, hold, host_input, core, package):
    fd = endpoint.fileno()

    core.lifecycle(b"A", app, logs)

    def observe_close():
        if not LAB:
            activation_event(logs, "worker.preview.before_close", view)
        # Differential-only loss of the actual guest before any finish request.
        # Never accept a PID from the test driver or signal the healthy peer.
        if (LAB and os.getenv("AETHER_LAB_LOSE_GUEST") == "1" and title in {"Counter", "Layout"}
                and os.getenv("AETHER_LAB_PAIR") == "B" and os.getenv("AETHER_LAB_DRAWABLE") == "1"):
            activation_event(logs, "visual.fault.requested", app)
            app.kill()
            check_status(app, -9, "visual guest fault")
            raise RuntimeError("visual guest lost before finish")
        app.stdin.write(b"\x01")
        app.stdin.flush()
        await_line(app, logs / "activity-probe.stdout", f"visual: observing {package}", 2, suffix=True)

        core.lifecycle(b"F", app, logs)

    args = [binary, str(fd), str(app.pid), title, str(hold)]
    if not LAB and os.environ.get("AETHER_TEST_COUNTER_CLICKS") == "1":
        if title != "Counter" or hold != 25 or not logs.is_absolute():
            raise RuntimeError("unexpected Counter diagnostic scope")
        evidence = logs / "clicks"
        evidence.mkdir(mode=0o700)
        args.append(str(evidence))
    script = None if LAB else os.environ.get("AETHER_TEST_APP_SCRIPT")
    if script is not None:
        if not logs.is_absolute() or not Path(script).is_absolute():
            raise RuntimeError("unexpected app script scope")
        evidence = logs / "script"
        evidence.mkdir(mode=0o700)
        args += [script, str(evidence)]
    if os.environ.get("AETHER_LAB_PAIR") in {"A", "B"}:
        args.append(os.environ["AETHER_LAB_PAIR"])
    with process(args, [fd], logs, "preview") as view:
        endpoint.close()
        supervise_preview(view, (app, broker, server), storage, b"", timeout=(10 if hold == -1 else hold) + 25 if hold else None, host_input=host_input, before_close=observe_close)
    output = (logs / "preview.stdout").read_text()
    frames = [int(n) for n in re.findall(r"^presented=(\d+) ", output, re.M)]
    if not frames or frames != sorted(set(frames)) or not output.endswith("revoked\n"):
        raise RuntimeError("no ordered presentation from native window")
    if script is not None:
        failure = re.findall(r"^script failure=(.+)$", output, re.M)
        if failure or not re.search(r"^script complete steps=\d+ ", output, re.M):
            raise RuntimeError(f"app script failed: {failure[0] if failure else 'incomplete'}")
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


def visual_display():
    """Read the same product profile compiled into the Rust compositor."""
    return parse_visual_display((ROOT / "src/core/app/display.profile").read_bytes())


def parse_visual_display(profile):
    fields = profile.split()
    if len(fields) != 3 or not all(field.isdigit() for field in fields):
        raise ValueError("invalid visual display profile")
    width, height, density = map(int, fields)
    if not (1 <= width <= 16384 and 1 <= height <= 16384 and 1 <= density <= 1280):
        raise ValueError("invalid visual display dimensions")
    return width, height, density


def snapshot_geometry(segment_bytes, width=None, height=None):
    """Resolve a unique (width, height, stride) for a whole RGBX snapshot.

    r1 CompatModePackages.getScalingFactor offers 0.9 down to 0.3; the app's
    extent is the display divided by the factor, rounded half up, with the
    stride aligned to four pixels.
    """
    if width is None or height is None:
        default_width, default_height, _ = visual_display()
        if width is None:
            width = default_width
        if height is None:
            height = default_height
    if width <= 0 or height <= 0:
        return None
    geometry = None
    for factor in (1, 0.9, 0.85, 0.8, 0.75, 0.7, 0.65, 0.6, 0.55, 0.5, 0.45, 0.4, 0.35, 0.3):
        w, h = int(width / factor + 0.5), int(height / factor + 0.5)
        stride = (w + 3) & ~3
        if ((stride * h * 4 + 16383) & ~16383) == segment_bytes:
            if geometry is not None:
                return None
            geometry = w, h, stride
    return geometry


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
        meta = os.fstat(fd)
        # The grant states no extent. It is the display at one of the r1
        # compatibility scales (AET-170), recognized by the segment size.
        geometry = snapshot_geometry(meta.st_size)
        if (endpoint.recv(4, socket.MSG_WAITALL) != struct.pack("<I", app.pid)
                or fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY
                or stat.S_IFMT(meta.st_mode) or meta.st_nlink or geometry is None):
            raise RuntimeError("invalid visual frame grant")
        width, height, stride = geometry
        expected = stride * height * 4
        with mmap.mmap(fd, expected, access=mmap.ACCESS_READ) as mapping:
            pixels = mapping[:]
    if len(pixels) != expected or app.poll() is not None:
        raise RuntimeError("incomplete or retired visual frame")
    print("Visual RGBX SHA256", hashlib.sha256(pixels).hexdigest(), flush=True)
    activation_event(logs, "visual.snapshot.authorized", app)
    with process([binary, title, str(width), str(height), str(stride)], [], logs, "preview") as view:
        supervise_preview(view, (app, broker, server), storage, pixels, layer=endpoint)
    if app.poll() is not None or not re.fullmatch(
            rf"window=[1-9][0-9]* source=APK RGBX={width}x{height}\nrevoked\n",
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


def check_alarm_delivery(trace):
    if ("timerfd_create(8) failed: Operation not permitted" not in trace
            or "timerfd_create(9) failed: Operation not permitted" not in trace
            or "Failed to open alarm driver" in trace
            or 'Exception in thread "main"' in trace):
        raise RuntimeError("session alarm delivery unavailable")


STORAGE_DISPATCH = ("V SystemServerTiming: OnBootPhase_550_"
                    "com.android.server.StorageManagerService$Lifecycle took to complete:")
SERVICES_END = "V SystemServerTiming: StartServices took to complete"


def await_storage_dispatch(server, logs):
    # Phase 550 posts H_SYSTEM_READY. Queue behind it, never read CE here.
    # The server checks live vold, then ATMS, display and phase 600 on main idle.
    trace = logs / "managed.stderr"
    if not LAB:
        activation_event(logs, "storage.dispatch.wait")
    await_line(server, trace, STORAGE_DISPATCH, 180)
    if not LAB:
        activation_event(logs, "storage.dispatch.observed")
    check_alarm_delivery(trace.read_text())
    activation_event(logs, "storage.dispatch.available")


def check_display_order(trace):
    started = "StartWindowManagerService took to complete"
    attached = "D SystemServerTiming: SetWindowManagerService"
    if attached not in trace or started not in trace[:trace.index(attached)]:
        raise RuntimeError("WindowManager never completed its start before display attachment")


def verify_service_evidence(trace, boundary):
    # No wait: at main idle the startup record must already be complete.
    check_alarm_delivery(trace)
    before, found, _ = trace.partition(SERVICES_END)
    if not found or not any(line.rstrip().endswith(boundary) for line in before.splitlines()):
        raise RuntimeError("missing service completion evidence after idle")


def await_package_offers(channel, timeout=180, *, server=None):
    # Exactly one notification and EOF. Never interpret this hint as a grant.
    with channel, closing(select.kqueue()) as queue:
        deadline = time.monotonic() + timeout
        changes = [select.kevent(channel.fileno(), filter=select.KQ_FILTER_READ,
                                 flags=select.KQ_EV_ADD)]
        if server is not None:
            if server.poll() is not None:
                raise RuntimeError("SystemServer exited before package offers")
            changes.append(select.kevent(server.pid, filter=select.KQ_FILTER_PROC,
                                         flags=select.KQ_EV_ADD, fflags=select.KQ_NOTE_EXIT))
        for expected in (b"\x01", b""):
            ready = queue.control(changes, 2, max(0, deadline - time.monotonic()))
            changes = []
            if not ready:
                raise TimeoutError("package offers")
            if any(event.filter == select.KQ_FILTER_PROC for event in ready):
                raise RuntimeError("SystemServer exited before package offers")
            if channel.recv(2) != expected:
                raise RuntimeError("invalid package offers")


def await_package_client(client, logs):
    # Bounded by producer exit or timeout even if the service never registers.
    await_line(client, logs / "installer.stdout", "direct: acquired package and activity", 45, suffix=True)
    if client.poll() is not None:
        raise RuntimeError("package client exited before preflight")
    activation_event(logs, "package.binder.acquired")


def await_package_services(server, trace):
    # Scheduling evidence only. Both calls still use Binder as the shell UID.
    ready = "V SystemServerTiming: SetSystemProcess took to complete:"
    await_line(server, trace, ready, 180)
    before, found, _ = trace.read_text(errors="replace").partition(ready)
    if not found or "V SystemServerTiming: StartPackageManagerService took to complete:" not in before:
        raise RuntimeError("missing PackageManager before SetSystemProcess")


def visual_client_request(component, setup):
    # Empty target keeps the differential protocol. A catalog request binds
    # the operation before the separate, later wakeup and dispatch grants.
    if component is None:
        return bytes(2)
    target = component.encode("ascii")
    if not target or len(target) > 512 or b"\x00" in target:
        raise ValueError("invalid catalog component")
    return len(target).to_bytes(2, "big") + target + bytes([2 if setup else 1])


def prepare_installer(stack, driver, logs, framework, artifacts, peer, inputs, ready, serial, mode, component=None, setup=False):
    # No writable system data, property service or privileged credentials.
    activation_event(logs, "launch.prepare" if len(inputs) == 3 else "install.prepare")
    if not LAB:
        client = activate_owned(stack, logs, "installer", peer, b"C")
        activation_event(logs, "shell.spawn", client)
        return client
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
    client = stack.enter_context(process(args, [fd], logs, "installer", env))
    peer.close()
    activation_event(logs, "shell.spawn", client)
    if visual and mode == "direct":
        # Java reads an ASCII subset of modified UTF-8. An empty field is the
        # differential reference path only, never a hosted visual launch.
        client.stdin.write(visual_client_request(component, setup))
        client.stdin.flush()
    return client


def complete_installer(client, logs, inputs, mode, boot_notice, server, setup, interactive, core=None):
    visual = VISUAL_FILES.get(inputs[1])
    launch = len(inputs) == 3
    if not LAB and mode == "direct":
        # The hosted supervisor owns the server sequence and the client's
        # readiness, unlock and resolution signals for this generation.
        server.signal_step(b"V")
        if not setup:
            core.couple(inputs[1])
    elif LAB:
        if mode == "direct":
            await_line(client, logs / "installer.stdout", "direct: signed component waiting for user", suffix=True)
            if client.poll() is not None:
                raise RuntimeError("direct client exited before unlock")
        if mode in ("event", "window", "direct"):
            def wake_client(_):
                try:
                    client.stdin.write(bytes([2 if setup else 1]))
                    client.stdin.flush()
                except (BrokenPipeError, ValueError):
                    # Exited or closed. The checked shell status remains authoritative.
                    return
            if not (mode == "direct" and visual):
                boot_notice.add_done_callback(wake_client)
        if mode == "direct":
            activation_event(logs, "direct.request")
            request = 3 if os.getenv("AETHER_TEST_LATE_RESET") == "1" else 1
            if visual and not setup:
                server.stdin.write(core.selector + visual_identity(inputs[1], core.component))
            elif visual:
                # Provisioning has no visual grant and cannot launch an app.
                server.stdin.write(bytes([5]) + visual_identity(inputs[1], None))
            else:
                server.stdin.write(bytes([request]))
            server.stdin.flush()
            if visual:
                await_line(server, logs / "managed.stdout", "headless: storage handler ready with vold", suffix=True)
                activation_event(logs, "storage.handler.ready")
            await_line(server, logs / "managed.stdout", "headless: main idle, phase 600, no resumed activity", suffix=True)
            if visual:
                activation_event(logs, "activity.idle.confirmed")
                # UserController dispatches the protected broadcast after the real
                # state transition. Keep Zygote's receipt for storage supervision.
                await_line(server, logs / "managed.stdout",
                           "headless: observed USER_UNLOCKED for user 0", 45, suffix=True)
                activation_event(logs, "user.unlock.observed")
                wake_client(None)
                if not setup:
                    pkg = installed_package(inputs)
                    target = core.component or VISUAL_ROWS[inputs[1]][5]
                    await_line(client, logs / "installer.stdout",
                               f"PackageManager resolved {short_component(pkg, target)} uid=10009", suffix=True)
                    if client.poll() is not None:
                        raise RuntimeError("visual client exited before dispatch")
                    core.couple(inputs[1])
                    activation_event(logs, "core.visual.dispatch")
                    client.stdin.write(bytes([3]))
                    client.stdin.flush()
    try:
        client.wait(timeout=60)
    finally:
        if LAB or setup or mode != "direct":
            activation_event(logs, "shell.wait.end", client)
    check_status(client, 0, "installer")
    marker = ("direct: provisioned user without application launch" if setup else
              "PackageInstaller committed " + HOME if mode == "install-home" else
              "no-home: user locked and component unavailable" if mode == "no-home" else
              f"ActivityManager accepted {short_component(installed_package(inputs), VISUAL_ROWS[inputs[1]][5])}" if launch and visual else
              "ActivityManager accepted dev.aether.activityprobe/.ProbeActivity" if launch else
              "PackageInstaller committed " + installed_package(inputs))
    if mode == "transient" and "transient: user locked and component unavailable" in (logs / "installer.stdout").read_text().splitlines():
        marker = "transient: user locked and component unavailable"
    await_line(client, logs / "installer.stdout", marker, suffix=True)


def hosted_visual_install(request, mode, reopen, lab):
    # Selection only. The original certificate and payload checks precede this call.
    return bool(not lab and mode == "hosted" and not reopen and request
                and len(request) == 2 and request[1] in VISUAL_FILES)


def framework_vintf_payload(keystore, companions):
    directory = ROOT / "tests/fixtures/system-server"
    payload = (directory / "istats-framework-manifest.xml").read_bytes()
    if not keystore:
        return payload
    # Same selected framework declarations as the managed Rust composition.
    fragments = [("android.system.keystore2-service.xml",
                  "d6b3ec8fd3bff9f57fb0c845843b0bab6221368b9e9819f1cabdb45c56064be9")]
    if LAB and companions:
        fragments.append(("altitude-framework-manifest.xml",
                          "dbe3c2cbe695388b40c268b6d046a0e8efbb1a69642a06d3351db466c2d83c0b"))
    manifest = ET.fromstring(payload)
    for name, digest in fragments:
        fragment = (directory / name).read_bytes()
        if hashlib.sha256(fragment).hexdigest() != digest:
            raise RuntimeError(f"unexpected VINTF declaration: {name}")
        manifest.extend(ET.fromstring(fragment).findall("hal"))
    return ET.tostring(manifest, encoding="utf-8", xml_declaration=True)


def exercise_readiness(driver, logs, artifacts, managed=False, provider=False, failure=None,
                       framework=None, framework_mode="activity-thread", property_service=False,
                       property_store=None, native_system_server=None, expected_timeout=None,
                       system_server_no_trace=False, apex_archive=None,
                       expect_file_observer_stop=False, process_cpuset=False, compiler_properties=False, revoke_display=False, display_storage=False, user_store=None, reopen_users=False, permission_service=False,
                       role_apex=(), aosp_profile=None, installd_death=False, package_storage=False, lmkd_death=False, system_providers=False, device_config_service=False, hint_manager_service=False, vibrator_manager_service=False, alarm_service=False, system_clock_service=False,
                       window_manager_profile=None, window_manager_boundary=None, audio_client=False, audio_policy=False, audio_parameters=False, gatekeeper=False, keystore=None, install_activity=None, launch_mode="hosted", companions=False, module_metadata=False, fused_location=False, artd=False, persistent_data=False, artd_verify=False, core=None, setup=False, visual_window=None, component=None, vold=False, netd=False, connectivity_service=False, network_stats=False, dnsresolver=False):
    audio_defaults = False
    logs = logs.resolve()
    if LAB:
        logs.mkdir(mode=0o700, parents=True)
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
    if LAB:
        ARTIFACTS["clone"](ROOT / "target/differential/aet-029/property-snapshot", snapshot)
        areas = stage_readiness_areas(snapshot, artifacts)
    else:
        areas = snapshot / "dev/__properties__"
    ready_area = areas / "u:object_r:servicemanager_prop:s0"
    serial_area = areas / "properties_serial"
    system_area = areas / "u:object_r:system_prop:s0"
    launching_activity = bool(install_activity and len(install_activity) == 3)
    visual_launch = bool(launching_activity and not setup and install_activity[1] in VISUAL_FILES)
    provision = bool(not LAB and setup and launching_activity and launch_mode == "direct"
                     and reopen_users and install_activity[1] in VISUAL_FILES and component)
    visual_install = hosted_visual_install(install_activity, launch_mode, reopen_users, LAB)
    install_no_metrics = visual_install and os.getenv("AETHER_TEST_NO_MEDIA_METRICS") == "1"
    if property_service and not LAB:
        cache_area = areas / "u:object_r:binder_cache_system_server_prop:s0"
    elif property_service:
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
        if install_no_metrics:
            # Private volatile trie only. No config, boot status or Activity channel.
            with (areas / "u:object_r:default_prop:s0").open("xb") as area:
                area.write(empty_area)
            mutable.append("default_prop")
        if launching_activity:
            # No bootanimation process in this product. Let Bionic look up
            # init.svc.bootanim in an empty read-only trie. No state is published.
            status = "dev/__properties__/u:object_r:init_service_status_private_prop:s0"
            with (snapshot / status).open("xb") as area:
                area.write(empty_area)
            with (snapshot / "manifest.txt").open("a") as manifest:
                manifest.write(f"file /{status} {hashlib.sha256(empty_area).hexdigest()} 0 0\n")
            # Private, initially empty area. Only the supervisor can write,
            # and the product choice is write-once before service publication.
            product = ["default_prop", "config_prop", "bootanim_system_prop", "boot_status_prop", "exported3_system_prop"]
            if provision or (visual_launch and not LAB):
                product.append("camera_config_prop")
            for context in product:
                with (areas / f"u:object_r:{context}:s0").open("xb") as area:
                    area.write(empty_area)
                mutable.append(context)
        if companions:
            # Each new boot owns its volatile areas. PowerManagerService and
            # PackageWatchdog derive values from UserManager and uptime.
            # powerctl_prop holds init's power command, the session's Gate OUT.
            for context in ("retaildemo_prop", "crashrecovery_prop", "powerctl_prop"):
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
            target = snapshot / guest[1:]
            target.parent.mkdir(parents=True, exist_ok=True)
            payload = framework_vintf_payload(keystore, companions)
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
            if launching_activity and not provision:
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
    shutdown_interrupt = LAB and os.getenv("AETHER_TEST_OWN_SHUTDOWN_INTERRUPT") == "1"
    if shutdown_interrupt:
        pins = {name: digest for digest, name in map(str.split,
                (ROOT / "tests/fixtures/activity-probe-denials/sha256.lock").read_text().splitlines())}
        if (not launching_activity or not direct or not reopen_users or setup or control_case or late_reset
                or not user_store or not user_store.name.startswith("aet169-denials-interrupt-volume-")
                or user_store.resolve().parent != (ROOT / "target/differential").resolve()
                or install_activity[1] != pins["signed"]):
            raise RuntimeError("shutdown interruption requires a new own denials control")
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
    env.pop("AETHER_VERIFIED_FRAMEWORK_CACHE", None)
    if apex_archive and not LAB:
        env.update(AETHER_TEST_PROJECTED_APEX=str(apex_archive.resolve()),
                   AETHER_TEST_APEX_INVENTORY=str(logs / "projected-apex.tsv"),
                   AETHER_TEST_ROLE_APEX=str(logs / "role-apex.tsv"),
                   AETHER_TEST_TETHERING_APEX="1")
    elif apex_archive:
        env.update(stage_apex_inventory(logs, snapshot, apex_archive, role_apex, framework))
    if aosp_profile and not LAB:
        env["AETHER_TEST_AOSP_PROFILE"] = str(ROOT / "target/m05-aosp-profile/5f2e4511fb96a7293c3745e8af633388fa78a381e6a4b6eeb6f049e9bed6be17")
    elif aosp_profile:
        env.update(stage_aosp_profile(snapshot, aosp_profile.resolve(), system_providers, module_metadata, fused_location))
    with ExitStack() as stack:
        preview = input_peer = None
        if visual_launch:
            if not direct or control_case or late_reset or not core:
                raise RuntimeError("visual launch requires an admitted direct session")
            stack.enter_context(core)
            core = VisualRequest(core, install_activity[1], visual_window is not None)
            if not LAB and not component:
                raise RuntimeError("hosted visual request without catalog entry")
            core.component = component
            activation_event(logs, "core.visual.planned")
            receiver, preview = [stack.enter_context(end) for end in socket.socketpair()]
            if visual_window is not None:
                input_peer, host_input = [stack.enter_context(end) for end in socket.socketpair()]
            if LAB:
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
                    if sequence == "selection":
                        sources.extend(["-D", "AETHER_SELECTION"])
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
            else:
                binary = HOSTED[1]
        address = manager_address = None
        if LAB:
            address, manager_address = [stack.enter_context(end) for end in socket.socketpair()]
        roles = ("servicemanager", "shell") if LAB else ("servicemanager",)
        if managed or framework:
            roles = (*roles, "system_server" if server else "shell")
        if provider:
            roles = (*roles, "system_server")
        if apex_archive:
            roles = (*roles, "apexd") if framework else (*roles, *APEX_ROLES)
        if package_storage:
            roles = (*roles, *owners(HEALTH_ROLES), "lmkd", "lmkd")
        if audio_policy:
            roles = (*roles, *owners(AUDIO_ROLES))
        if gatekeeper:
            roles = (*roles, *owners(GATEKEEPER_ROLES))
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
                elif not provision:
                    roles = (*roles, "activity-probe")
            roles = (*roles, "shell")
        if netd:
            roles = (*roles, *owners(NETD_ROLES))
        if restore:
            roles = (*roles, "storaged")
        if vold:
            roles = (*roles, *owners(VOLD_ROLES))
        if aosp_profile:
            roles = (*roles, *owners(INSTALLD_ROLES))
        query_power = expected_timeout in ("surface-control-jni", "color-space-jni", "display-events-jni", "display-enumeration-jni", "display-charset-jni", "compiler-settings")
        query_display = expected_timeout in ("display-events-jni", "display-enumeration-jni", "display-charset-jni", "compiler-settings")
        query_peers = 2 * (int(query_power) + int(query_display))
        roles += ("shell",) * query_peers
        if artd_verify:
            roles += ("system_server",) * 3
        properties = None
        if property_service:
            property_peer = None
            if LAB:
                property_peer, property_client = [stack.enter_context(end) for end in socket.socketpair()]
            shell_channels = [
                [stack.enter_context(end) for end in socket.socketpair()]
                for _ in range(3 if LAB else 0)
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
            if LAB:
                stage_artd_mounts(snapshot, bool(install_activity))
            manager_peer = None
            if LAB:
                artd_control, supervisor = [stack.enter_context(end) for end in socket.socketpair()]
                manager_peer, control_client = [stack.enter_context(end) for end in socket.socketpair()]
            properties[1].append((manager_peer, "servicemanager"))
        host_control, broker_control = ([stack.enter_context(end) for end in socket.socketpair()]
                                        if revoke_display else (None, None))
        package_wait, package_signal = ([stack.enter_context(end) for end in socket.socketpair()]
                                        if provision or (visual_launch and not LAB) else (None, None))
        with ready_area.open("r+b") as context, serial_area.open("r+b") as serial:
            broker, peers, notify = domain(
                driver, roles, logs, stack, manager_notify=True,
                readiness=(address, context, serial), properties=properties, display_control=broker_control, artd_control=artd_control,
                install_no_metrics=install_no_metrics, activity_channel=ui_control, direct=direct, preview=preview, input_peer=input_peer, package_signal=package_signal,
                display_owner=roles.index("system_server") if native_system_server in ("private-display", "display-color", "display-events", "display-device", "display-xml", "user-verity", "package-signature", "package-abi") else None)
        if package_signal is not None:
            package_signal.close()
        if artd and LAB:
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
            if LAB:
                property_peer.close()
            for shell_peer, _ in (*lmkd_channels, *shell_channels):
                shell_peer.close()
        owner, *managed_peers = peers
        if LAB:
            observer = managed_peers.pop(0)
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
        if LAB:
            address.close()
        deadline = time.monotonic() + 5
        while serial_area.read_bytes() == initial:
            if broker.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError("property authority did not initialize the session")
            time.sleep(0.025)
        initialized = (ready_area.read_bytes(), serial_area.read_bytes())
        # The negative control uses its own channel. Begin its unchanged
        # deadline while the manager and authorized property clients start.
        if LAB and property_service and not failure:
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
        if LAB:
            args, fds = command(driver, observer, "shell", "readiness")
            reader_env=dict(env)
            reader_env.pop("AETHER_TEST_VISUAL_READER", None)
            if visual_launch and visual_window is not None:
                reader_env["AETHER_TEST_VISUAL_READER"]="1"
            elif permission_service:
                reader_env["AETHER_TEST_PACKAGE_BOOT_READER"]="1"
            client = stack.enter_context(process(args, fds, logs, "reader", reader_env))
            observer.close()
            await_line(client, logs / "reader.stdout", "readiness initial=false unauthorized write rejected")
        else:
            if property_value(initialized[0], b"servicemanager.ready") != b"false":
                raise RuntimeError("unexpected initial readiness")
        if LAB:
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
        if LAB:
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
        else:
            manager = activate_owned(stack, logs, "manager", owner, b"M")
        if LAB:
            await_line(client, logs / "reader.stdout", "readiness published=true and manager answered")
        else:
            # Publication is owned by the property authority after authorized
            # registration. Service registration below also requires live Binder.
            deadline = time.monotonic() + 12
            while property_value(ready_area.read_bytes(), b"servicemanager.ready") != b"true":
                if manager.poll() is not None or broker.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError("Service Manager did not publish readiness")
                time.sleep(.005)
            activation_event(logs, "manager.ready")
        if install_no_metrics:
            product_area = areas / "u:object_r:default_prop:s0"
            if property_value(product_area.read_bytes(), b"media.metrics.enabled") != b"0":
                raise RuntimeError("missing installation media product policy")
            activation_event(logs, "install.media_metrics.disabled")
        if launching_activity:
            ui_pool = stack.enter_context(ThreadPoolExecutor(max_workers=1))
        if LAB and property_service:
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
        framework_unchanged = False
        if user_store:
            if LAB:
                user_store = user_store.resolve()
                if not reopen_users:
                    user_store.mkdir(mode=0o700)
                    for sub in ("anchor", "objects"):
                        (user_store / sub).mkdir(mode=0o700)
            else:
                check_volume_lease(user_store, VOLUME_LEASE)
            if persistent_data:
                volume = user_store / "data"
                if LAB:
                    lock = os.open(user_store, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
                    stack.callback(os.close, lock)
                    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    if not reopen_users:
                        volume.mkdir(mode=0o700)
                if not stat.S_ISDIR(volume.lstat().st_mode) or stat.S_IMODE(volume.lstat().st_mode) != 0o700:
                    raise RuntimeError("invalid persistent installd volume")
                if visual_launch and direct and reopen_users and aosp_profile and system_providers:
                    if LAB:
                        cache = lab_script(str(HERE / "host/package_cache.py"))
                        preserved = cache["preserve"](volume, snapshot, aosp_profile.resolve(),
                                                      AOSP_PROFILE | SYSTEM_PROVIDERS)
                        product = Path(env["AETHER_TEST_AOSP_PROFILE"])
                        if cache["framework_cached"](volume, product):
                            records = sealed_inventory(user_store)
                            if not package_commit_complete(records):
                                raise RuntimeError("incomplete sealed package settings")
                            framework_unchanged = cache["framework_unchanged"](
                                user_store, records["/data/system/packages.xml"], product)
                            env["AETHER_VERIFIED_FRAMEWORK_CACHE"] = "1"
                    else:
                        core.channel.sendall(core.generation + b"C")
                        framework_unchanged = package_cache_decision(core.channel, logs)
                    if LAB and preserved:
                        activation_event(logs, f"platform.directories.preserved.{preserved}")
                fused_installed = fused_location and (volume / "user_de/0" / FUSED["PACKAGE"]).is_dir()
                metadata_installed = module_metadata and (volume / "user_de/0" / MODULE["PACKAGE"]).is_dir()
                secure = volume / "system/users/0/settings_secure.xml"
                if LAB and launch_mode == "direct" and reopen_users and audio_policy:
                    audio_defaults = default_audio_volume(secure.with_name("settings_system.xml").read_bytes())
                if LAB and reopen_users and system_providers:
                    previous = secure.read_bytes()
                    if not previous.startswith(b"ABX\x00") or b"android_id" not in previous:
                        raise RuntimeError("missing original secure settings")
        receipt_request = None
        if visual_launch and not LAB:
            if not (direct and reopen_users and aosp_profile and volume and vold):
                raise RuntimeError("installed visual launch requires private storage admission")
            receipt_request = core
        if aosp_profile:
            installd, observe_installd, setup_unchanged = start_installd(
                driver, logs, stack, [managed_peers.pop() for _ in owners(INSTALLD_ROLES)][::-1], volume, reopen_users, receipt_request, provision)
            if provision:
                framework_unchanged = setup_unchanged
        storage = admission = None
        if direct or window_barrier:
            if not vold:
                raise RuntimeError("missing IVold for protected launch")
            storage, admission = [stack.enter_context(end) for end in socket.socketpair()]
        if vold:
            inventory = directory_boot(snapshot, volume, bool(install_activity)) if LAB else []
            if install_activity and len(install_activity) == 3:
                if receipt_request is None and "installd: internal CE layout verified for user 0" not in (
                        logs / "installd.stdout").read_text().splitlines():
                    raise RuntimeError("launch requires a provisioned CE layout")
                inventory.append("verified-ce")
            with ExitStack() as scope:
                media = storage_directory(scope, volume, ("media", "0")) if restore else None
                volume_service, observe_vold = start_vold(
                    driver, logs, stack, [managed_peers.pop() for _ in owners(VOLD_ROLES)][::-1],
                    inventory, admission, media)
            if restore:
                history_service = start_history(driver, logs, stack, managed_peers.pop(), volume)
            if admission is not None:
                admission.close()
        if netd:
            network_service, observe_netd = start_netd(
                driver, logs, stack, [managed_peers.pop() for _ in owners(NETD_ROLES)][::-1], dnsresolver)
        if install_activity:
            install_peer = managed_peers.pop()
            if ui_control is not None:
                ui_control.close()
                app_peer = None if provision else managed_peers.pop()
                ui_peer = None if direct else managed_peers.pop()
                allocator_peer = None if direct and not visual_launch else managed_peers.pop()
                allocator = Future()
                launched = Future()
                app_started = Future()
                if provision:
                    activation_event(logs, "user.setup.control")
                    ui_task = ui_pool.submit(supervise_setup, ui_requests, user_store.resolve(), logs, boot_notice)
                else:
                    ui_task = ui_pool.submit(supervise_ui, ui_requests, driver, framework.resolve(), logs,
                                             ui_peer, user_store.resolve(), ready_area, serial_area, artifacts,
                                             window_manager_profile, snapshot,
                                             {k: env[k] for k in ("AETHER_TEST_ROLE_APEX",
                                                                  "AETHER_TEST_TETHERING_APEX") if k in env}, launched,
                                             app_peer, app_started, install_activity[1], allocator_peer, allocator, boot_notice, launch_mode, storage, core, setup,
                                             installd if receipt_request is not None else None)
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
            gatekeeper_peers = [managed_peers.pop() for _ in owners(GATEKEEPER_ROLES)][::-1]
        if audio_policy:
            audio_peers = [managed_peers.pop() for _ in owners(AUDIO_ROLES)][::-1]
        lmkd = None
        if package_storage:
            lmkd_peers = [managed_peers.pop() for _ in lmkd_channels]
            lmkd = start_lmkd(driver, logs, stack, lmkd_peers.pop(), areas, lmkd_channels[0][1])
            health, observe_health = start_health(
                driver, logs, stack, [managed_peers.pop() for _ in owners(HEALTH_ROLES)][::-1])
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
            activation_event(logs, "managed.prepare")
            # Before the start, so no write of this session can precede it.
            entered = foreground_entry(user_store, sealed_inventory(user_store)) if user_store and reopen_users else 0
            if not LAB:
                probe = activate_owned(stack, logs, "managed", peer, b"B")
            else:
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
                    # Candidate cohort only. The volume owner and access checks are
                    # enforced independently by the authenticated worker.
                    env.pop("AETHER_TEST_RECOVERY_INDEX", None)
                    fault = env.pop("AETHER_TEST_RECOVERY_FAULT", None)
                    if (volume and user_store and install_activity and install_activity[1] in VISUAL_FILES
                            and ((not LAB and user_store.name == "volume"
                                  and re.fullmatch(r"temporary-[0-9a-f]{32}", user_store.parent.name))
                                 or (LAB and os.getenv("AETHER_TEST_RECOVERY_INDEX") == "1"
                                     and VISUAL_FILES[install_activity[1]] == "counter.apk"
                                     and re.fullmatch(r"m06-counter-[0-9a-f]{10}", user_store.name)))):
                        env["AETHER_TEST_RECOVERY_INDEX"] = "1"
                        if LAB and setup and reopen_users and fault == "1":
                            env["AETHER_TEST_RECOVERY_FAULT"] = "1"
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
                        if not LAB and os.environ.get("AETHER_TEST_COUNTER_CLICKS") == "1":
                            env["AETHER_TEST_COUNTER_CLICKS"] = "1"
                    if os.environ.get("AETHER_TEST_LOCAL_CODECS") == "1":
                        env["AETHER_TEST_LOCAL_CODECS"] = "1"
                probe = stack.enter_context(process(args, inherited, logs, "managed", env))
            activation_event(logs, "managed.spawn", probe)
            if LAB:
                peer.close()
            if LAB and property_service and launching_activity:
                timeout_check.result()
            if LAB and property_service:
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
                installer = None
                installer_scope = stack.enter_context(ExitStack()) if install_activity else None

                def start_client():
                    return prepare_installer(installer_scope, driver, logs, framework, artifacts, install_peer,
                                             install_activity, ready_area, serial_area, launch_mode, component, setup)

                if window_manager_profile:
                    stderr = logs / "managed.stderr"
                    # No WMS, UI, boot callback or unlocked storage for preflight.
                    # The shell cannot advance past its private input until coupled.
                    if provision or (visual_launch and direct and reopen_users):
                        if LAB:
                            await_package_services(probe, stderr)
                            activation_event(logs, "package.preflight.ready")
                        else:
                            await_package_offers(package_wait, server=probe)
                            activation_event(logs, "package.offers.observed")
                        installer = start_client()
                    attached = "D SystemServerTiming: SetWindowManagerService"
                    if installer is None:
                        await_line(probe, stderr, attached, 180)
                        check_display_order(stderr.read_text())
                    if audio_policy:
                        prepare = ((launching_activity or visual_install) and audio_parameters
                                   and os.environ.get("AETHER_TEST_PREPARE_AUDIO") == "1")
                        # Both profiles need logical policy. Overlap its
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
                    # The shell has no dependency edge to audio policy or key
                    # storage. Join only after those independent providers start.
                    if installer is not None and not LAB:
                        await_package_client(installer, logs)
                    if audio_policy and prepare:
                        if not LAB and installer is not None:
                            activation_event(logs, "audio.start.wait")
                        await_line(probe, stderr, "StartAudioService took to complete", 180)
                        if not LAB and installer is not None:
                            activation_event(logs, "audio.start.observed")
                        transcript = stderr.read_text()
                        start = transcript.index("D SystemServerTiming: StartAudioService\n")
                        end = transcript.index("StartAudioService took to complete", start)
                        if (AUDIO_POLICY_WAIT in transcript or AUDIO_FLINGER_WAIT in transcript
                                or "Starting com.android.server.audio.AudioService$Lifecycle\n" not in transcript[start:end]):
                            raise RuntimeError("AudioService did not acquire its dependencies on first lookup")
                        if not LAB and installer is not None:
                            activation_event(logs, "audio.start.checked")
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
                stage_marker = bool(window_manager_profile and failure_marker and failure_marker.startswith("D SystemServerTiming: "))
                try:
                    early_dispatch = installer is not None
                    if early_dispatch:
                        await_storage_dispatch(probe, logs)
                    else:
                        await_line(probe, logs / "managed.stderr", failure_marker,
                                   180 if system_providers else 90, suffix=stage_marker)
                    if install_activity:
                        if not early_dispatch:
                            await_line(probe, logs / "managed.stderr", SERVICES_END, 45)
                            check_alarm_delivery((logs / "managed.stderr").read_text())
                            activation_event(logs, "managed.services.observed", probe)
                        if launching_activity:
                            activation_event(logs, "authority.before_launch", broker)
                        if window_barrier:
                            probe.stdin.write(bytes([2]))
                            probe.stdin.flush()
                            await_line(probe, logs / "managed.stdout", "headless: storage handler ready with vold", suffix=True)
                            activation_event(logs, "storage.handler.ready")
                        try:
                            with installer_scope:
                                if installer is None:
                                    installer = start_client()
                                complete_installer(installer, logs, install_activity, launch_mode,
                                                   boot_notice, probe, setup, visual_window is not None, core)
                        finally:
                            activation_event(logs, "managed.after.shell", probe)
                        if early_dispatch:
                            trace = (logs / "managed.stderr").read_text()
                            if LAB or provision:
                                verify_service_evidence(trace, failure_marker)
                                activation_event(logs, "managed.services.observed", probe)
                            else:
                                check_alarm_delivery(trace)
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
                                # SettingsProvider owns the defaults. Validate after the
                                # normal drain, then require byte stability in provision().
                            elif control_case:
                                activity_shutdown_control(logs, probe, app_started, control_case)
                            elif visual_launch:
                                app = app_started.result(timeout=15)
                                # The presenter keys instrument behaviour on the fixture
                                # names. A third party shows its package unaltered.
                                title = (Path(VISUAL_FILES[install_activity[1]]).stem.capitalize()
                                         if install_activity[1] in FIXTURE_FILES
                                         else installed_package(install_activity))
                                wait = time.monotonic()
                                if LAB:
                                    elapsed = window_build.result()
                                    print(f"window build_ms={elapsed*1000:.3f} wait_ms={(time.monotonic()-wait)*1000:.3f}", flush=True)
                                if visual_window is None:
                                    preview_visual(receiver, app, logs, binary, storage, broker, probe, title)
                                else:
                                    try:
                                        present_visual(receiver, app, logs, binary, storage, broker, probe,
                                                       title, visual_window, host_input, core,
                                                       installed_package(install_activity))
                                        core.lifecycle(b"D", app, logs)
                                    except (RuntimeError, BrokenPipeError) as error:
                                        if app.poll() is None:
                                            raise
                                        # Keep the failure and withdraw the remaining services.
                                        activation_event(logs, "visual.guest.lost", app)
                                        contract_errors.append(error)
                                        try:
                                            core.lost(app, logs)
                                        except (OSError, RuntimeError) as lost_error:
                                            # Still drain PMS and withdraw storage on protocol failure.
                                            contract_errors.append(lost_error)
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
                    if LAB and install_activity and reopen_users and secure.is_file():
                        current = secure.read_bytes()
                        if current != previous:
                            lab_script(str(HERE / "secure-settings.py"))["diagnose"](previous, current)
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
                elif not window_manager_profile or (failure_marker and not failure_marker.startswith(
                    ("linux: syscall pendente ", "D SystemServerTiming: ")
                )):
                    await_line(probe, logs / "managed.stderr", "FrameworkProbe.main", 5)
                if connectivity_service:
                    marker = "framework: standalone connectivity class loader verified"
                    if (logs / "managed.stdout").read_text().splitlines().count(marker) != 1:
                        raise RuntimeError("standalone class ownership was not verified")
                if window_manager_profile:
                    probe_lines = (logs / "managed.stderr").read_text()
                    if failure_marker:
                        check_display_order(probe_lines)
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
                if LAB:
                    expected = health_answers()
                    check_health(observe_health("active", "system_server", expected), expected)
                drained = False
                if launching_activity:
                    # destroy finishes an Activity, not a cached Android process.
                    # Require all seven callbacks or a separate negative control.
                    if transient_locked:
                        activation_event(logs, "home.before_stop", launched.result())
                        app_peer.close()
                    elif not observe_locked:
                        if direct and package_storage and (visual_launch or (setup and install_activity[1] in VISUAL_FILES)):
                            drain_packages(probe, logs)
                            drained = True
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
                    # Only the private HeadlessServer controller takes S. The Rust
                    # owner accepts it after the package drain (Step::Drained).
                    if (direct and not (control_case or late_reset or setup or observe_locked or transient_locked)
                            and (LAB or drained)):
                        request_shutdown(probe, logs, shutdown_interrupt)
                    activation_event(logs, "session.stop.requested", probe)
                    if shutdown_interrupt:
                        check_status(probe, -9, "session SystemServer interrupted")
                        contract_errors.append(RuntimeError("shutdown interruption control is never a valid session"))
                    else:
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
                        if app_peer is not None:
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
                    if user_store:
                        # Without this, a fast installation ends the server in
                        # the middle of the write that follows the user start.
                        await_user_commit(user_store, None, logs, entered=entered)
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
                    observe = lab_script(str(HERE / "suspend-blocker.py"))["observe"]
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
                    found = {entry.name for entry in system.iterdir()}
                    if found != expected:
                        raise RuntimeError(f"private system inventory mismatch, missing={sorted(expected - found)}, extra={len(found - expected)}")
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
                        # APEX always requires collection. Predict framework reuse
                        # from the locked pre-launch record, never from the log.
                        expected = {path for path in expected
                                    if path.endswith((".apex", "/framework-res.apk"))}
                        if framework_unchanged:
                            expected.remove("/system/framework/framework-res.apk")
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
                        if volume and reopen_users and not LAB:
                            installd.verify_settings(logs)
                        elif volume and reopen_users:
                            current = secure.read_bytes()
                            if recovering:
                                if created in transcript:
                                    raise RuntimeError("recovery replaced Android identity")
                                lab_script(str(HERE / "secure-settings.py"))["recovered_defaults"](previous, current, transcript)
                            elif setup:
                                if created in transcript:
                                    raise RuntimeError("provisioning replaced Android identity")
                                oracle = lab_script(str(HERE / "secure-settings.py"))
                                oracle["provision_defaults"](previous, current, transcript)
                            elif created in transcript or current != previous:
                                lab_script(str(HERE / "secure-settings.py"))["diagnose"](previous, current)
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
                if LAB:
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
                if LAB:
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
                    activation_event(logs, "storaged.before_stop", history_service)
                    history_service.terminate()
                    check_status(history_service, -15, "storaged at shutdown")
                    usage = (logs / "storaged.stderr").read_text()
                    if ("storaged: rejected" in usage or "storaged: loaded empty CE history" not in usage
                            or "vold: emulated;0 created unmounted" not in history
                            or history.count("vold: reset user inventory") != 2
                            or history.count("vold: added user 0 serial=0") != 2
                            or history.count("vold: application storage retired") != 1):
                        contract_errors.append(RuntimeError("invalid storage replay"))
                activation_event(logs, "vold.before_stop", volume_service)
                volume_service.terminate()
                check_status(volume_service, -15, "vold at session shutdown")
                if LAB:
                    observe_vold("revoked", "system_server", 62, "None")
            if not installd_death:
                activation_event(logs, "installd.before_stop", installd)
                installd.terminate()
                check_status(installd, -15, "installd at session shutdown")
            if LAB:
                observe_installd("revoked", "system_server", "not found")
                print("installd: refused to another role, hidden from shell, answered system_server "
                      "and withdrawn after its death")
        if apex_provider:
            activation_event(logs, "provider.before_stop", apex_provider)
            apex_provider.terminate()
            check_status(apex_provider, -15, "APEX provider at session shutdown")
        if install_activity:
            manager.terminate()
            check_status(manager, -15, "session Service Manager")
        else:
            manager.kill()
            check_status(manager, -9, "original Service Manager")
        if artd and LAB:
            artd_worker.result(timeout=6)
        if LAB:
            check_status(client, 0, "property reader")
        check_status(broker, 0, "context authority")
        if LAB:
            assert "readiness withdrawn=false" in (logs / "reader.stdout").read_text()
        elif property_value(ready_area.read_bytes(), b"servicemanager.ready") != b"false":
            raise RuntimeError("Service Manager readiness not withdrawn")
    if LAB:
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


def parse_profile():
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
    modes.add_argument("--property-power-denial", type=Path, metavar="ANDROID_PROPERTY_AREAS")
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
            and args.launch_activity[1] in VISUAL_FILES and (0 <= args.visual_window <= 300 or (not LAB and args.visual_window == -1))):
        parser.error("a native window requires an admitted visual fixture")
    if args.core_admission:
        if not args.launch_activity or args.launch_mode != "direct":
            parser.error("Core admission requires a direct launch")
        args.core_admission = socket.socket(fileno=os.dup(0))
        with open(os.devnull, "rb") as empty:
            os.dup2(empty.fileno(), 0)
    if LAB and args.reference_properties:
        return parser, args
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
    args.catalog_component = None
    core_visual = bool(not LAB and args.core_admission and args.launch_activity
                       and args.launch_activity[1] in VISUAL_FILES and args.reopen_users
                       and args.launch_mode == "direct" and args.visual_window is not None)
    if args.install_activity:
        boundary = None if core_visual else "D SystemServerTiming: UpdateWatchdogTimeout"
        if not args.keystore or args.window_manager_boundary != boundary:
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
        reader = catalog_reader(args, core_visual)
        if reader == "prepared":
            # The writer closed before spawn. A setup or installation record has
            # no generation, request channel or launch grant. The Core pinned the
            # digest and manifest. PackageInstaller verifies the signature at
            # commit and LAB still runs verify_activity independently.
            with socket.socket(fileno=os.dup(0)) as prepared:
                with open(os.devnull, "rb") as empty:
                    os.dup2(empty.fileno(), 0)
                certificate, args.catalog_component, package = prepared_catalog(prepared, args.install_activity[1])
            pin_catalog(args.install_activity[1], package)
        elif reader == "admission":
            certificate, args.catalog_component, package = read_catalog(args.core_admission, args.install_activity[1])
            pin_catalog(args.install_activity[1], package)
        else:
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
    if bool(args.window_manager_profile) != bool(args.window_manager_boundary or core_visual):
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
    return parser, args


def bootstrap(parser, args, driver):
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
                       window_manager_boundary=args.window_manager_boundary, artd=args.artd, persistent_data=args.persistent_data, artd_verify=args.artd_verify, core=args.core_admission, component=args.catalog_component, setup=args.prepare_user, visual_window=args.visual_window, vold=args.vold, netd=args.netd, connectivity_service=args.connectivity_service, network_stats=args.network_stats, dnsresolver=args.dnsresolver)
