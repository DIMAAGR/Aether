import suite_store as store
import json
import os
from pathlib import Path
import tempfile
import threading
import time
import unittest

from batch import Blocked, Case, Group, identifiers, run, rust_results
from io import BytesIO


class Storage(unittest.TestCase):
    def test_groups_retention_and_failed_selection(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            paths = []
            for i in range(13):
                group = ("m05", "m06", "aet-169")[i % 3]
                path = store.destination(root, group, f"{i:010x}")
                path.mkdir()
                paths.append(path)
                if i == 1:
                    continue
                if i == 0:
                    (path / ".keep").touch()
                (path / "events.jsonl").write_text('{"done":true}\n')
                (path / "results.jsonl").write_text('{"name":"v6-counter","status":"FAILED"}\n'
                                                    '{"name":"v6-input","status":"APPROVED"}\n')
            other = store.destination(root, "m05", "123456789a")
            other.mkdir()
            (paths[2] / "link").symlink_to(other)
            apex = paths[2] / "apex"
            apex.mkdir()
            (apex / "asset").touch()
            apex.chmod(0o555)
            (other.parent / "20261216-120000-eeeeeeeeee").symlink_to(other)
            store.prune(root)
            # The mark no longer holds a batch. The ten newest stay, whatever their state,
            # and past them only one that may still be running.
            self.assertFalse(paths[0].exists())
            self.assertTrue(paths[1].exists() and other.exists())
            self.assertEqual(len(store.runs(root)), store.LIMIT + 1)
            named = root / "suites/aet-168/20261219-104638-sample"
            named.mkdir(parents=True)
            self.assertIn(named, store.runs(root))
            os.utime(named, (0, 0))
            self.assertTrue(store.abandoned(named))
            named.rmdir()
            os.utime(paths[1], (0, 0))
            self.assertTrue(store.abandoned(paths[1]) and not store.abandoned(other))
            self.assertFalse(paths[2].exists())  # oldest eligible AET-169 run
            self.assertTrue(paths[11].exists())
            self.assertEqual(store.failures(root), ["v6-counter"])
            (paths[-1] / "results.jsonl").write_text('{"name":"v6-input","status":"APPROVED"}\n')
            self.assertEqual(store.failures(root), [])

    def test_a_script_batch_rotates_when_it_ends(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            made = [root / "suites/aet-137" / f"20261222-1000{i:02}-clicks" for i in range(store.LIMIT + 3)]
            for i, path in enumerate(made):
                path.mkdir(parents=True)
                (path / "one.log").write_text("x")
                store.close(path)
                self.assertTrue(store.finished(path))
                self.assertLessEqual(len(store.runs(root)), store.LIMIT)
            self.assertEqual(store.failures(root), [])
            store.close(root / "suites/aet-137/20261222-120000-never-made")
            self.assertEqual(len(store.runs(root)), store.LIMIT)

    def test_only_terminal_sessions_migrate(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            batch = root / "m05-suite-0123456789"
            case = batch / "v6-counter"
            case.mkdir(parents=True)
            (batch / "events.jsonl").write_text('{"done":true}\n')
            (batch / "results.jsonl").write_text('{"name":"v6-counter","component":"M06"}\n')
            terminal = {1: "session.readiness.withdrawn", 2: "session.core.collected"}
            for i in range(4):
                session = root / ("activity-" + str(i)*32)
                session.mkdir()
                # 3: a failed adapter stopped before any terminal record.
                event = terminal.get(i, "manager.ready")
                if i:
                    (session / "activation.jsonl").write_text('{"event":"%s"}\n' % event)
                with (case / "stdout.log").open("a") as out:
                    print("evidência", session, file=out)
            store.migrate(root)
            new, = store.runs(root)
            self.assertEqual(new.parent.name, "m06")
            for i in (1, 2):
                self.assertTrue((new / case.name / ("activity-" + str(i)*32)).is_dir())
            for i in (0, 3):
                self.assertTrue((root / ("activity-" + str(i)*32)).is_dir())
            self.assertFalse(batch.exists())

    def test_symlink_root_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            (root / "suites").symlink_to(root)
            with self.assertRaises(ValueError):
                store.destination(root, "m06", "0123456789")


class Sessions(unittest.TestCase):
    def test_only_the_newest_stay(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            made = []
            for i in range(store.LIMIT + 4):
                path = root / f"activity-{i:08x}{'0' * 24}"
                path.mkdir()
                made.append(path)
                time.sleep(0.002)
            (root / "art").mkdir()
            (root / f"activity-{'f' * 32}").symlink_to(made[-1])
            self.assertEqual(store.prune_sessions(root), 4)
            left = {p.name for p in root.iterdir()}
            self.assertEqual({p.name for p in made} - left, {made[i].name for i in range(4)})
            self.assertIn("art", left)

    def test_a_long_session_stays_when_it_ends(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            made = [root / f"activity-{i:08x}{'0' * 24}" for i in range(store.LIMIT + 1)]
            for path in made:
                path.mkdir()
                (path / "activation.jsonl").write_text("{}\n")
                time.sleep(0.002)
            # The first to start is the last to end.
            (made[0] / "activation.jsonl").write_text("{}\n")
            self.assertEqual(store.prune_sessions(root), 1)
            self.assertEqual([p.exists() for p in made[:3]], [True, False, True])

    def test_use_and_an_open_batch_hold_the_rotation(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            made = [root / f"activity-{i:08x}{'0' * 24}" for i in range(store.LIMIT + 3)]
            for path in made:
                path.mkdir()
                time.sleep(0.002)
            batch = store.destination(root, "m06", "0123456789")
            batch.mkdir()
            self.assertEqual(store.prune_sessions(root), 0)
            with (made[0] / "preview.stderr").open("w"):
                store.close(batch)
                self.assertEqual([p.exists() for p in made[:4]], [True, False, False, True])
            self.assertEqual(store.prune_sessions(root), 1)
            self.assertFalse(made[0].exists())


class Batch(unittest.TestCase):
    def test_android_anr_is_a_failed_positive_even_with_a_normal_return(self):
        line = "12-21 04:09:19.237 63811    72 I WindowManager: ANR in Window{popup}\n"

        def action(contents):
            def record(path):
                path.mkdir()
                (path / "managed.stderr").write_text(contents)
            return record

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            plan = [[Case("anr", "A", "positive", action(line)),
                     Case("mention", "A", "quoted", action("I custom: mentions ANR in Window\n")),
                     Case("negative", "A", "declared ANR", action(line), expects=("ANR Android",))]]
            self.assertEqual(run(plan, root, workers=1), 1)
            rows = {r["name"]: r for r in map(json.loads, (root / "results.jsonl").read_text().splitlines())}
            self.assertEqual(rows["anr"]["reason"], "falha fatal mascarada: ANR Android")
            self.assertEqual(rows["mention"]["status"], "APPROVED")
            self.assertEqual(rows["negative"]["status"], "APPROVED")

    def test_locked_or_blocked_case_with_unexpected_fatal_is_failed(self):
        def action(error):
            def fail(path):
                path.mkdir()
                (path / "preview.stdout").write_text("screen_locked=1\n")
                (path / "managed.stderr").write_text('Exception in thread "android.anim" java.lang.Error\n')
                raise error
            return fail

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            plan = [[Case("locked", "A", "locked with fatal", action(RuntimeError("revoked"))),
                     Case("blocked", "A", "blocked with fatal", action(Blocked("display"))),
                     Case("expected", "A", "declared negative", action(RuntimeError("revoked")),
                          expects=("exceção não capturada",))]]
            self.assertEqual(run(plan, root, workers=1), 1)
            rows = {r["name"]: r for r in map(json.loads, (root / "results.jsonl").read_text().splitlines())}
            self.assertEqual(rows["locked"]["status"], "FAILED")
            self.assertEqual(rows["blocked"]["status"], "FAILED")
            self.assertEqual(rows["expected"]["status"], "BLOCKED")
            self.assertIn("exceção não capturada", rows["locked"]["reason"])
            self.assertIn("tela do macOS bloqueada", (root / "locked.log").read_text())

    def test_external_block_is_not_a_test_failure_or_approval(self):
        def unavailable(path):
            raise Blocked("policy")

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "batch"
            plan = [[Case("policy", "security", "external", unavailable)],
                    [Case("app", "launch", "dependent", lambda p: self.fail(), ("policy",)),
                     Case("local", "launch", "independent", lambda p: p.mkdir())]]
            self.assertEqual(run(plan, root, workers=1), 1)
            rows = [json.loads(s) for s in (root / "results.jsonl").read_text().splitlines()]
            self.assertEqual({r["name"]: r["status"] for r in rows},
                             {"policy": "BLOCKED", "app": "BLOCKED", "local": "APPROVED"})

    def test_a_failure_under_a_locked_screen_is_blocked_not_failed(self):
        def presented(locked):
            def action(path):
                (path / "activity-1").mkdir(parents=True)
                lines = ("screen_locked=1\n" if locked else "") + "presentation failed or revoked at 608\n"
                (path / "activity-1/preview.stdout").write_text(lines)
                raise RuntimeError("Visual preview input revoked")
            return action

        def uncollected(path):
            # Before suite_store moves it, the session lives where the CLI printed it.
            session = path.parent / "work" / ("activity-" + "a" * 32)
            session.mkdir(parents=True)
            (session / "preview.stdout").write_text("screen_locked=1\n")
            (path / "case").mkdir(parents=True)
            (path / "case/stdout.log").write_text(f"evidência {session}\n")
            raise RuntimeError("exit 3")

        def refused(path):
            path.mkdir(parents=True)
            (path / "stderr.log").write_text(
                "aether run: revoked (presentation failed or revoked at 608) (macOS screen locked)\n"
                "run: failed to fill whole buffer\n")
            raise RuntimeError("exit 3")

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            plan = [[Case("locked", "A", "one", presented(True)),
                     Case("visible", "B", "two", presented(False)),
                     Case("named", "C", "four", uncollected),
                     Case("stderr", "D", "five", refused)],
                    [Case("after", "A", "three", lambda p: self.fail(), ("locked",))]]
            self.assertEqual(run(plan, root, workers=1), 1)
            rows = [json.loads(line) for line in (root / "results.jsonl").read_text().splitlines()]
            self.assertEqual({r["name"]: r["status"] for r in rows},
                             dict(locked="BLOCKED", visible="FAILED", named="BLOCKED", stderr="BLOCKED", after="BLOCKED"))

    def test_fatal_log_fails_a_positive_case_with_the_expected_exit(self):
        def session(lines, name="managed.stderr"):
            def action(path):
                folder = path / "aet-030-window-manager-verified-0"
                folder.mkdir(parents=True)
                (folder / name).write_text(lines)
            return action

        abort = "12-19 02:14:52 1 1 I ActivityManager: has died\nlinux: SIGABRT thread=Thread-12\n"
        jni = "JNI DETECTED ERROR IN APPLICATION: fid == null\n"
        fatal_log = "12-19 02:00:07.773 77800   160 F android.os.Debug: Check failed\n"
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            plan = [[Case("masked", "A", "SIGTERM won the race", session(abort)),
                     Case("jni", "A", "JNI", session(jni, "stderr.log")),
                     Case("fatal", "A", "F level", session(fatal_log, "system.stderr")),
                     Case("control", "B", "negative control", session(abort), expects=("SIGABRT",)),
                     Case("clean", "C", "no fatal", session("12-19 02:00:07.773 1 1 E tag: error only\n"))],
                    [Case("after", "A", "dependent", lambda p: None, ("masked",))]]
            self.assertEqual(run(plan, root, workers=1), 1)
            rows = {r["name"]: r for r in map(json.loads, (root / "results.jsonl").read_text().splitlines())}
            self.assertEqual({n: r["status"] for n, r in rows.items()},
                             dict(masked="FAILED", jni="FAILED", fatal="FAILED", control="APPROVED",
                                  clean="APPROVED", after="BLOCKED"))
            self.assertEqual(rows["masked"]["reason"], "falha fatal mascarada: SIGABRT")
            self.assertEqual(rows["fatal"]["reason"], "falha fatal mascarada: log fatal do Android")
            log = (root / "masked.log").read_text()
            self.assertIn("managed.stderr:2", log)
            self.assertNotIn("Thread-12", log)

    def test_an_uncaught_java_thread_exception_is_a_masked_fatal(self):
        dead = ('Exception in thread "batterystats-handler" java.lang.UnsatisfiedLinkError: '
                "No implementation found for boolean nativeIsSupportedFeature()\n")
        quoted = 'I tag: message mentions Exception in thread "x" mid-line\n'
        def session(lines):
            def action(path):
                path.mkdir(parents=True, exist_ok=True)
                (path / "server.stderr").write_text(lines)
            return action
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            plan = [[Case("dead", "A", "handler died", session(dead)),
                     Case("quoted", "A", "mention only", session(quoted))]]
            self.assertEqual(run(plan, root, workers=1), 1)
            rows = {r["name"]: r for r in map(json.loads, (root / "results.jsonl").read_text().splitlines())}
            self.assertEqual(rows["dead"]["reason"], "falha fatal mascarada: exceção não capturada")
            self.assertEqual(rows["quoted"]["status"], "APPROVED")

    def test_a_lab_session_named_relative_to_the_checkout_is_scanned(self):
        import batch
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            lab = root / "target/differential/aet-030-window-manager-verified-0123abcd"
            lab.mkdir(parents=True)
            (lab / "managed.stderr").write_text('Exception in thread "x" java.lang.Error\n')
            case = root / "batch/reopen"
            case.mkdir(parents=True)
            (case / "stdout.log").write_text(
                "target/differential/aet-030-window-manager-verified-0123abcd\n"
                "target/differential/aet-030-window-manager-verified-ffffffff\n")
            self.assertEqual(batch.sessions(case, root), [case, lab])
            original = batch.ROOT
            batch.ROOT = root
            try:
                found = batch.fatal(case)
            finally:
                batch.ROOT = original
            self.assertEqual([(label, stream.name, number) for label, stream, number in found],
                             [("exceção não capturada", "managed.stderr", 1)])

    def test_an_unknown_expected_fatal_category_never_starts(self):
        with tempfile.TemporaryDirectory() as folder:
            with self.assertRaises(ValueError):
                run([[Case("x", "A", "a", lambda p: None, expects=("crash",))]], Path(folder) / "run")

    def test_failure_blocks_only_dependents(self):
        barrier = threading.Barrier(2, timeout=5)

        def failure(path):
            barrier.wait()
            raise RuntimeError("fixture")

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            plan = [[Case("broken", "A", "one", failure),
                     Case("peer", "B", "two", lambda p: barrier.wait())],
                    [Case("blocked", "A", "three", lambda p: self.fail(), ("broken",)),
                     Case("live", "B", "four", lambda p: p.mkdir(), ("peer",))]]
            self.assertEqual(run(plan, root), 1)
            rows = [json.loads(line) for line in (root / "results.jsonl").read_text().splitlines()]
            self.assertEqual({r["name"]: r["status"] for r in rows},
                             dict(broken="FAILED", peer="APPROVED", blocked="BLOCKED", live="APPROVED"))
            self.assertTrue(all((root / r["log"]).exists() for r in rows))

    def test_nested_groups_and_individual_results(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            leaf = Case("store", "Binder", "identity", lambda p: p.mkdir())
            self.assertEqual(run([[Group("Android", (Group("Keystore", (leaf,)),))]], root), 0)
            self.assertEqual(json.loads((root / "results.jsonl").read_text())["component"],
                             "Android › Keystore › Binder")
            raw = BytesIO()
            sample = b"test a::tests::x ... ok\ntest b::y ... FAILED\ntest b::z ... ignored, live\n"
            rust_results(BytesIO(sample), raw, root)
            self.assertEqual(raw.getvalue(), sample)
            self.assertEqual([json.loads(line)["status"] for line in (root / "tests.jsonl").read_text().splitlines()],
                             ["APPROVED", "FAILED", "SKIPPED"])

    def test_only_stable_inputs_are_retained(self):
        from source_watch import RetainedInputs, affected
        with tempfile.TemporaryDirectory() as folder:
            apk, source = Path(folder) / "apk", Path(folder) / "worker.rs"
            apk.touch()
            source.touch()
            cache = RetainedInputs()
            cache.remember("apk", [apk])
            cache.remember("worker", [source])
            plan = [[Case("apk", "A", "digest", None), Case("worker", "B", "build", None)],
                    [Case("session", "C", "open", lambda path: path.mkdir(), ("apk", "worker"))]]
            def retry():
                return affected(plan, {"session"}, lambda key:
                                cache.unchanged(key, [apk if key == "apk" else source]))
            subset, reused = retry()
            self.assertEqual(reused, {"apk", "worker"})
            self.assertEqual(subset[0][0].needs, ())
            out = Path(folder) / "retry"
            self.assertEqual(run(subset, out, numbers=identifiers(plan)), 0)
            self.assertEqual(json.loads((out / "results.jsonl").read_text())["number"], 3)
            self.assertEqual(affected(plan, set(), lambda key: True)[1], {"apk", "worker"})
            self.assertEqual(affected(plan, None, lambda key: True), (plan, set()))
            source.write_text("changed")
            subset, reused = retry()
            self.assertEqual(reused, {"apk"})
            self.assertEqual(subset[-1][0].needs, ("worker",))
            apk.unlink()
            self.assertEqual(retry()[1], set())

    def test_save_retries_only_failure_then_runs_full_selection(self):
        from unittest.mock import patch
        import source_watch
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "worker.rs"
            source.touch()
            seen = []
            class Stop(Exception):
                pass

            def attempt(failed):
                seen.append(failed)
                if len(seen) == 1:
                    source.write_text("changed")
                    return {"worker"}
                if len(seen) == 3:
                    raise Stop
                return set()

            with patch.object(source_watch, "sources", return_value=[source]), self.assertRaises(Stop):
                source_watch.watch(attempt)
            self.assertEqual(seen, [set(), {"worker"}, None])

    def test_invalid_plan_never_starts(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            case = Case("first", "A", "one", lambda p: p.mkdir())
            for plan in ([[case], [case]], [[case, Case("other", "B", "two", None, ("first",))]]):
                with self.assertRaises(ValueError):
                    run(plan, root)
                self.assertFalse(root.exists())


if __name__ == "__main__":
    unittest.main()
