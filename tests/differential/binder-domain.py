#!/usr/bin/env python3
"""Differential entry point. Hosted sessions use the private Core entry."""
from pathlib import Path
import runpy

_session = runpy.run_path(str(Path(__file__).resolve().parents[2] / "tools/android_session/session.py"))
globals().update({key: value for key, value in _session.items() if not key.startswith("__")})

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



def property_power_denial(driver, logs, artifacts):
    """Own LAB property broker with only ServiceManager and a Shell client."""
    logs = logs.resolve()
    logs.mkdir(parents=True)
    snapshot = logs / "session"
    ARTIFACTS["clone"](ROOT / "target/differential/aet-029/property-snapshot", snapshot)
    areas = stage_readiness_areas(snapshot, artifacts)
    ready_area = areas / "u:object_r:servicemanager_prop:s0"
    serial_area = areas / "properties_serial"
    power_area = areas / "u:object_r:powerctl_prop:s0"
    empty = bytearray(128 * 1024)
    struct.pack_into("<IIII", empty, 0, 20 + 92, 0, 0x504F5250, 0xFC6ED0AB)
    with power_area.open("xb") as stream:
        stream.write(empty)
    (snapshot / "mutable-properties.txt").write_text("/dev/__properties__/u:object_r:powerctl_prop:s0\n")
    env = dict(os.environ, AETHER_TEST_SESSION_PROPERTIES=str(snapshot))
    with ExitStack() as stack:
        address, property_manager = [stack.enter_context(end) for end in socket.socketpair()]
        shell_peer, shell_client = [stack.enter_context(end) for end in socket.socketpair()]
        with ready_area.open("r+b") as context, serial_area.open("r+b") as serial:
            broker, (owner,), notify = domain(driver, ("servicemanager",), logs, stack, manager_notify=True,
                readiness=(address, context, serial), properties=(areas, [(shell_peer, "shell")], None))
        address.close()
        shell_peer.close()
        fds = (owner.fileno(), notify.fileno(), property_manager.fileno())
        manager = stack.enter_context(process([driver, "linux-launch", "binder-service-manager", "remote", *map(str, fds)],
                                              fds, logs, "manager", env))
        owner.close()
        notify.close()
        property_manager.close()
        deadline = time.monotonic() + 12
        while property_value(ready_area.read_bytes(), b"servicemanager.ready") != b"true":
            if manager.poll() is not None or broker.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError("ServiceManager did not publish readiness")
            time.sleep(0.005)
        before = power_area.read_bytes()
        if before != empty:
            raise RuntimeError("private power area unexpectedly changed")
        fd = shell_client.fileno()
        shell = stack.enter_context(process([driver, "linux-launch", "session-power-denial", str(fd)],
                                            [fd], logs, "shell-power", env))
        shell_client.close()
        check_status(shell, 0, "live Shell power command denial")
        if (logs / "shell-power.stdout").read_text().splitlines().count("property power denial: status=0x24 after=0") != 1:
            raise RuntimeError("missing Shell denial witness")
        if power_area.read_bytes() != before or manager.poll() is not None:
            raise RuntimeError("power publication or manager loss")
        manager.terminate()
        check_status(manager, -15, "owned manager retirement")
        check_status(broker, 0, "property authority retirement")
    print("Shell power command refused, own area byte-identical, manager and authority collected")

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


def main():
    parser, args = parse_profile()
    if args.reference_properties:
        reference_properties(args.logs)
        return
    jni_inventory = os.getenv("AETHER_TEST_OWN_JNI_INVENTORY") == "1"
    if jni_inventory:
        pins = {name: digest for digest, name in map(str.split,
                (ROOT / "tests/fixtures/activity-probe-denials/sha256.lock").read_text().splitlines())}
        owned = ROOT / "target/differential/aet169-denials-interrupt-volume-20261221-090615-e8cb76405d"
        if (not args.launch_activity or args.launch_activity[1] != pins["signed"]
                or args.launch_mode != "direct" or not args.reopen_users or args.prepare_user
                or args.keystore != "reopen" or not args.user_store
                or args.user_store.resolve() != owned.resolve()
                or os.getenv("AETHER_TEST_OWN_SHUTDOWN_INTERRUPT") == "1"):
            parser.error("JNI inventory requires the own warmed denial fixture")
    driver = runpy.run_path(str(HERE / "art-high-heap-bench.py"))["driver"](
        keystore=bool(args.keystore),
        recovery_fault=args.prepare_user and os.getenv("AETHER_TEST_RECOVERY_FAULT") == "1",
        diagnostics=bool(args.property_power_denial) or jni_inventory
        or os.getenv("AETHER_TEST_OWN_SHUTDOWN_INTERRUPT") == "1")
    if args.property_power_denial:
        property_power_denial(driver, args.logs, args.property_power_denial)
        return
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
        bootstrap(parser, args, driver)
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
