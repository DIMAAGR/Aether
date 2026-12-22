"""Tell which samples of a measurement ran beside a compiler. The rule never looks at the measured value."""
import contextlib
import subprocess
import time

NAMES = "cargo|rustc|swift-frontend|clang|clang\\+\\+|ld"


class Builds:
    def __init__(self, path, patience):
        self.path, self.limit = path, time.time() + patience

    def seen(self):
        return [int(line) for line in self.path.read_text().split()]

    def quiet(self):
        """Wait for two seconds without a compiler. Gives up at the patience of the run."""
        while any(moment >= time.time() - 3 for moment in self.seen()):
            if time.time() > self.limit:
                raise SystemExit("compilers kept running")
            time.sleep(0.5)
        return time.time()

    def beside(self, start):
        time.sleep(1.2)
        return any(moment >= int(start) for moment in self.seen())


@contextlib.contextmanager
def watch(path, patience=600):
    # One long-lived child: its CPU enters RUSAGE_CHILDREN only when it is collected, after the last sample.
    path.write_text("")
    with open(path, "a") as file:
        loop = subprocess.Popen(["sh", "-c", f"while :; do pgrep -x '{NAMES}' >/dev/null && date +%s; sleep 1; done"],
                                stdout=file, stdin=subprocess.DEVNULL)
    try:
        time.sleep(2.2)
        yield Builds(path, patience)
    finally:
        loop.kill()
        loop.wait()
