import unittest

from plan import plan, version


class ReleasePlan(unittest.TestCase):
    def test_push(self):
        for old in ("0.15.0+118", "0.14.0+119", ""):
            self.assertEqual(plan("0.15.0+119", "refs/heads/main", old), "v0.15.0+119")

    def test_no_publication(self):
        self.assertEqual(plan("1.0.0+2", "refs/heads/main", "1.0.0+2"), "")
        self.assertEqual(plan("1.0.0+2", "refs/heads/topic", ""), "")

    def test_manual_draft(self):
        self.assertEqual(plan("1.0.0+2", "refs/heads/main", "1.0.0+2", True), "v1.0.0+2")
        self.assertEqual(plan("1.0.0+2", "refs/heads/topic", "1.0.0+2", True), "")

    def test_tag_aliases(self):
        for tag in ("v1.0.0", "v1.0.0+2"):
            self.assertEqual(plan("1.0.0+2", "refs/tags/" + tag, ""), "v1.0.0+2")
        for tag in ("v1.0.1", "v1.0.0+3"):
            with self.assertRaises(ValueError):
                plan("1.0.0+2", "refs/tags/" + tag, "")

    def test_manifest(self):
        for bad in ("1.0+2", "01.0.0+1", "1.0.0+0", "1.0.0+01", "1.0.0", "1.0.0+2a"):
            with self.assertRaises(ValueError):
                version(f'[package]\nversion = "{bad}"')
        self.assertEqual(version('[package]\nversion = "1.0.0+2"'), "1.0.0+2")
