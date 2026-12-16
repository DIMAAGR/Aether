"""Developer checkout only. Darwin source notifications, never generated results."""
from contextlib import ExitStack, closing
import os
from pathlib import Path
import select
import subprocess


def sources():
    names = subprocess.check_output(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard",
                                     "--", "src", "tests/support", "tests/differential", "tests/*.rs", "tests/fixtures/graphics-buffer",
                                     "Cargo.toml", "Cargo.lock", "build.rs"])
    return [p for name in names.split(b"\0") if name and (p := Path(os.fsdecode(name))).suffix
            in (".py", ".rs", ".toml", ".lock", ".swift", ".m") and p.is_file() and not p.is_symlink()]


def watch(execute, extra=()):
    failed = set()
    while True:
        with closing(select.kqueue()) as queue, ExitStack() as stack:
            changes = []
            for path in [*sources(), *(p for p in extra if p.is_file() and not p.is_symlink())]:
                source = stack.enter_context(path.open("rb"))
                changes.append(select.kevent(source.fileno(), filter=select.KQ_FILTER_VNODE,
                                             flags=select.KQ_EV_ADD | select.KQ_EV_CLEAR,
                                             fflags=select.KQ_NOTE_WRITE | select.KQ_NOTE_DELETE |
                                             select.KQ_NOTE_RENAME))
            if not changes:
                raise RuntimeError("no sources in checkout")
            queue.control(changes, 0, 0)
            result = execute(failed)
            if failed and not result:
                result = execute(None)  # Full confirmation after recovery, including prerequisites.
            failed = result
            print("Aether · aguardando alterações · Ctrl+C para encerrar", flush=True)
            queue.control([], 128, None)
            while queue.control([], 128, 0.2):
                pass


def stamp(path):
    info = path.stat(follow_symlinks=False)
    return info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns, info.st_ctime_ns


class RetainedInputs:
    """Process-local scheduling hints. Never authorize a launch from these."""
    def __init__(self):
        self.saved = {}

    def remember(self, name, inputs):
        self.saved[name] = {p: stamp(p) for p in inputs}

    def unchanged(self, name, inputs):
        try:
            current = {p: stamp(p) for p in inputs}
        except OSError:
            return False
        return bool(current) and self.saved.get(name) == current


def affected(plan, failed, reusable):
    from batch import Case, flatten
    cohorts = [list(flatten(group)) for group in plan]
    # An ordinary save re-runs consumers. A failed round retries only the
    # failed/blocked branches. None requests an uncached confirmation.
    selected = set(failed or ())
    if not selected:
        selected = {c.name for group in cohorts for c in group
                    if failed is None or c.name not in ("apk", "worker")}
    retained = set()
    for group in reversed(cohorts):
        for case in group:
            if case.name in selected:
                for dependency in case.needs:
                    if dependency not in selected and reusable(dependency):
                        retained.add(dependency)
                    else:
                        selected.add(dependency)
    result = []
    for group in cohorts:
        subset = [Case(c.name, c.component, c.contract, c.action,
                       tuple(dep for dep in c.needs if dep not in retained))
                  for c in group if c.name in selected]
        if subset:
            result.append(subset)
    return result, retained
