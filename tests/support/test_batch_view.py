import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from contextlib import redirect_stdout

from batch import Case, run
from batch_events import read_events
from batch_view import Tree, frame, hyperlink, diff
from watch_batch import Panel


class View(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.panel = Panel(self.root)
        for i in range(1, 4):
            self.panel.event(dict(name=str(i), number=i, component="Android › Binder › Session",
                                  contract=f"probe {i}", status="PENDING", log=f"{i}.log"))
        self.tree = self.panel.tree

    def test_live_navigation_and_failure(self):
        self.assertEqual(len(self.tree.rows()), 1)
        self.panel.key("a")
        self.assertEqual(len(self.tree.rows()), 6)
        self.panel.key("z")
        self.panel.key("\033[C")
        self.panel.key("\033[B")
        self.assertEqual(self.tree.selected, ("Android", "Binder"))
        self.panel.event(dict(name="1", status="RUNNING"))
        self.assertEqual(len(self.tree.rows()), 2)
        self.panel.event(dict(name="1", status="FAILED", seconds=1.25))
        self.panel.event(dict(name="2", status="BLOCKED"))
        self.panel.event(dict(name="3", status="APPROVED"))
        self.assertEqual(self.tree.rows()[0][1], {"APPROVED": 1, "FAILED": 1, "BLOCKED": 1})
        self.assertEqual(len(self.tree.rows()), 6)
        self.panel.key("f")
        self.assertEqual(len(self.tree.rows()), 4)
        self.panel.key("f")
        self.panel.key("/")
        self.panel.key("probe 3")
        self.panel.key("\r")
        self.assertEqual(self.tree.rows()[-1][0], "3")
        self.panel.key("\033")
        self.panel.key("s")
        self.assertEqual(len(self.tree.rows()), 1)
        self.panel.event(dict(done=True))
        self.assertTrue(self.tree.done)

    def test_links_details_mouse_and_partial_lines(self):
        self.panel.key("a")
        lines, visible = frame(self.tree, 100, 20, 0)
        self.assertIn("SHOW LOG", "".join(lines))
        self.assertIn("a%20b", hyperlink(self.root / "a b"))
        self.assertEqual(diff(lines, lines), "")
        plain, _ = frame(self.tree, 60, 20, 0, links=False, color=False)
        self.assertNotIn("\033", "".join(plain))
        self.assertTrue(all(len(row) <= 60 for row in plain))
        self.panel.visible = visible
        self.panel.key("\033[<0;4;6M")
        self.assertIn("1.log", self.panel.detail[0])
        self.panel.key("q")
        self.assertFalse(self.panel.detail)
        stream = io.StringIO('{"name":"a"}\n{"name":')
        self.assertEqual(list(read_events(stream)), [{"name": "a"}])
        self.assertEqual(list(read_events(stream)), [])
        self.tree.items["1"]["log"] = "../outside"
        with self.assertRaises(ValueError):
            self.tree.log("1")

    def test_redirected_runner_and_journal_agree(self):
        path = self.root / "batch"
        out = io.StringIO()
        with redirect_stdout(out):
            code = run([[Case("one", "A", "test", lambda p: p.mkdir())]], path)
        self.assertEqual(code, 0)
        self.assertNotIn("\033", out.getvalue())
        tree = Tree(path)
        with (path / "events.jsonl").open() as stream:
            for event in read_events(stream):
                tree.apply(event)
        self.assertTrue(tree.done)
        self.assertEqual(tree.items["one"]["status"], json.loads((path / "results.jsonl").read_text())["status"])


if __name__ == "__main__":
    unittest.main()
