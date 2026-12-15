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

    def test_direct_rejects_home_and_missing_request(self):
        evidence = HERE.parents[1] / "tasks/evidencias/130-lab/direct-activation.jsonl"
        check(evidence, "normal", True, "direct")
        rows = [json.loads(line) for line in evidence.read_text().splitlines()]
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "trace"
            for name in ("home.spawn", "allocator.ready", "worker.home-probe.started",
                         "session.stop.requested", "activity.authorized", "zygote.boot_completed"):
                changed = [r for r in rows if r["event"] != name]
                if len(changed) == len(rows):
                    changed.append(dict(rows[-1], event=name))
                path.write_text("".join(json.dumps(r)+"\n" for r in changed))
                with self.assertRaises((KeyError, ValueError)):
                    check(path, "normal", True, "direct")
            path.write_text("".join(json.dumps(r)+"\n" for r in rows if r["event"] != "direct.request"))
            with self.assertRaises(ValueError):
                check(path, "normal", True, "direct")

    def test_direct_storage_requires_order_and_listener_death(self):
        check_order = domain["direct_storage_order"]
        phase = "SystemServiceManager: Starting phase 1000"
        reset = "StorageManagerService: Reset vold"
        unlock = "ActivityManager: Started unlocking user 0"
        history = ("vold: reset user inventory, no volumes\nvold: added user 0 serial=0\n"
                   "vold: prepareUserStorage internal CE user 0, layout verified\nvold: listener died")
        self.assertTrue(check_order(phase + reset + unlock, history))
        for invalid in (phase + unlock + reset, phase + reset + reset + unlock,
                        phase + reset + unlock + "UNLOCK_USER lost from vold reset"):
            self.assertFalse(check_order(invalid, history))
        self.assertFalse(check_order(phase + reset + unlock, history.splitlines()[0]))
        self.assertFalse(check_order(phase + reset + unlock, history + "vold: rejected"))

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

    def test_direct_windows_reject_animator_and_layout_failures(self):
        check_windows = domain["check_direct_windows"]
        check_windows("WindowManager: No home screen found", "")
        with self.assertRaises(RuntimeError):
            check_windows("", "surfaceflinger: completion delivery failed")
        for failure in ('Exception in thread "android.anim" java.lang.IllegalStateException',
                        'E WindowManager: Unhandled exception while laying out windows'):
            with self.assertRaises(RuntimeError):
                check_windows(failure, "")

    def test_interrupted_package_commit(self):
        ready = domain["package_commit_complete"]
        records = {p + suffix: ("new", 1, mode)
                   for p, mode in domain["PACKAGE_RECORDS"].items()
                   for suffix in ("", ".reservecopy")}
        self.assertTrue(ready(records))
        for path in domain["PACKAGE_RECORDS"]:
            backup = path.removesuffix(".xml") + "-backup.xml"
            self.assertFalse(ready(records | {backup: ("old", 2, 0o660)}))
            self.assertFalse(ready(records | {path: ("old", 2, 0o660)}))
            self.assertFalse(ready(records | {path: ("new", 1, 0o600)}))
            for missing in (path, path + ".reservecopy"):
                self.assertFalse(ready({p: v for p, v in records.items() if p != missing}))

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
