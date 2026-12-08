#!/usr/bin/env python3
"""Measure what a directory EVFILT_VNODE watch reports for RuleObserver's operations."""
from contextlib import closing
import os
from pathlib import Path
import select
import tempfile


def main():
    with tempfile.TemporaryDirectory(prefix="aether-file-observer-") as scratch:
        root = Path(scratch)
        watched = root / "watched"
        watched.mkdir(mode=0o700)
        directory = os.open(watched, os.O_RDONLY | os.O_DIRECTORY)
        try:
            with closing(select.kqueue()) as queue:
                watch = select.kevent(directory, filter=select.KQ_FILTER_VNODE,
                                      flags=select.KQ_EV_ADD | select.KQ_EV_CLEAR,
                                      fflags=select.KQ_NOTE_WRITE | select.KQ_NOTE_RENAME
                                      | select.KQ_NOTE_DELETE | select.KQ_NOTE_ATTRIB)
                queue.control([watch], 0)

                def observe(operation):
                    # Drain after each operation so adjacent steps cannot be merged here.
                    events = queue.control(None, 4, 0.2)
                    for event in events:
                        assert event.ident == directory and event.filter == select.KQ_FILTER_VNODE
                    print(operation, [(event.fflags, event.data) for event in events])
                    return events

                a, b, transit = watched / "a.xml", watched / "b.xml", root / "transit"
                with a.open("xb", buffering=0) as f:
                    created = observe("create a.xml")
                    f.write(b"<rules/>")
                    observe("modify a.xml")
                closed = observe("close_write a.xml")
                a.rename(transit)
                moved_from = observe("move_from a.xml")
                transit.rename(b)
                moved_to = observe("move_to b.xml")
                b.unlink()
                deleted = observe("delete b.xml")
                assert all(any(e.fflags & select.KQ_NOTE_WRITE for e in events)
                           for events in (created, moved_from, moved_to, deleted))
                assert not closed, "reassess CLOSE_WRITE on this Darwin version"
        finally:
            os.close(directory)


if __name__ == "__main__":
    main()
