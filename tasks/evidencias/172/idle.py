"""Wait until nobody has used the Mac for a while. A test window takes focus."""
import contextlib
import fcntl
import re
import subprocess
import time


def wait_idle(seconds, patience):
    limit = time.monotonic() + patience
    while True:
        text = subprocess.run(["ioreg", "-c", "IOHIDSystem", "-r", "-d", "1"], capture_output=True, text=True, check=True).stdout
        if int(re.search(r'"HIDIdleTime" = (\d+)', text)[1]) >= seconds * 1e9:
            return
        if time.monotonic() > limit:
            raise SystemExit("the Mac stayed in use")
        time.sleep(2)


@contextlib.contextmanager
def window(seconds, patience):
    """Own the focus of this Mac for one launch, across checkouts."""
    with open("/private/tmp/aether-window.lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        wait_idle(seconds, patience)
        yield
