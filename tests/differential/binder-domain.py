#!/usr/bin/env python3
"""Exercise one supervised Binder context across three isolated workers."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack, contextmanager
import os
from pathlib import Path
import runpy
import socket
import subprocess
from threading import Barrier
import time

HERE = Path(__file__).resolve().parent
LOCAL = runpy.run_path(str(HERE / "binder-policy.py"))
ROOT = LOCAL["ROOT"]


@contextmanager
def process(command, descriptors, logs, name):
    with (logs / f"{name}.stdout").open("wb") as out, (logs / f"{name}.stderr").open("wb") as err:
        with subprocess.Popen(command, pass_fds=tuple(descriptors), cwd=ROOT, stdin=subprocess.PIPE,
                              stdout=out, stderr=err) as child:
            try:
                yield child
            finally:
                if child.poll() is None:
                    child.kill()
                    child.wait(timeout=3)


def await_line(worker, path, expected):
    deadline = time.monotonic() + 12
    with path.open("r") as log:
        while time.monotonic() < deadline:
            if any(expected in line for line in log):
                return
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


def domain(driver, roles, logs, stack, manager_notify=False):
    policy, _ = stack.enter_context(LOCAL["authority"]())
    pairs = [socket.socketpair() for _ in roles]
    for server, client in pairs:
        stack.enter_context(server)
        stack.enter_context(client)
    boundaries = [server.fileno() for server, _ in pairs]
    policy_fd = policy.fileno()
    args = [driver, "binder-domain", str(policy_fd)]
    participants = [f"{fd}:{role}" for fd, role in zip(boundaries, roles)]
    notification = None
    extra = []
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
    if manager_notify:
        writer.close()
    policy.close()
    for endpoint, _ in pairs:
        endpoint.close()
    return broker, [client for _, client in pairs], notification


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


def manager_probe(driver, logs, lookup):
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
            stage = "manager-lookup" if lookup else "manager-ping"
            args, fds = command(driver, endpoint, "shell", stage)
            peer = stack.enter_context(process(args, fds, logs, f"client-{label}"))
            endpoint.close()
            check_status(peer, 0, f"manager ping client {label}")
            expected = ("binder-uapi: checkService absent=null manager=handle ping=ok" if lookup
                        else "binder-uapi: original manager ping=ok")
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--logs", required=True, type=Path)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--parcels", action="store_true")
    modes.add_argument("--manager-ping", action="store_true")
    modes.add_argument("--manager-lookup", action="store_true")
    modes.add_argument("--transfer", action="store_true")
    modes.add_argument("--oneway", action="store_true")
    modes.add_argument("--callback", action="store_true")
    modes.add_argument("--registered-service", action="store_true")
    modes.add_argument("--files", action="store_true")
    args = parser.parse_args()
    driver = runpy.run_path(str(HERE / "art-high-heap-bench.py"))["driver"]()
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
    if args.files:
        binder_files(driver, args.logs / "accept", True)
        binder_files(driver, args.logs / "reject", False)
        return
    LOCAL["prepare_status"]()
    if args.registered_service:
        registered_service(driver, args.logs / "normal", False)
        registered_service(driver, args.logs / "abrupt", True)
        return
    if args.manager_ping or args.manager_lookup:
        manager_probe(driver, args.logs, args.manager_lookup)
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
