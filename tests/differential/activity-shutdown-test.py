"""Exercise the session verdicts offline and the Darwin commit observer locally."""
import json
from pathlib import Path
import runpy
import sys
import tempfile
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
check = runpy.run_path(str(HERE / "activity-shutdown.py"))["check"]
domain = runpy.run_path(str(HERE / "binder-domain.py"))


def trace(run):
    return HERE.parents[1] / f"tasks/evidencias/030-activation-{run}.jsonl"


class ShutdownTest(unittest.TestCase):
    def test_profiles(self):
        check(trace("54c71b8c"), "normal")
        check(trace("2ca288d7"), "normal", True)
        check(trace("8e3d2174"), "locked", True)
        check(trace("3f34423f"), "partial", True)
        check(trace("767017ee"), "timeout", True)
        with self.assertRaises(ValueError):
            check(trace("2ca288d7"), "normal")
        with self.assertRaises(ValueError):
            check(trace("8e3d2174"), "normal", True)

    def test_incomplete_or_reordered(self):
        rows = [json.loads(line) for line in trace("2ca288d7").read_text().splitlines()]
        by_name = {row["event"]: row for row in rows}
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "trace"

            def reject(samples):
                path.write_text("".join(json.dumps(row) + "\n" for row in samples))
                with self.assertRaises(ValueError):
                    check(path, "normal", True)

            for name in ("user.login.committed", "activity.destroy.observed",
                         "zygote.boot_completed", "session.readiness.withdrawn"):
                reject([row for row in rows if row["event"] != name])
            by_name["home.authorized"]["monotonic_ns"] = by_name["home.spawn"]["monotonic_ns"] + 1
            reject(rows)

    @unittest.skipUnless(sys.platform == "darwin", "requires Darwin kqueue")
    def test_commit_after_registration(self):
        wait = domain["await_user_commit"]
        user = domain["USER_ZERO"]
        old, new = ("old", 1, 384), ("new", 2, 384)
        with tempfile.TemporaryDirectory() as folder:
            store = Path(folder)
            anchor = store / "anchor"
            anchor.mkdir()
            head = anchor / "head"
            head.touch()

            def publish(_):
                if head.stat().st_size == 0:
                    pending = anchor / "pending"
                    pending.write_bytes(b"1")
                    pending.replace(head)
                    return {user: old, user + ".reservecopy": old}
                return {user: new, user + ".reservecopy": new}

            with patch.dict(wait.__globals__, sealed_inventory=publish, activation_event=lambda *_: None):
                wait(store, old, store)
            for state in ({user: new}, {user: new, user + ".reservecopy": old},
                          {user: new, user + ".reservecopy": new, user + ".backup": old},
                          {user: old, user + ".reservecopy": old}):
                with patch.dict(wait.__globals__, sealed_inventory=lambda _: state):
                    with self.assertRaises(RuntimeError):
                        wait(store, old, store, timeout=0.01)


if __name__ == "__main__":
    unittest.main()
