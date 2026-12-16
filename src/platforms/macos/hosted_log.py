"""Bounded wait for an append-only session trace or producer exit."""
import os
import select
import time
from contextlib import ExitStack, closing


def wait_marker(worker, path, expected, timeout, suffix, fail_main):
    deadline = time.monotonic() + timeout
    marker = expected.encode()
    pending = b""
    queue = None
    exited = False
    invalid = select.KQ_NOTE_DELETE | select.KQ_NOTE_RENAME | select.KQ_NOTE_REVOKE
    with ExitStack() as stack:
        log = stack.enter_context(path.open("rb"))
        while time.monotonic() < deadline:
            chunk = log.read(65536)
            if chunk:
                lines = (pending + chunk).split(b"\n")
                pending = lines.pop()
                for line in lines:
                    if (line.rstrip().endswith(marker) if suffix else marker in line):
                        return
                    if fail_main and line.startswith(b'Exception in thread "main" '):
                        raise RuntimeError(f"main terminated before {expected!r}: "
                                           f"{line.decode(errors='replace')}; see {path}")
                if len(pending) > 1024 * 1024:
                    raise RuntimeError(f"oversized session record in {path}")
                continue
            if exited:
                break
            if worker.poll() is not None:
                exited = True
                continue  # drain a final write racing with EOF
            if queue is None:
                queue = stack.enter_context(closing(select.kqueue()))
                changes = [
                    select.kevent(log.fileno(), filter=select.KQ_FILTER_VNODE,
                                  flags=select.KQ_EV_ADD | select.KQ_EV_CLEAR,
                                  fflags=select.KQ_NOTE_WRITE | select.KQ_NOTE_EXTEND | invalid),
                    select.kevent(worker.pid, filter=select.KQ_FILTER_PROC,
                                  flags=select.KQ_EV_ADD | select.KQ_EV_ONESHOT,
                                  fflags=select.KQ_NOTE_EXIT),
                ]
                try:
                    queue.control(changes, 0, 0)
                except ProcessLookupError:
                    exited = True
                continue  # reread after registration to cover a concurrent append
            events = queue.control(None, 2, max(0, deadline - time.monotonic()))
            for event in events:
                if event.flags & select.KQ_EV_ERROR:
                    raise OSError(event.data, "session watch failed")
                if event.filter == select.KQ_FILTER_PROC:
                    exited = True
                elif event.fflags & invalid or os.fstat(log.fileno()).st_size < log.tell():
                    raise RuntimeError(f"session trace invalidated: {path}")
    raise RuntimeError(f"expected {expected!r}, exit={worker.poll()}; see {path}")
