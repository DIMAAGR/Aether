from pathlib import Path
import tomllib
import unittest

from plan import STAGES, identity, plan, stage, title, version

BETA = ("1.0.0+2", "beta")


class ReleasePlan(unittest.TestCase):
    def test_cli_and_dashboard_ship_the_same_build(self):
        root = Path(__file__).resolve().parents[2]
        expected = version((root / "Cargo.toml").read_text())
        for folder in (root, root / "tests/support/dashboard"):
            with self.subTest(folder=folder.name):
                package = tomllib.loads((folder / "Cargo.toml").read_text())["package"]
                locked = tomllib.loads((folder / "Cargo.lock").read_text())["package"]
                self.assertEqual(package["version"], expected)
                self.assertEqual([p["version"] for p in locked if p["name"] == package["name"]],
                                 [expected])

    def test_push(self):
        for old in (("1.0.0+1", "beta"), ("0.9.0+2", "beta"), None):
            self.assertEqual(plan(BETA, "refs/heads/main", old), "v1.0.0-beta+2")

    def test_a_new_stage_is_a_new_release(self):
        names = [plan(("1.0.0+2", s), "refs/heads/main", ("1.0.0+2", "")) for s in STAGES]
        self.assertEqual(names, ["v1.0.0-alpha+2", "v1.0.0-beta+2", "v1.0.0-rc+2", "v1.0.0+2"])
        self.assertEqual([title("1.0.0+2", s) for s in STAGES],
                         ["Aether 1.0.0 Alpha", "Aether 1.0.0 Beta", "Aether 1.0.0 Pre-release", "Aether 1.0.0"])

    def test_no_publication(self):
        self.assertEqual(plan(BETA, "refs/heads/main", BETA), "")
        self.assertEqual(plan(BETA, "refs/heads/topic", None), "")

    def test_manual_draft(self):
        self.assertEqual(plan(BETA, "refs/heads/main", BETA, True), "v1.0.0-beta+2")
        self.assertEqual(plan(BETA, "refs/heads/topic", BETA, True), "")

    def test_tag_aliases(self):
        for tag in ("v1.0.0-beta", "v1.0.0-beta+2"):
            self.assertEqual(plan(BETA, "refs/tags/" + tag, None), "v1.0.0-beta+2")
        for tag in ("v1.0.0", "v1.0.0+2", "v1.0.0-alpha+2", "v1.0.1-beta", "v1.0.0-beta+3"):
            with self.assertRaises(ValueError):
                plan(BETA, "refs/tags/" + tag, None)

    def test_manifest(self):
        for bad in ("1.0+2", "01.0.0+1", "1.0.0+0", "1.0.0+01", "1.0.0", "1.0.0+2a"):
            with self.assertRaises(ValueError):
                version(f'[package]\nversion = "{bad}"')
        old = '[package]\nversion = "1.0.0+2"\n'
        self.assertEqual(identity(old), ("1.0.0+2", ""))
        with self.assertRaises(ValueError):
            stage(old + '[package.metadata.aether]\nstage = "gamma"')
        # This checkout must always say how far it was proven.
        self.assertIn(stage(Path(__file__).parents[2].joinpath("Cargo.toml").read_text()), STAGES)
