"""Experimental App Sandbox for the actual signed Activity Probe's ART worker."""
import fcntl
import os
from pathlib import Path
import plistlib
import runpy
import socket
import time
import tempfile

PROFILE = runpy.run_path(str(Path(__file__).with_name("runner_profile.py")))
ROOT = PROFILE["ROOT"]
identity = runpy.run_path(str(ROOT / "tests/differential/host/hosted_inode.py"))["inode_identity"]


def prepare(stack, driver, framework, profile, clone_file):
    tmp = Path(stack.enter_context(tempfile.TemporaryDirectory(dir="/private/tmp", prefix="aet038-")))
    outside = tmp / "outside"
    outside.write_bytes(b"A")
    link = tmp / "indirect"
    link.symlink_to(outside)
    policy = tmp / "sandbox.plist"
    policy.write_bytes(plistlib.dumps({PROFILE["SANDBOX"]: True}))
    worker, inside, _ = PROFILE["bundle"](tmp, "hosted", driver, outside, policy,
                                            policy, hardened=False)
    assets = inside.parent

    def clone(source, relative):
        target = assets / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        clone_file(source, target, allow_copy=False)
        return str(target)

    for name in ("art/upstream/linker64", "bionic/files/manifest.txt", "framework-probe",
                 "managed-probes/binder/files/manifest.txt", "network-stats/libservice-connectivity.so"):
        path = Path("target/differential") / name
        clone(ROOT / path, path)
    for name in ("target/m05-gles/libGLES.so", "target/m05-mapper/mapper.aether.so"):
        clone(ROOT / name, name)
    # Canonical framework JNI integrations (android::runtime::HOST_DIRECTORY, AET-156).
    clone(ROOT / "target/android-runtime", "target/android-runtime")
    fonts = ROOT / "tests/differential/font-assets.lock"
    for digest in {row.split()[0] for row in fonts.read_text().splitlines()}:
        path = Path("target/store/sha256") / digest[:2] / digest
        clone(ROOT / path, path)
    staged = clone(framework, "framework")
    wm = str(assets / "WINDOW_MANAGER_PROFILE")
    for guest in (ROOT / "tests/differential/activity-hwui.lock").read_text().splitlines():
        name = Path(guest.lstrip("/"))
        if (profile / name).is_file():
            clone(profile / name, Path("WINDOW_MANAGER_PROFILE") / name)
    def launch(command, handles, env):
        start = time.monotonic()
        command[0] = worker
        command[5] = staged
        env["AETHER_TEST_WINDOW_MANAGER_PROFILE"] = wm
        for key in ("ANDROID_SNAPSHOT", "BOOT_ID", "ROLE_APEX"):
            name = "AETHER_TEST_" + key
            if name in env:
                env[name] = clone(env[name], key)
        for key in ("AETHER_TEST_PROBE_DATA", "AETHER_TEST_PROBE_DEVICE_DATA"):
            base = Path(env.pop(key))
            for name in ("cache", "code_cache"):
                # This profile publishes directory metadata only. Darwin
                # denies fgetxattr on external inherited directories. Clone
                # empty cache directories after admission, preserving the
                # Android xattr checked by publish_probe_cache in the worker.
                source = base / name
                if source.is_symlink() or any(source.iterdir()):
                    raise RuntimeError("sandbox requires empty private caches")
                projected = Path(clone(source, Path(key) / name))
                if any(projected.iterdir()) or identity(source) != identity(projected):
                    raise RuntimeError("cache projection mismatch")
                fd = os.open(projected, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
                stack.callback(os.close, fd)
                handles.append(fd)
                env[key + "_" + name] = str(fd)
        app = worker.parents[2]
        PROFILE["sign"](app, "dev.aether.aet037.resources-hosted", entitlements=policy)
        PROFILE["describe"]("hosted", app, worker, tmp, sandboxed=True)
        print(f"sandbox: staged and verified in {time.monotonic()-start:.3f}s", flush=True)
        excluded = fcntl.fcntl(handles[0], fcntl.F_DUPFD_CLOEXEC, 120)
        stack.callback(os.close, excluded)
        listener = stack.enter_context(socket.socket())
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        env.update(AETHER_DIFFERENTIAL_ROOT=str(assets), AETHER_TEST_OUTSIDE=str(tmp),
                   AETHER_TEST_EXCLUDED=str(excluded), AETHER_TEST_PORT=str(listener.getsockname()[1]))

    return launch
