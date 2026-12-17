import json
from pathlib import Path
import tempfile
import unittest

from visual_replay import plan, recording


class Replay(unittest.TestCase):
    def test_archive_has_to_match_case_and_generation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            case = root / "v6-layout"
            log = case / ("activity-" + "a" * 32)
            log.mkdir(parents=True)
            row = dict(session=log.name, name="layout", exit=0, content="verified")
            result = root / "results.jsonl"
            result.write_text(json.dumps(dict(name=case.name, status="APPROVED")))
            summary = case / "summary.json"
            for bad in [dict(name="counter"), dict(session="../bad"), dict(exit=1), dict(keyboard=True)]:
                summary.write_text(json.dumps({**row, **bad}))
                with self.assertRaises(ValueError):
                    recording(root, "layout")
            summary.write_text(json.dumps(row))
            self.assertEqual(recording(root, "layout"), (row, log))
            result.write_text(json.dumps(dict(name=case.name, status="FAILED")))
            with self.assertRaises(ValueError):
                recording(root, "layout")
            result.write_text(json.dumps(dict(name=case.name, status="APPROVED")))
            log.rmdir()
            log.symlink_to(root)
            with self.assertRaises(ValueError):
                recording(root, "layout")

    def test_independent_checks(self):
        builds, checks = plan(None, ["layout"])
        self.assertEqual(len(builds), 2)
        self.assertEqual({case.name: case.needs for case in checks}, {
            "layout-frames": (), "layout-ocr": ("vision",), "layout-pixels": ("v6-regions",)})


if __name__ == "__main__":
    unittest.main()
