import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import MagicMock, patch

import bench_regimes as bench


def output(regime):
    return (f"bench · {regime} · 0.10.4 (build 81) · PID 7 · pressão inicial Normal · "
            "energia ao fim lowpowermode=0\nbench phases_ns 0 10 20 30 40 50 60 70 420\nbench maxima 4 9\nbench memory 600 500 na 4 8 2 5\n"
            "bench startup_ns=700 shutdown_ns=110\n")


class Regimes(unittest.TestCase):
    def test_complete_counters_and_separate_times(self):
        text = output("quickcore")
        _, sample, pid = bench.parse(text, "quickcore")
        self.assertEqual(pid, 7)
        self.assertEqual(sample["startup_ns"], 700)
        self.assertEqual(sample["shutdown_ns"], 110)
        self.assertIsNone(sample["shared_bytes"])
        self.assertEqual(sample["max_threads"], 9)
        self.assertIsNone(sample["max_fds"])
        for wrong in (text.replace("quickcore", "hybrid"), text.replace("Normal", "n/d"),
                      text.replace("600", "400"), text.replace("4 9", "4 7"),
                      text + "failed", text + text, text.split("bench memory")[0]):
            with self.assertRaises(ValueError):
                bench.parse(wrong, "quickcore")

    def test_fd_coverage_and_legacy_output(self):
        text = output("quickcore")
        def parse(record):
            return bench.parse(text.replace("bench phases_ns", record + "\nbench phases_ns"), "quickcore")[1]
        sample = parse("bench fds 12 6 na 7 8")
        self.assertEqual((sample["max_fds"], sample["peak_fds"], sample["idle_fds"],
                          sample["complete_fd_samples"], sample["total_fd_samples"]), (12, 6, None, 7, 8))
        self.assertEqual(parse("bench fds 0 0 0 8 8")["max_fds"], 0)
        self.assertIsNone(parse("bench fds na na na 0 8")["max_fds"])
        for bad in ("na na na 1 8", "0 0 0 0 8", "12 13 na 7 8", "12 6 na 8 8",
                    "12 6 7 9 8", "na na na 0 0", "-1 0 0 1 8", "12 6 7 1 8\nbench fds 12 6 7 1 8"):
            with self.assertRaises(ValueError):
                parse("bench fds " + bad)

    def test_host_observations_are_paired_and_optional(self):
        text = output("quickcore")
        _, legacy, _ = bench.parse(text, "quickcore")
        self.assertTrue(all(legacy[key] is None for key in bench.HOST_COLUMNS))
        before = "bench host before 8192 200 120 260 98 12 8 0 2"
        after = "bench host after 8192 180 100 180 112 15 11 0 3"
        def parse(pair):
            extra = pair + "\nbench fds 12 6 7 8 8\nbench phases_ns"
            return bench.parse(text.replace("bench phases_ns", extra), "quickcore")[1]
        sample = parse(before + "\n" + after)
        self.assertEqual(sample["host_before_free_non_speculative_bytes"], 200)
        self.assertEqual(sample["host_after_swap_used_bytes"], 112)
        self.assertEqual(sample["host_before_swapins_pages"], 0)
        self.assertIsNone(parse("bench host before na\n" + after)["host_before_total_bytes"])
        self.assertIsNone(parse(before + "\nbench host after na")["host_after_total_bytes"])
        for bad in (before, after + "\n" + before, before + "\n" + before + "\n" + after,
                    before + "\n" + after.replace("8192", "8193"),
                    before + "\n" + after.replace("180 100", "9999 100"),
                    before + "\n" + after.replace("15 11", "10 11"),
                    before + "\n" + after.replace("0 3", "0"),
                    before + "\n" + after.replace("112", "9223372036854775808")):
            with self.assertRaises(ValueError):
                parse(bad)

    def test_startup_intervals(self):
        text = output("hybrid")
        _, sample, _ = bench.parse(text, "hybrid")
        self.assertEqual(sample["frame_to_metal_ns"], 420)
        self.assertEqual(sample["preparation_ns"], 0)
        for tail in ("", "421", "-420", "420 0", "530"):
            with self.assertRaises(ValueError):
                bench.parse(text.replace("420", tail), "hybrid")

    def test_nearest_rank_and_unknown_shared_pages(self):
        self.assertIsNone(bench.summary([1, None]))
        stats = bench.summary(list(range(100, 0, -1)))
        self.assertEqual([stats[k] for k in ("minimum", "mean", "median", "p95", "p99", "maximum")],
                         [1, 50.5, 50.5, 95, 99, 100])
        self.assertEqual(bench.summary([0, 2])["population_sd"], 1)

    def series(self, fault):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            order = []

            def run(command, *, stdout, **_):
                regime = command[4]
                order.append(regime)
                self.assertEqual(command[1:], ["run", "counter", "--regime", regime, "--bench", "-l"])
                session = root / f"activity-{len(order):032x}"
                session.mkdir()
                (session / "activation.jsonl").write_text('{"event":"session.core.collected"}\n')
                (session / "preview.stdout").touch()
                owner = "quickcore" if regime == "quickcore" else "system_server"
                if fault == "owner" and regime == "quickcore":
                    owner = "system_server"
                (session / "regime.json").write_text(json.dumps({"regime": regime, "default_owner": owner}))
                data = output(regime)
                if len(order) == 2:
                    if fault == "fatal":
                        (session / "managed.stderr").write_text('Exception in thread "test"\n')
                    elif fault == "manifest":
                        (session / "regime.json").write_text('{"regime":"systemserver"}')
                    elif isinstance(fault, tuple):
                        data = data.replace(*fault)
                stdout.write(f"evidência {session}\n{data}".encode())
                child = MagicMock()
                child.__enter__.return_value = child
                child.pid = 88
                child.wait.return_value = 0
                return child

            with (patch.object(bench.suite_store, "ROOT", root),
                  patch.object(bench, "idle", return_value=60), patch.object(subprocess, "Popen", run),
                  patch.object(bench, "check_bench")):
                folder = bench.suite_store.destination(root, "aet-169", "0123456789")
                code = bench.batch.run(bench.plan("counter", 2), folder, workers=1)
                self.assertEqual(order, list(bench.REGIMES) * 2)
                report = folder / "comparison/report.json"
                self.assertEqual(code, int(bool(fault)))
                self.assertEqual(report.exists(), not fault)
                if not fault:
                    row = json.loads(report.read_text())["results"]["hybrid"]
                    self.assertEqual(row["shutdown_ns"]["n"], 2)
                    self.assertIsNone(row["shared_bytes"])

    def test_busy_host_does_not_launch(self):
        with patch.object(bench, "idle", return_value=59), patch.object(subprocess, "Popen") as run:
            with self.assertRaises(bench.batch.Blocked):
                bench.opening("counter", "hybrid", None)
            run.assert_not_called()

    def test_complete_and_interleaved(self):
        self.series(None)

    def test_failures_do_not_stop_independent_openings_or_enter_the_report(self):
        for fault in ("fatal", "manifest", "owner", ("81", "82"), ("Normal", "Warning"), ("mode=0", "mode=1")):
            with self.subTest(fault=fault):
                self.series(fault)


if __name__ == "__main__":
    unittest.main()
