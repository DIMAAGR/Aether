"""Temporary Android adapter. Rust owns supervision and log retention."""
from pathlib import Path
import runpy
import sys
import os
import socket
from queue import Queue


def acquire_broker(endpoint, observers, phase):
    # The Core pins the profile, starts the evaluator and checks the replies.
    # Only the control endpoint leaves the Core.
    endpoint.settimeout(5)
    endpoint.sendall(phase)
    marker, fds, flags, _ = socket.recv_fds(endpoint, 1, 1)
    try:
        if marker != b"\x01" or len(fds) != 1 or flags & (socket.MSG_CTRUNC | socket.MSG_TRUNC):
            raise RuntimeError("missing private Binder control")
        control = socket.socket(fileno=fds[0])
        fds.clear()
        control.set_inheritable(False)
        observers.put(endpoint)
        return control
    finally:
        for fd in fds:
            os.close(fd)


def broker_request(observers):
    control = observers.get_nowait()

    def acquire(phase):
        nonlocal control
        if control is None:
            raise RuntimeError("Binder broker already requested")
        endpoint, control = control, None
        try:
            return acquire_broker(endpoint, observers, phase)
        except BaseException:
            endpoint.close()
            raise

    return acquire


def failure_summary(error):
    # ExitStack can raise a second exception while unwinding. Preserve both
    # causes without emitting a traceback or unbounded guest transcripts.
    chain = []
    while error is not None and len(chain) < 5:
        reason = "".join(c for c in str(error)[:256] if c.isprintable())
        chain.append(f"{type(error).__name__} {reason}")
        error = error.__cause__ or (None if error.__suppress_context__ else error.__context__)
    return " -> ".join(reversed(chain))


def app_script(value):
    """Build 42: refuse a malformed scripted battery before any boot. The
    presenter parses the steps; here only the file itself is checked."""
    if value is None:
        return
    path = Path(value)
    if (not path.is_absolute() or path.is_symlink() or not path.is_file()
            or path.stat().st_size > 65536):
        raise RuntimeError("invalid app script")


def main():
    driver, presenter = sys.argv[1:3]
    observers = Queue()
    for number in sys.argv[3:6]:
        endpoint = socket.socket(fileno=int(number))
        endpoint.set_inheritable(False)
        observers.put(endpoint)
    # Keep the Core's open description alive through ExitStack teardown.
    # Never unlock it here or let another executable inherit the lease.
    volume_fd, data_dev, data_ino = map(int, sys.argv[6:9])
    os.set_inheritable(volume_fd, False)
    del sys.argv[1:9]
    if not all(Path(path).is_absolute() and Path(path).is_file() for path in (driver, presenter)):
        raise RuntimeError("missing prebuilt host")
    session = runpy.run_path(str(Path(__file__).with_name("session.py")), init_globals={
        "HOSTED": (driver, presenter), "OBSERVERS": observers,
        "ACQUIRE_BROKER": broker_request(observers),
        "VOLUME_LEASE": (volume_fd, data_dev, data_ino),
    })
    parser, args = session["parse_profile"]()
    if (not args.user_store or not args.persistent_data or not args.system_server_bootstrap or not args.install_activity
            or args.install_activity[1] not in session["VISUAL_FILES"] or not args.keystore
            or args.artd_verify or args.launch_mode not in ("hosted", "direct")):
        parser.error("unsupported hosted profile")
    app_script(os.environ.get("AETHER_TEST_APP_SCRIPT"))
    session["bootstrap"](parser, args, driver)

if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        sys.exit(f"aether run: {failure_summary(error)}")
