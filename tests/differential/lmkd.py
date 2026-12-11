#!/usr/bin/env python3
"""Compare the lmkd of a session with the original one of Android 15 r1.

The same guest program speaks to both. On the reference, a private copy of the
original lmkd feels the pressure of a small memory group. On Aether, a script
gives the pressure level. Neither host runs out of memory.
"""
import argparse
from contextlib import ExitStack, contextmanager
import ctypes
import os
from pathlib import Path
import runpy
import select
import socket
import struct
import subprocess
import threading
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SESSION = runpy.run_path(str(HERE / "binder-domain.py"))
BENCH = runpy.run_path(str(HERE / "art-high-heap-bench.py"))
EXPECTED = HERE / "lmkd.expected"
BUILD = ROOT / "target/differential/aet-122"
GUEST = "/data/local/tmp/aether-diff"
SOCKET = "/dev/socket/lmkd"
STALL = "persist.device_config.lmkd_native.psi_complete_stall_ms"

TARGET, PRIORITY, REMOVE, PURGE, KILL_COUNT, SUBSCRIBE, KILLED, UPDATE, STATISTICS, START, BOOT, PRIORITIES = range(12)
EVENT_KILL, EVENT_STATISTICS = range(2)
EACCES, ECONNREFUSED = 13, 111
# Long enough for the reference to feel the pressure, which comes in waves.
KILL_TIMEOUT = 60
QUIET = 2


def build():
    BUILD.mkdir(parents=True, exist_ok=True)
    for name in ("probe", "reference"):
        subprocess.run(["/bin/sh", "-ec", """
. tests/fixtures/ndk.sh
"$ndk_bin/clang" --target="aarch64-linux-android$API_LEVEL" -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 "$1" -o "$2"
""", "build-lmkd-probe", ROOT / f"tests/fixtures/lmkd-probe/{name}.c", BUILD / f"lmkd-{name}"],
                       cwd=ROOT, check=True)


class Program:
    """A process that answers lines on its output to lines on its input."""

    def __init__(self, command, descriptors=(), errors=None):
        self.child = subprocess.Popen(command, pass_fds=tuple(descriptors), cwd=ROOT, stderr=errors,
                                      stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.pending = b""

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if self.child.poll() is None:
            self.child.kill()
            self.child.wait(timeout=5)

    def line(self, timeout=20):
        deadline = time.monotonic() + timeout
        while b"\n" not in self.pending:
            ready, _, _ = select.select([self.child.stdout], [], [], max(0, deadline - time.monotonic()))
            data = os.read(self.child.stdout.fileno(), 4096) if ready else b""
            if not data:
                raise RuntimeError(f"no answer from {self.child.args}, exit={self.child.poll()}")
            self.pending += data
        line, self.pending = self.pending.split(b"\n", 1)
        return line.decode(errors="replace").strip()

    def start(self):
        """The PID, or the error the guest got instead."""
        while True:
            word, _, value = self.line().partition(" ")
            if word in ("ready", "refused"):
                self.pid = int(value)
                return word

    def ask(self, text, timeout=20):
        self.child.stdin.write(text.encode() + b"\n")
        self.child.stdin.flush()
        return self.line(timeout)

    def finish(self):
        """Ask the program to end, and wait for it."""
        self.child.stdin.close()
        self.child.wait(timeout=10)

    def died(self, timeout=10):
        try:
            return self.child.wait(timeout=timeout) != 0
        except subprocess.TimeoutExpired:
            return False


class Client(Program):
    def send(self, *values):
        self.send_raw(struct.pack(f">{len(values)}i", *values))

    def send_raw(self, packet):
        answer = self.ask("send " + packet.hex())
        if answer != f"sent {len(packet)}":
            raise RuntimeError(f"the packet was not sent: {answer}")

    def receive(self, timeout):
        """A packet, None when nothing came, or b"" when the service left."""
        answer = self.ask(f"recv {int(timeout * 1000)}", timeout + 20)
        if answer in ("none", "closed"):
            return None if answer == "none" else b""
        word, _, data = answer.partition(" ")
        if word != "recv":
            raise RuntimeError(f"unexpected answer {answer!r}")
        return bytes.fromhex(data)

    def alive(self):
        """Wait until the service is done with what was sent so far."""
        self.send(KILL_COUNT, 0, 1000)
        answer = self.receive(5)
        if not answer or answer[:4] != struct.pack(">i", KILL_COUNT):
            raise RuntimeError(f"the service did not answer: {answer}")


class Reference:
    """The original lmkd, over a socket of its own, on the reference Android."""

    def __init__(self, stack):
        self.stack = stack
        subprocess.run([HERE / "reference.sh", "check"], check=True, timeout=60)
        self.device = BENCH["Device"]()
        if self.device.shell("id -u").strip() != "0":
            raise RuntimeError("the reference needs root: run adb root")
        self.device.shell(f"mkdir -p {GUEST}")
        for name in ("probe", "reference"):
            self.device.push(BUILD / f"lmkd-{name}", f"{GUEST}/lmkd-{name}")
        self.start()
        stack.callback(self.stop)

    def program(self, kind, *arguments):
        program = self.stack.enter_context(kind([*self.device.adb, "shell", "-T", *arguments]))
        return program, program.start()

    def start(self):
        old = self.device.shell(f"getprop {STALL}").strip()
        # It only reads this now. The one of the system gets its value back.
        self.device.shell(f"setprop {STALL} 1")
        try:
            self.service, _ = self.program(Program, f"{GUEST}/lmkd-reference", "serve")
            client = self.client()
            client.alive()
            # Its place is for the case.
            client.finish()
            time.sleep(0.5)
        finally:
            self.device.shell(f"setprop {STALL} '{old}'")

    def stop(self):
        self.device.shell(f"kill -9 {self.service.pid}", check=False)
        self.service.died()

    def client(self):
        # The socket stays in the mount namespace of the service.
        client, answer = self.program(Client, f"{GUEST}/lmkd-probe", "client",
                                      f"/proc/{self.service.pid}/root{SOCKET}")
        if answer != "ready":
            raise RuntimeError(f"connection refused: {client.pid}")
        return client

    def refused(self, role):
        # The socket of the system carries the label the policy protects.
        client, answer = self.program(Client, "runcon", f"u:r:{role}:s0", "/system/bin/sh", "-c",
                                      f"'{GUEST}/lmkd-probe client {SOCKET}'")
        return client.pid if answer == "refused" else None

    def idle(self, size):
        program, _ = self.program(Program, f"{GUEST}/lmkd-probe", "idle", str(size))
        return program

    @contextmanager
    def pressure(self):
        group = "/dev/memcg/aether-lmkd"
        data = f"{GUEST}/lmkd-pressure"
        program, answer = self.program(Program, f"{GUEST}/lmkd-reference", "squeeze", group, data)
        try:
            if answer != "ready":
                raise RuntimeError("no pressure on the reference")
            yield
        finally:
            program.finish()
            self.device.shell(f"rmdir {group}; rm -f {data}")

    def restart(self):
        self.stop()
        self.start()


class Aether:
    """A session with an lmkd whose pressure level comes from a script."""

    CRITICAL = b"\x02"

    def __init__(self, stack, logs, budget=(0, 1 << 62, 0), scripted=True):
        logs.mkdir(parents=True)
        self.stack, self.logs, self.budget, self.scripted = stack, logs, budget, scripted
        self.driver = BENCH["driver"]()
        roles = ["lmkd"] * 3 + ["system_server"] * 12 + ["shell"] * 12
        self.broker, channels, _ = SESSION["domain"](self.driver, roles, logs, stack)
        self.channels = {}
        for role, channel in zip(roles, channels):
            self.channels.setdefault(role, []).append(channel)
        self.count = 0
        self.start()

    def start(self):
        script = None
        if self.scripted:
            self.script, script = [self.stack.enter_context(end) for end in socket.socketpair()]
            self.script.settimeout(10)
        self.service = SESSION["start_lmkd"](self.driver, self.logs, self.stack, self.channels["lmkd"].pop(),
                                             script=script, budget=self.budget)

    def program(self, kind, role, *arguments):
        channel = self.channels[role].pop()
        self.count += 1
        fd = channel.fileno()
        errors = self.stack.enter_context((self.logs / f"guest-{self.count}.stderr").open("wb"))
        program = self.stack.enter_context(kind(
            [self.driver, "linux-launch", "lmkd-probe", "--no-trace", str(fd), role, *arguments], [fd], errors))
        channel.close()
        return program, program.start()

    def client(self):
        client, answer = self.program(Client, "system_server", "client", SOCKET)
        if answer != "ready":
            raise RuntimeError(f"connection refused: {client.pid}")
        return client

    def refused(self, role):
        client, answer = self.program(Client, role, "client", SOCKET)
        return client.pid if answer == "refused" else None

    def idle(self, size):
        return self.program(Program, "shell", "idle", str(size))[0]

    def decide(self, level):
        """One decision at a level. Whether a process was ended."""
        self.script.sendall(bytes([level]))
        return self.script.recv(1) == b"\x01"

    @contextmanager
    def pressure(self):
        done = threading.Event()

        def keep():
            while not done.wait(0.15):
                self.decide(2)

        thread = threading.Thread(target=keep)
        thread.start()
        try:
            yield
        finally:
            done.set()
            thread.join()

    def stop(self):
        self.service.kill()
        SESSION["check_status"](self.service, -9, "lmkd")

    def restart(self):
        self.stop()
        self.start()

    def ended(self):
        return [line for line in (self.logs / "lmkd.stderr").read_text().splitlines() if "ended '" in line]


class Case:
    """The processes of one case, and the lines both systems must agree on."""

    def __init__(self, system, transcript, name):
        self.system, self.transcript, self.names = system, transcript, {}
        self.transcript.append(f"[{name}]")

    def note(self, text):
        self.transcript.append(text)

    def process(self, name, size=1):
        program = self.system.idle(size)
        self.names[program.pid] = name
        return program

    def describe(self, packet):
        if packet is None:
            return "nothing"
        if not packet:
            return "closed"
        values = struct.unpack(f">{len(packet) // 4}i", packet[:len(packet) // 4 * 4])
        if values[0] == STATISTICS:
            # One word and six 64-bit values come before these.
            uid, adj, min_adj = values[13:16]
            return f"statistics: uid {uid} priority {adj} from {min_adj}"
        if values[0] == KILLED:
            return f"killed {self.names.get(values[1], '?')} uid {values[2]}"
        label = {KILL_COUNT: "kill count", UPDATE: "properties", BOOT: "boot completed"}[values[0]]
        return f"{label} {' '.join(map(str, values[1:]))}"

    def answer(self, who, client, timeout=5):
        self.note(f"{who}: {self.describe(client.receive(timeout))}")

    def count(self, client, low, high):
        client.send(KILL_COUNT, low, high)
        self.note(f"{low}..{high}: {self.describe(client.receive(5))}")

    def follow(self, who, client, until):
        """Note the events of a client up to the death of a process."""
        while True:
            packet = client.receive(KILL_TIMEOUT)
            self.answer_packet(who, packet)
            if not packet or self.describe(packet).startswith(f"killed {until} "):
                return

    def answer_packet(self, who, packet):
        self.note(f"{who}: {self.describe(packet)}")

    def survivors(self, programs):
        self.note("alive: " + " ".join(name for name, program in programs.items()
                                       if program.child.poll() is None))


def protocol(case):
    client = case.system.client()
    case.count(client, 0, 1000)
    case.count(client, 1000, 0)
    case.count(client, 1001, 1001)
    client.send(UPDATE)
    case.answer("update", client)
    process = case.process("a")
    ignored = {
        "half a word": b"\x00\x00",
        "a word and a half": struct.pack(">ih", KILL_COUNT, 0),
        "unknown command": struct.pack(">i", 99),
        "negative command": struct.pack(">i", -1),
        "kill count without limits": struct.pack(">i", KILL_COUNT),
        "kill count of one limit": struct.pack(">ii", KILL_COUNT, 0),
        "kill count of three limits": struct.pack(">iiii", KILL_COUNT, 0, 1000, 0),
        "removal of nothing": struct.pack(">i", REMOVE),
        "purge with an argument": struct.pack(">ii", PURGE, 0),
        "update with an argument": struct.pack(">ii", UPDATE, 0),
        "unknown event": struct.pack(">ii", SUBSCRIBE, 2),
        "negative event": struct.pack(">ii", SUBSCRIBE, -1),
        "half a target": struct.pack(">ii", TARGET, 1),
        "priority of two fields": struct.pack(">iii", PRIORITY, process.pid, 0),
        "priority too high": struct.pack(">iiii", PRIORITY, process.pid, 0, 1001),
        "priority too low": struct.pack(">iiii", PRIORITY, process.pid, 0, -1001),
        "unknown process type": struct.pack(">iiiii", PRIORITY, process.pid, 0, 0, 2),
        "priorities of three fields": struct.pack(">iiii", PRIORITIES, process.pid, 0, 0),
        "notification sent by a client": struct.pack(">iii", KILLED, process.pid, 0),
        "process never registered": struct.pack(">ii", REMOVE, process.pid),
        "process that does not exist": struct.pack(">iiii", PRIORITY, 0x3fffffff, 0, 900),
    }
    for name, packet in ignored.items():
        client.send_raw(packet)
        case.count(client, 0, 1000)
        case.note(f"{name}: answered")
    # What comes after the longest command is lost.
    client.send(KILL_COUNT, 0, 1000, *[0] * 10)
    case.count(client, 0, 1000)
    case.answer("silence", client, 0.5)
    case.survivors({"a": process})


def selection(case):
    sizes = {"late": 1, "early": 1, "highest": 1, "light": 1, "heavy": 24, "foreground": 1,
             "persistent": 1, "removed": 1, "batch": 1, "last": 1}
    programs = {name: case.process(name, size) for name, size in sizes.items()}
    client, watcher, quiet = [case.system.client() for _ in range(3)]
    client.send(SUBSCRIBE, EVENT_KILL)
    client.send(SUBSCRIBE, EVENT_STATISTICS)
    watcher.send(SUBSCRIBE, EVENT_KILL)
    uids = {name: 10000 + index for index, name in enumerate(sizes)}

    def prioritize(name, adj):
        client.send(PRIORITY, programs[name].pid, uids[name], adj)

    for name, adj in (("late", 900), ("early", 900), ("highest", 950), ("removed", 1000),
                      ("light", 200), ("heavy", 200), ("foreground", 100), ("persistent", -800), ("last", 0)):
        prioritize(name, adj)
    # The process goes back to the end of the line of its priority.
    prioritize("late", 900)
    # It came in with another priority, and the UID of the first one counts.
    client.send(PRIORITIES, programs["batch"].pid, uids["batch"], 1000, 0,
                programs["foreground"].pid, 1, 50, 0)
    prioritize("batch", 700)
    client.send(REMOVE, programs["removed"].pid)
    client.alive()
    with case.system.pressure():
        case.follow("client", client, "last")
        case.follow("watcher", watcher, "last")
        case.answer("client", client, QUIET)
    case.answer("quiet", quiet, 0.5)
    time.sleep(0.5)
    case.survivors(programs)
    for low, high in ((0, 1000), (900, 1000), (901, 949), (0, 200), (-1000, -1), (1001, 1001)):
        case.count(client, low, high)


def claims(case):
    programs = {name: case.process(name) for name in ("first", "second", "theirs", "inherited", "control")}
    owner, other = case.system.client(), case.system.client()
    other.send(SUBSCRIBE, EVENT_KILL)
    for name, adj in (("first", 900), ("second", 800), ("inherited", 1000), ("control", 0)):
        owner.send(PRIORITY, programs[name].pid, 1, adj)
    owner.alive()
    # Only the client that registered a process may touch it.
    other.send(PRIORITY, programs["first"].pid, 2, -900)
    other.send(REMOVE, programs["second"].pid)
    other.send(PRIORITY, programs["theirs"].pid, 2, 850)
    other.send(PURGE)
    other.alive()
    owner.finish()
    # Until it leaves. Its processes stay, for the next client that asks.
    time.sleep(1)
    other.send(PRIORITY, programs["inherited"].pid, 2, -900)
    other.alive()
    with case.system.pressure():
        case.follow("other", other, "control")
    time.sleep(0.5)
    case.survivors(programs)


def connections(case):
    clients = [case.system.client() for _ in range(3)]
    for client in clients:
        client.alive()
    process = case.process("a")
    clients[0].send(PRIORITY, process.pid, 7, 900)
    clients[0].send(SUBSCRIBE, EVENT_KILL)
    clients[0].alive()
    fourth = case.system.client()
    fourth.alive()
    for index, client in enumerate(clients):
        case.answer(f"client {index + 1}", client)
    # The process is still registered, and the subscription is not.
    fourth.send(SUBSCRIBE, EVENT_KILL)
    fourth.alive()
    with case.system.pressure():
        case.follow("fourth", fourth, "a")


def recovery(case):
    programs = {name: case.process(name) for name in ("ended", "forgotten", "again")}
    client = case.system.client()
    for name, adj in (("ended", 1000), ("again", 900)):
        client.send(PRIORITY, programs[name].pid, 3, adj)
    client.send(SUBSCRIBE, EVENT_KILL)
    client.alive()
    programs["ended"].finish()
    with case.system.pressure():
        # A dead process is not a victim.
        case.follow("client", client, "again")
    case.count(client, 0, 1000)

    programs["again"] = case.process("again")
    for name in ("forgotten", "again"):
        client.send(PRIORITY, programs[name].pid, 3, 900)
    client.alive()
    case.system.stop()
    case.answer("client", client)
    case.system.start()
    client = case.system.client()
    # The new service starts with nothing.
    case.count(client, 0, 1000)
    client.send(SUBSCRIBE, EVENT_KILL)
    client.send(PRIORITY, programs["again"].pid, 3, 0)
    client.alive()
    with case.system.pressure():
        case.follow("client", client, "again")
    time.sleep(0.5)
    case.survivors({name: programs[name] for name in ("forgotten", "again")})


def access(case):
    case.note(f"shell: error {case.system.refused('shell')}")


CASES = (protocol, selection, claims, connections, recovery, access)


# What follows has no counterpart on Linux: the limits of a session, and the
# policy over the memory of Darwin.
MIB = 1 << 20
ANY = 1 << 62
NORMAL, WARNING, CRITICAL = range(3)


def require(condition, text):
    if not condition:
        raise RuntimeError(text)


def boundaries(stack, logs):
    system, other = Aether(stack, logs / "session"), Aether(stack, logs / "other")
    outsider = stack.enter_context(Program(["/bin/cat"]))
    neighbor, control = other.idle(1), system.idle(1)
    outside = [1, os.getpid(), outsider.child.pid, neighbor.pid, system.service.pid, system.broker.pid]
    client = system.client()
    client.send(SUBSCRIBE, EVENT_KILL)
    for pid in outside:
        client.send(PRIORITY, pid, 0, 1000)
    client.send(PRIORITY, control.pid, 5, 0)
    client.alive()
    with system.pressure():
        require(client.receive(10) == struct.pack(">iii", KILLED, control.pid, 5), "the control was not ended")
        require(client.receive(QUIET) is None, "more than the control was ended")
    for program in (outsider, neighbor, system.service, other.service, system.broker):
        require(getattr(program, "child", program).poll() is None, f"{program} did not survive")
    refused = (logs / "session/lmkd.stderr").read_text()
    for pid in outside:
        require(f"{pid} is not a process of the session" in refused, f"{pid} was admitted")
    # A session has one lmkd, and only its own role may become it.
    for role, name in (("lmkd", "second"), ("shell", "impostor")):
        channel = system.channels[role].pop()
        args = [system.driver, "lmkd", str(channel.fileno()), "-", "-", "-"]
        worker = stack.enter_context(SESSION["process"](args, [channel.fileno()], logs / "session", name))
        channel.close()
        SESSION["check_status"](worker, 1, f"{name} lmkd")
    client.alive()
    # The service leaves with its session.
    system.broker.kill()
    SESSION["check_status"](system.service, 0, "lmkd after its session")
    require(other.service.poll() is None, "the lmkd of the other session left too")
    print("boundaries: only processes of the session, one lmkd, and it ends with the session")


def policy(stack, logs):
    def session(name, budget, size=1):
        system = Aether(stack, logs / name, budget)
        background, visible = system.idle(size), system.idle(1)
        client = system.client()
        client.send(PRIORITY, background.pid, 1, 900)
        client.send(PRIORITY, visible.pid, 2, 100)
        client.alive()

        def after(*levels):
            """The processes left after each level, B for the background one."""
            left = []
            for level in levels:
                system.decide(level)
                time.sleep(0.5)
                left.append("".join(name for name, program in (("B", background), ("V", visible))
                                    if program.child.poll() is None))
            return " ".join(left)

        return after

    def expect(name, observed, expected):
        require(observed == expected, f"{name}: expected {expected!r}, observed {observed!r}")
        print(f"policy: {name}: {observed}")

    steps = (NORMAL, WARNING, WARNING, CRITICAL, CRITICAL)
    expect("the host decides", session("host", (0, ANY, 0))(*steps), "BV V V  ")
    expect("a session within its floor", session("floor", (ANY, ANY, 0))(*steps), "BV BV BV V V")
    expect("a session over its limit", session("limit", (ANY, 0, 0))(*steps), "V V V V V")
    expect("little to gain", session("reclaim", (0, ANY, ANY))(*steps), "BV BV BV V ")
    # The same pressure reaches the session that uses more, and spares the other.
    budget = (192 * MIB, ANY, 0)
    large, small = session("large", budget, 256), session("small", budget)
    expect("the large session", large(WARNING), "V")
    expect("the small session", small(WARNING), "BV")


def host(stack, logs):
    """The monitors of Darwin, without a script."""
    spared = Aether(stack, logs / "spared", (ANY, ANY, 0), scripted=False)
    system = Aether(stack, logs / "limit", (ANY, 0, 0), scripted=False)
    watched = []
    for session in (spared, system):
        client = session.client()
        client.send(SUBSCRIBE, EVENT_KILL)
        programs = [session.idle(1) for _ in range(3)]
        for program, adj in zip(programs, (900, 900, 100)):
            client.send(PRIORITY, program.pid, 1, adj)
        watched.append((client, programs))
    client, programs = watched[1]
    times = []
    for program in programs[:2]:
        require(client.receive(10) == struct.pack(">iii", KILLED, program.pid, 1), "unexpected victim")
        times.append(time.monotonic())
    require(client.receive(3) is None and programs[2].child.poll() is None, "the visible process was ended")
    require(times[1] - times[0] > 0.9, "the second process did not wait for the memory of the first")
    level = ctypes.c_uint32()
    size = ctypes.c_size_t(4)
    ctypes.CDLL(None).sysctlbyname(b"kern.memorystatus_vm_pressure_level", ctypes.byref(level),
                                   ctypes.byref(size), None, ctypes.c_size_t(0))
    if level.value == 4:
        print("host: this Mac is in critical pressure, which the spared session also feels")
    else:
        require(watched[0][0].receive(6) is None, "a session without pressure lost a process")
    print(f"host: a session over its limit gave back its background processes, {times[1] - times[0]:.1f} s apart")


def transcript(system):
    """Run every case, each over an lmkd of its own."""
    lines = []
    for case in CASES:
        with ExitStack() as stack:
            case(Case(system(stack, case.__name__), lines, case.__name__))
        print("\n".join(lines[lines.index(f"[{case.__name__}]"):]), flush=True)
    return lines


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--logs", required=True, type=Path)
    parser.add_argument("--capture", action="store_true",
                        help="run the cases on the reference Android and keep what it answers")
    args = parser.parse_args()
    logs = args.logs.resolve()
    logs.mkdir(parents=True)
    build()
    if args.capture:
        lines = transcript(lambda stack, _: Reference(stack))
        EXPECTED.write_text("\n".join(lines) + "\n")
        print(f"reference: {len(lines)} lines in {EXPECTED}")
        return
    lines = transcript(lambda stack, name: Aether(stack, logs / name))
    (logs / "observed").write_text("\n".join(lines) + "\n")
    if lines != EXPECTED.read_text().splitlines():
        subprocess.run(["diff", "-u", EXPECTED, logs / "observed"])
        raise SystemExit("the session lmkd differs from the reference")
    print(f"lmkd: {len(lines)} lines match the original service")
    for case in (boundaries, policy, host):
        with ExitStack() as stack:
            (logs / case.__name__).mkdir()
            case(stack, logs / case.__name__)


if __name__ == "__main__":
    main()
