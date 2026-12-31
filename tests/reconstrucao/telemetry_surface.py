"""Production telemetry keeps its owned stream and excludes test-only drains."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from .capture_cost import MODEL
from .selecao import ROOT


class TelemetrySurface(unittest.TestCase):
    def test_modes(self):
        base = ROOT / "src/core/services/telemetry"
        activation = (base / "activation.rs").read_text()
        start = activation.rindex("#[derive", 0, activation.index("pub enum Mode"))
        mode = activation[start:activation.index("\n}", start) + 2]
        source = MODEL.split("mod session;", 1)[0]
        body = source.replace("@ROOT@", ROOT.as_posix()).replace("@MODE@", mode) + CALLS
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / "pilot.rs").write_text(body)
            rustc = ["rustc", "--edition", "2024", "--cfg", 'feature="telemetry"', "pilot.rs"]
            for flags in ([], ["--cfg", "test"]):
                subprocess.run(rustc + flags, cwd=directory, check=True)
                subprocess.run(["./pilot"], cwd=directory, check=True)
            # The identical calls must be absent when only the product is built.
            result = subprocess.run(rustc + ["--cfg", "attempt_test_api", "--error-format=json"],
                                    cwd=directory, text=True, stderr=subprocess.PIPE)
            self.assertNotEqual(result.returncode, 0)
            errors = [json.loads(line) for line in result.stderr.splitlines()]
            methods = []
            for error in errors:
                if error["level"] != "error" or error.get("code") is None:
                    continue
                self.assertEqual(error["code"]["code"], "E0599", error["message"])
                methods.append(error["message"].split("`")[1])
            self.assertCountEqual(methods, ["loss", "drain", "timed_result"])


CALLS = r"""
use core::contracts::telemetry::{Context, Loss, Site};
fn main() {
    let (session, collector) = Session::channel(
        Context {session:8, generation:9, process:1, pid:7}, || 12, 4).unwrap();
    let session = std::sync::Arc::new(session);
    let producer = session.owned_producer(1, 2);
    let site = Site {name:"count", module:"pilot", file:"pilot.rs", line:3};
    assert_eq!(producer.timed(site, 1, || 73), 73);
    assert_eq!(collector.pending().count(), 1);
    #[cfg(any(test, attempt_test_api))]
    {
        assert_eq!(producer.timed_result(site, 3, || Err::<u32, _>(7)), Err(7));
        assert_eq!(session.loss(), Loss::default());
        let batch = collector.drain();
        assert_eq!(batch.events.len(), 1);
        assert!(!batch.fragmented);
    }
}
"""
