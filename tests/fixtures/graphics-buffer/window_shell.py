#!/usr/bin/env python3
"""The Rust window against a false producer (AET-211, F2).

Usage: window_shell.py AETHER [CASE...]

Each case starts `AETHER __window` with the channel of a session, does one
thing to it and compares what the window sent, printed and returned. `locked`
needs a locked Mac and the cases after it an unlocked one. Those show a window
at the corner, without the keyboard, if AETHER was built with `counter-audit`.
"""
import _posixshmem, os, re, select, socket, struct, subprocess, sys, time

WIDTH, HEIGHT = 1080, 1728
FRAME = 1 << 61


def image():
    """A shared memory that its receiver can only read, as the Core makes it."""
    name = f"/aether-{os.getpid()}-{time.monotonic_ns() % 10**8}"
    writer = _posixshmem.shm_open(name, os.O_RDWR | os.O_CREAT | os.O_EXCL, 0o600)
    page = 16384
    size = (WIDTH * HEIGHT * 4 + page - 1) // page * page
    try:
        os.ftruncate(writer, size)
        reader = _posixshmem.shm_open(name, os.O_RDONLY, 0)
    finally:
        _posixshmem.shm_unlink(name)
        os.close(writer)
    return reader


class Window:
    def __init__(self, aether, arguments=None, inherit=True, **variables):
        self.core, other = socket.socketpair()
        fd = other.fileno()
        if inherit:
            os.set_inheritable(fd, True)
        words = arguments or [str(fd), "42", "Prova", "-1"]
        words = [str(fd) if word == "FD" else word for word in words]
        self.process = subprocess.Popen(
            [aether, "__window", *words],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            env={"AETHER_DOCK_CONTROL": "1", "AETHER_SCRIPT_ASIDE": "1", **variables}, pass_fds=[fd] if inherit else [])
        other.close()

    def ready(self):
        line = self.process.stdout.readline().decode()
        assert line.startswith("window backend=rust hidden_ms="), line
        return float(line.rsplit("=", 1)[1])

    def packet(self, number, producer=42, marker=1, files=None):
        opened = [image()] if files is None else files
        socket.send_fds(self.core, [bytes([marker])], opened)
        for fd in opened:
            os.close(fd)
        self.core.sendall(struct.pack("<Iq", producer, number))

    def message(self, seconds):
        if not select.select([self.core], [], [], seconds)[0]:
            return None
        data = self.core.recv(8)
        return struct.unpack("<Q", data)[0] if len(data) == 8 else data

    def leave(self):
        """The launcher is gone, so the window asks to close."""
        self.process.stdin.close()
        self.process.stdin = None

    def end(self, seconds=5):
        out, err = self.process.communicate(timeout=seconds)
        return self.process.returncode, out.decode(), err.decode()


def frame(number):
    return FRAME | WIDTH << 48 | HEIGHT << 32 | number


def expect(got, code, *lines):
    assert got[0] == code, got
    for line in lines:
        assert line in got[1] + got[2], got


def eof(aether):
    window = Window(aether)
    window.ready()
    window.core.close()
    expect(window.end(), 1, "presentation failed")


def packets(aether):
    for name, arguments in {
        "wrong process": dict(number=frame(1), producer=43),
        "number zero": dict(number=frame(0)),
        "no size": dict(number=FRAME | 1),
        "unknown marker": dict(number=frame(1), marker=9),
        "missing image": dict(number=frame(1), files=[]),
        "image that can be written": dict(number=frame(1), files=[os.open(os.devnull, os.O_RDWR)]),
    }.items():
        window = Window(aether)
        window.ready()
        window.packet(**arguments)
        code, out, err = window.end()
        assert code == 1 and "packet refused" in err and "window=" not in out, (name, code, out, err)


def arguments(aether):
    for words in (["FD", "42", "Prova"], ["2", "42", "Prova", "-1"], ["FD", "0", "Prova", "-1"],
                  ["FD", "42", "Prova", "x"]):
        expect(Window(aether, words).end(), 2, "refused arguments")
    expect(Window(aether, ["63", "42", "Prova", "-1"], inherit=False).end(), 2, "refused channel")
    expect(Window(aether, AETHER_DESKTOP_WINDOW="1x2x3").end(), 2, "refused arguments")


def is_locked():
    text = subprocess.run(["ioreg", "-n", "Root", "-d1", "-a"], capture_output=True, text=True).stdout
    return re.search(r"CGSSessionScreenIsLocked</key>\s*<true/>", text) is not None


def receipts(aether):
    """Each image has one receipt, after the one before it, and none is early."""
    if is_locked():
        return "the Mac is locked"
    window = Window(aether)
    window.ready()
    times = []
    for number in range(1, 61):
        start = time.monotonic()
        window.packet(frame(number))
        told = window.message(3)
        assert told == number, (number, told)
        times.append((time.monotonic() - start) * 1e3)
    window.leave()
    told = window.message(3)
    assert told == 1 << 63 | 9 << 32, told
    window.core.close()
    got = window.end()
    expect(got, 0, "window=", "revoked")
    shown = [float(line.split("time=")[1]) for line in got[1].splitlines() if line.startswith("presented=")]
    assert len(shown) == 60 and shown == sorted(set(shown)), got
    times.sort()
    print(f"image to receipt ms: median {times[30]:.1f} p95 {times[56]:.1f} max {times[59]:.1f}")


def order(aether):
    """A number that goes back, or an image before the receipt, ends it."""
    if is_locked():
        return "the Mac is locked"
    for numbers in ([5, 5], [5, 4]):
        window = Window(aether)
        window.ready()
        window.packet(frame(numbers[0]))
        assert window.message(3) == numbers[0]
        window.packet(frame(numbers[1]))
        expect(window.end(), 1, "presentation failed")
    window = Window(aether)
    window.ready()
    window.packet(frame(1))
    window.packet(frame(2))
    expect(window.end(), 1, "presentation failed")


def locked(aether):
    """Nobody sees the image, so no receipt leaves, however long it takes."""
    if not is_locked():
        return "the Mac is not locked"
    window = Window(aether)
    window.ready()
    window.packet(frame(1))
    got = window.message(0.5)
    assert got is None or got == b"", hex(got)
    window.leave()
    told = window.message(3)
    assert told == 1 << 63 | 12 << 32 | 1, told
    window.core.close()
    got = window.end()
    expect(got, 0, "window=", "revoked")
    assert "presented=" not in got[1], got


def close(aether):
    """The Dock closes a window that never got an image, when the Core leaves."""
    window = Window(aether)
    window.ready()
    window.process.stdin.write(b"\x01")
    window.process.stdin.flush()
    window.leave()
    time.sleep(0.3)
    assert window.process.poll() is None
    window.core.close()
    expect(window.end(), 1, "presentation failed")


CASES = {"eof": eof, "packets": packets, "arguments": arguments, "close": close,
         "locked": locked, "receipts": receipts, "order": order}

if __name__ == "__main__":
    failed = 0
    for name in sys.argv[2:] or CASES:
        try:
            skipped = CASES[name](sys.argv[1])
            print(f"SKIP {name}: {skipped}" if skipped else f"PASS {name}", flush=True)
        except (AssertionError, subprocess.TimeoutExpired, OSError) as error:
            failed += 1
            print(f"FAIL {name} {error!r}", flush=True)
    sys.exit(failed > 0)
