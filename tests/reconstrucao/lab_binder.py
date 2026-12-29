"""AET-245. Synthetic broker journals only. Never launch or profile an app."""
import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from tools.profile import build_report, collect


OFFER = "binder-offer us=400 pid=42 name=package\n"
MARKER = "PRIVATE_MARKER"


def mark(stamp):
    return json.dumps({"event": "session.prepare", "monotonic_ns": stamp}) + "\n"


class LabBinder(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        # The development runtime prints the canonical directory (including
        # Darwin's /private prefix for a temporary path).
        self.folder = Path(tmp.name).resolve()
        self.auth = self.folder / "authority.stderr"
        self.act = self.folder / "activation.jsonl"
        self.manifest = self.folder / "regime.json"

    def sample(self, stderr=""):
        return collect.parse_binder_and_qgk(self.folder, stderr)

    def test_independent_prefixes(self):
        self.auth.write_text(OFFER * 260)
        self.act.write_text("".join(mark(i) for i in range(270, 0, -1)))
        result = self.sample("audio: note\n" * 103)
        self.assertEqual(len(result["binder_events"]), 250)
        self.assertEqual(len(result.get("activations", [])), 250)
        self.assertEqual([event["monotonic_ns"] for event in result["activations"]],
                         [str(i) for i in range(270, 20, -1)])
        for name, omitted in (("authority.stderr", 10), ("activation.jsonl", 20), ("stderr", 3)):
            self.assertEqual(result["sources"][name]["omitted"], omitted)
            self.assertTrue(result["sources"][name]["truncated"])
        self.assertEqual(result["binder_events"][0]["t_ms"], 0.4)
        self.assertEqual(len(result["service_log_tail"]), 100)
        with patch.object(collect, "SERVICE_CHARS", 7):
            sample = self.sample("power:\naudio: x")
            self.assertEqual(sample["service_log_tail"], ["power"])
            self.assertTrue(sample["sources"]["stderr"]["truncated"])

    def test_limits_and_source(self):
        self.auth.write_bytes(b"x" * 16384 + b"\n" + OFFER.encode() + b"\xff\n" + OFFER.strip().encode())
        self.act.symlink_to(self.auth)
        with patch.object(Path, "read_text", side_effect=AssertionError("whole file read")):
            result = self.sample()
        self.assertEqual(len(result["binder_events"]), 1)
        self.assertEqual(result["sources"]["authority.stderr"]["invalid"], 3)
        self.assertEqual(result["sources"]["activation.jsonl"]["status"], "unavailable")
        self.assertEqual(result["sources"]["regime.json"]["status"], "missing")
        with patch.object(collect, "JOURNAL_BYTES", 128):
            result = self.sample()
            self.assertEqual(result["binder_events"], [])
            self.assertTrue(result["sources"]["authority.stderr"]["truncated"])
            self.assertEqual(result["sources"]["authority.stderr"]["bytes"], 128)
        with patch.object(collect, "ROOT", self.folder):
            path = self.folder / "target/differential" / ("activity-" + "f" * 32)
            self.assertEqual(collect.evidence_path({"valid": True, "evidence_dir": str(path)}), path)
            self.assertIsNone(collect.evidence_path({"valid": False, "evidence_dir": str(path)}))
            self.assertIsNone(collect.evidence_path({"valid": True, "evidence_dir": str(self.folder)}))
        self.assertNotIn("evidence_dir", collect.parse_bench("evidência one\nevidência two\n"))
        self.assertEqual(collect.parse_bench("evidência a b\n")["evidence_dir"], "a b")
        self.manifest.write_bytes(b" " * (collect.REGIME_BYTES + 1))
        self.assertEqual(self.sample()["sources"]["regime.json"]["status"], "oversize")
        replacement = self.folder / "replacement"
        replacement.write_text(OFFER)
        self.auth.write_text(OFFER)
        parse = collect._binder

        def replace_after_open(line):
            replacement.replace(self.auth)
            return parse(line)

        with patch.object(collect, "_binder", replace_after_open):
            changed = self.sample()
            self.assertEqual(changed["binder_events"], [])
            self.assertEqual(changed["sources"]["authority.stderr"]["status"], "unavailable")

    def test_typed_privacy(self):
        stamp = 2**63 + 7
        rows = [{"event": "qgk.snapshot", "monotonic_ns": stamp, "schema": schema,
                 "gate": gate, "detail": MARKER}
                for schema, gate in [(1, "power.health.notifications"), (2, "power.suspend.blockers")]]
        rows.append({"event": MARKER, "monotonic_ns": 11})
        self.act.write_text("".join(json.dumps(row) + "\n" for row in rows)
                            + '{"event":"a","event":"b","monotonic_ns":2}\n'
                            + '{"event":"session.prepare","monotonic_ns":false}\n'
                            + mark(6).strip())
        self.auth.write_text(OFFER.strip() + " trailing\n"
                             "binder-first us=9 pid=1 role=artd name=package code=2 since_offer_us=6\n"
                             "binder-interest us=5 pid=1 role=artd name=activity code=1\n")
        self.manifest.write_text(json.dumps({"facade_offers": ["package"], "detail": MARKER}))
        result = self.sample("angle: " + MARKER + "\naudio: " + MARKER)
        self.assertNotIn(MARKER, json.dumps(result))
        self.assertEqual([s["event"] for s in result["activations"]],
                         ["qgk.snapshot", "qgk.snapshot", "other"])
        self.assertEqual([s["gate"] for s in result["activations"][:2]],
                         ["power.health.notifications", "power.suspend.blockers"])
        self.assertEqual(result["activations"][0]["monotonic_ns"], str(stamp))
        self.assertEqual(result["sources"]["activation.jsonl"]["invalid"], 3)
        self.assertEqual([s["kind"] for s in result["binder_events"]], ["binder-first", "binder-interest"])
        self.assertEqual(result["regime"], {"facade_offers": ["package"]})
        self.assertEqual(result["service_log_tail"], ["angle", "audio"])
        self.manifest.write_text("{")
        self.assertEqual(self.sample()["sources"]["regime.json"]["status"], "invalid")

    def test_report_provenance(self):
        self.auth.write_text(OFFER)
        self.act.write_text(mark(7))
        safe = self.sample()
        legacy = {"binder_events": [{"kind": "activation", "raw": MARKER}],
                  "service_log_tail": [MARKER], "regime": {"extra": MARKER}}
        bundle = self.folder / "bundle.json"
        comparison = self.folder / "compare.json"
        out = self.folder / "report.html"
        bundle.write_text(json.dumps({"apps": {"new": {"binder_qgk": safe},
                                                "old": {"binder_qgk": legacy}}}))
        comparison.write_text(json.dumps({"apps": {"old": {"binder_qgk": legacy}}}))
        with patch.object(sys, "argv", ["report", str(bundle), "--compare", str(comparison),
                                        "--out", str(out), "--repo", "<private-repo>"]):
            with contextlib.redirect_stdout(io.StringIO()):
                build_report.main()
        text = out.read_text()
        self.assertNotIn(MARKER, text, "legacy payload included")
        self.assertNotIn("EXACT authority.stderr", text)
        self.assertNotIn("EXACT stderr", text)
        self.assertIn("activation.jsonl", text)
        self.assertIn("session.prepare", text)
        self.assertIn("binder-offer", text)
        self.assertIn("Amostra", text)
        self.assertNotIn("<private-repo>", text)
        self.assertNotIn("evs.slice(0, 180)", text)
        self.assertIn("meta.truncated", text)
        self.assertIn("meta.omitted", text)
