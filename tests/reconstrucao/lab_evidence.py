"""AET-245. All launches, samples and host queries are synthetic."""
import contextlib
import io
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from tools.profile import collect


def output(stdout="bench startup_ns=3000000 shutdown_ns=1000\n", stderr="", rc=0):
    return SimpleNamespace(stdout=stdout, stderr=stderr, returncode=rc)


class Launch:
    def __init__(self, out):
        self.out = out
        self.pid = 300
        self.returncode = out.returncode

    def poll(self):
        return self.returncode

    def communicate(self, timeout):
        return self.out.stdout, self.out.stderr


class LabEvidence(unittest.TestCase):
    def setUp(self):
        private = tempfile.TemporaryDirectory()
        self.addCleanup(private.cleanup)
        self.directory = Path(private.name)
        self.sample_calls = []

    def observe(self, baseline, profile, partial=False):
        def run(argv, **kwargs):
            if argv[0] == "sample":
                self.sample_calls.append(argv)
                if partial:
                    Path(argv[-1]).write_text("partial")
                return output("", "no sample", rc=1)
            self.assertEqual(argv[1], "run")
            return baseline

        seen = []
        def parse(path):
            if path.is_file():
                seen.append(path.read_text())
            return {}

        with (
            patch.object(collect, "ROOT", self.directory),
            patch.object(collect, "PERSONAL_HOME", self.directory),
            patch.object(collect, "subprocess", SimpleNamespace(
                run=run, Popen=lambda *a, **k: Launch(profile), PIPE=-1)),
            patch.object(collect, "time", SimpleNamespace(sleep=lambda _: None)),
            patch.object(collect, "parse_sample_file", parse),
            patch.object(collect, "parse_alloc_jsonl", parse),
            patch.object(collect, "parse_binder_and_qgk", return_value={}),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            data = collect.profile_app("counter", self.directory, None)
        return data, seen

    def test_invalid_pair(self):
        bad = [
            output(rc=5),
            output(stderr="linux: SIGABRT thread=7"),
            output(stderr="FATAL EXCEPTION: main"),
            output(stderr="JNI DETECTED ERROR"),
            output(stderr="Runtime aborting"),
            output(stderr="12-05 12:51:17.520  23   8 F tag: fatal"),
            output("bench startup_ns=5 shutdown_ns=1\nfailed\n"),
            output("bench startup_ns=0 shutdown_ns=0\n"),
            output("", "bench startup_ns=5 shutdown_ns=1"),
        ]
        for i, invalid in enumerate(bad):
            for a, b in [(invalid, output()), (output(), invalid)]:
                with self.subTest(case=i, baseline=a is invalid):
                    result, _ = self.observe(a, b)
                    self.assertIsNone(result["overhead_ms"])
                    self.assertEqual(result["baseline"]["rc"], a.returncode)
                    self.assertEqual(result["instrumented"]["rc"], b.returncode)
                    self.assertFalse(result["baseline" if a is invalid else "instrumented"]["valid"])

    def test_optional_memory(self):
        text = "bench memory 1048576 524288 na 3 4 5 6\n"
        result = collect.parse_bench(text)
        self.assertEqual((result["peak_mib"], result["idle_mib"]), (1.0, 0.5))
        self.assertIsNone(result["shared_idle_mib"])
        self.assertEqual(result["idle_threads"], 6)
        self.assertEqual(collect.parse_bench(text.replace("na", "0"))["shared_idle_mib"], 0)
        for prefix in ("bench memory 1 2\n", "bench phases_ns malformed\n"):
            result, _ = self.observe(output(prefix + output().stdout), output())
            self.assertIsNone(result["overhead_ms"])

    def test_provenance(self):
        names = ("counter-art.sample", "counter-cli.sample", "counter-cli-alloc.jsonl")
        for n in names:
            (self.directory / n).write_text("stale")
        results = [self.observe(output(), output(), partial=partial) for partial in (False, True)]
        self.assertEqual([seen for _, seen in results], [[], []])
        first, second = [self.directory / d["raw_dir"] for d, _ in results]
        self.assertNotEqual(first, second)
        self.assertEqual(first.stat().st_mode & 0o077, 0)
        self.assertEqual((second / "counter-cli.sample").read_text(), "partial")
        for n in names:
            self.assertEqual((self.directory / n).read_text(), "stale")

    def test_partial_bundle(self):
        result, _ = self.observe(output(), output("bench startup_ns=2000000 shutdown_ns=0\n"))
        self.assertEqual(result["overhead_ms"], -1.0)
        failed, _ = self.observe(output(rc=1), output())
        with (
            patch.object(collect, "ROOT", self.directory),
            patch.object(collect, "profile_app", side_effect=[failed, result]),
            patch.object(collect, "host_snapshot", return_value={}),
            patch.object(collect.sys, "argv", ["collect.py", "--apps", "math,counter", "--out", "report"]),
            contextlib.redirect_stdout(io.StringIO()),
            self.assertRaises(SystemExit) as error,
        ):
            collect.main()
        self.assertNotEqual(error.exception.code, 0)
        apps = json.loads((self.directory / "report/bundle.json").read_text())["apps"]
        self.assertIsNone(apps["math"]["overhead_ms"])
        self.assertEqual(apps["counter"]["overhead_ms"], -1.0)

    def test_private_home(self):
        previous = self.directory / "target/launchers.noindex/aet206-prof-lab"
        previous.mkdir(parents=True)
        sentinel = previous / "keep"
        sentinel.write_text("earlier")
        attempts = []

        def setup(home):
            attempts.append(home)
            if len(attempts) == 2:
                raise RuntimeError("setup rejected")

        with (
            patch.object(collect, "ROOT", self.directory),
            patch.object(collect, "profile_app", return_value={"overhead_ms": 2}),
            patch.object(collect, "setup_lab", side_effect=setup),
            patch.object(collect, "host_snapshot", return_value={}),
            patch.object(collect.sys, "argv", ["collect.py", "--apps", "microg", "--out", "report"]),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            collect.main()
            with self.assertRaisesRegex(RuntimeError, "setup rejected"):
                collect.main()
        self.assertTrue(sentinel.exists())
        self.assertNotEqual(*attempts)
        self.assertTrue(all(not home.exists() for home in attempts))

    def test_roles(self):
        tree = [(1, 0, "cli"), (2, 1, "art"), (3, 1, "art"), (4, 1, "angle")]
        roles = {"cli": "cli", "art": "aether (app/ART)", "angle": "angle_display"}
        launches = []

        def run(command, **kwargs):
            if command[0] == "sample":
                launches.append(command[1])
            return output()

        with (
            patch.object(collect, "ROOT", self.directory),
            patch.object(collect, "PERSONAL_HOME", self.directory),
            patch.object(Launch, "poll", return_value=None),
            patch.object(collect, "subprocess", SimpleNamespace(
                run=run, Popen=lambda *a, **k: Launch(output()), PIPE=-1)),
            patch.object(collect, "time", SimpleNamespace(sleep=lambda _: None)),
            patch.object(collect, "get_descendants", return_value=tree),
            patch.object(collect, "label_process", side_effect=lambda p, c, cmd: roles[cmd]) as label,
            patch.object(collect, "parse_binder_and_qgk", return_value={}),
            patch.object(collect, "parse_footprint", return_value={}),
            patch.object(collect, "parse_vmmap_summary", return_value={}),
            patch.object(collect, "parse_heap_summary", return_value={}),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            result = collect.profile_app("counter", self.directory, None)
        self.assertEqual(len(result["snapshots"]), 4)
        self.assertCountEqual(launches, ["300", "2", "4"])
        self.assertEqual(label.call_count, 4)

    def test_indirect_summary(self):
        from tools.profile import zephyr_z00 as z00

        times = output().stdout
        records = [
            output("bench memory 64 32 na 1 2 3 4\n" + times),
            output("bench memory 64 32 0 1 2 3 4\n" + times),
            output(stderr="FATAL EXCEPTION: main"),
            output("", times),
        ]
        with (
            patch.object(z00, "ROOT", self.directory),
            patch.object(z00, "PERSONAL_HOME", self.directory),
            patch.object(z00, "shader_cache_stats", return_value={"files": 0, "bytes": 0}),
            patch.object(z00, "parse_frame_events", return_value={}),
            patch.object(z00.subprocess, "run", side_effect=records),
            patch.object(z00.time, "sleep"),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            result = z00.run_one_app(("app", "app", "test.app", "personal", None, 4, ""), self.directory, None)
        self.assertEqual((result["total_runs"], result["valid_runs"]), (4, 2))
        self.assertEqual(result["summary_all"]["shared_idle_mib"]["samples"], [0])
        self.assertEqual(result["summary_all"]["t0_t8_ms"]["n"], 2)
        self.assertEqual([r["valid"] for r in result["samples"]], [True, True, False, False])
        self.assertEqual(result["samples"][2]["reason"], "fatal_log")
