import hashlib
import json
import unittest
from counter_board import board, render, DOC, E


class CounterBoard(unittest.TestCase):
    def test_provenance(self):
        pages = board()
        self.assertEqual(len(pages), 17)
        self.assertEqual([len(pages[i][-1]) for i in (0, 3, 6, 8, 12, 13)], [17, 146, 181, 10, 16, 17])
        for _, _, source, _, items in pages:
            self.assertTrue((DOC / source.split("#")[0]).is_file(), source)
            for name, _, _, width, start, _, _, *links in items:
                for link in links:
                    self.assertTrue((DOC / link.split("#")[0]).is_file(), link)
                self.assertTrue(0 <= width <= 1.001 and 0 <= start <= 1-width+.001, name)

    def test_frames(self):
        root = E / "043/35ab"
        data = json.loads((root / "clicks.json").read_text())
        self.assertEqual([c["value"] for c in data["counts"]], [0, 1, 2])
        for c in data["counts"]:
            self.assertEqual(hashlib.sha256((root / c["png"]).read_bytes()).hexdigest(), c["sha256"])

    def test_up_to_date(self):
        self.assertEqual(render(), (DOC / "counter_execution_audit.html").read_text())


if __name__ == "__main__":
    unittest.main()
