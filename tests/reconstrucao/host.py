"""Exact standalone controls for the host, without an Android boot."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import unittest

from tools.architecture.focused import passed


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def run_one(source, name, *, features=(), assets=()):
    with tempfile.TemporaryDirectory() as work:
        exe = Path(work) / "control"
        path = source if isinstance(source, Path) else "-"
        flags = [part for f in features for part in ("--cfg", f'feature="{f}"')]
        env = {**os.environ, "CARGO_MANIFEST_DIR": str(ROOT)}
        if assets:
            build = Path(work) / "build"
            build.mkdir()
            for asset in assets:
                (build / asset).write_bytes(asset.encode("ascii"))
            env["OUT_DIR"] = str(build)
        subprocess.run(
            ["rustc", "--edition=2024", "--test", path, "-o", exe, *flags],
            input=source if path == "-" else None, text=True, check=True,
            cwd=ROOT, env=env,
        )
        result = subprocess.run(
            [exe, "--exact", name, "--nocapture"], capture_output=True,
            cwd=work, timeout=15,
        )
        sys.stdout.buffer.write(result.stdout)
        sys.stderr.buffer.write(result.stderr)
        result.check_returncode()
        if not passed(result, name):
            raise AssertionError("expected one passing case without fatal diagnostics")


class Host(unittest.TestCase):
    def test_rejects_zero(self):
        with self.assertRaisesRegex(AssertionError, "one passing case"):
            run_one("fn placeholder() {}", "absent")

    def test_unwind(self):
        run_one(HERE / "supervisao.rs", "unwind_after_spawn_reaps_the_owned_child")

    def test_timeout(self):
        run_one(HERE / "supervisao.rs", "timeout_and_failure_share_cleanup_without_losing_status")

    def test_monitor(self):
        run_one(HERE / "supervisao.rs", "broker_monitor_is_fallible_and_scoped")

    def test_window_signals(self):
        from .window import src
        run_one(src, "state::reconstrucao_eventos::sinal_unico_e_retirada_ordenada")

    @unittest.skipUnless(sys.platform == "darwin", "requires Darwin flock")
    def test_file_locks(self):
        from .locks import CASE, fixture
        run_one(fixture(), CASE)
