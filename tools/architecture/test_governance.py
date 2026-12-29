"""Exercise only the reporting coordinator with a synthetic checkout and no builder."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from tools.architecture import governance

ROW = b"file\torigin\tmethod\tsites\tgroups\toccurrences\tmacros\tloop_sites\twait_sites\tstatus\tevidence\nfile.rs\t5:1\topen\t1\t0\t0\t0\t0\t0\tkept\tnote.md\n"


class Governance(unittest.TestCase):
    def test_profiles(self):
        features = {
            "default": ["client"], "client": ["base", "dep:c", "c/x", "optional?/foo"],
            "base": [], "telemetry": [], "diagnostic": ["client"],
        }
        matrix = governance.profiles(features)
        self.assertEqual(matrix["no-default"], ())
        self.assertEqual(matrix["default"], ("base", "client", "default"))
        self.assertEqual(matrix["diagnostic+telemetry"], ("base", "client", "diagnostic", "telemetry"))
        self.assertEqual(matrix["no-default+telemetry"], ("telemetry",))
        self.assertEqual(governance.profiles({"telemetry": []})["default"], ())
        with self.assertRaises(ValueError):
            governance.profiles({"client": ["typo"], "telemetry": []})

    def reports(self, *, build=0, failures=False, consumers=0):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        out = root / "evidence"
        (root / "Cargo.toml").write_text("[features]\ntelemetry=[]\nkeystore=[]\n")
        for interface in ("admin", "settings", "studio"):
            (root / "interfaces" / interface).mkdir(parents=True)
        for relative in governance.site_catalog.ROOTS.values():
            source = root / relative
            source.parent.mkdir(exist_ok=True, parents=True)
            source.write_bytes(b"fn f(){}")
        commands = []

        def run(cmd, *, cwd, stdout, stderr, check):
            self.assertFalse(check)
            self.assertNotIn("test", cmd)
            commands.append(cmd)
            result = 0
            data = b"call-file\tfile.rs\t4\n"
            if cmd[0] == "cargo":
                result = build
            elif "--sites" in cmd:
                target, *features = cmd[2:]
                relative = governance.site_catalog.ROOTS[target]
                data = (f"site-run\t1\t{target}\t{','.join(features)}\n"
                        f"site-file\t{relative}\t8\t\n"
                        f"site-body\t{relative}\t1:4\tf\t1:8\tfn\t-\nsite-end\t3\n").encode()
            elif any(str(x).endswith("consumers.py") for x in cmd):
                self.assertEqual(cmd[-1], "check")
                result = consumers
            elif "check" in cmd:
                data = b""
            elif any(str(x).endswith("migration.py") for x in cmd):
                result = int(failures)
            elif "--calls" in cmd and Path(cwd).name == "studio" and failures:
                data, result = b"partial\xff", 12
            elif any(str(x).endswith("review.py") for x in cmd):
                self.assertTrue(Path(cmd[-1]).is_file())
                data = ROW.replace(b"kept", b"pending") if failures and "admin" in cmd else ROW
            elif cmd[-1] == "keystore" and failures:
                result = 7
            stdout.write(data)
            stderr.write(b"diagnostic\xff\n")
            return subprocess.CompletedProcess(cmd, result)

        status = governance.collect(root, out, run)
        records = [json.loads(line) for line in (out / "results.jsonl").read_text().splitlines()]
        by_name = {r["name"]: r for r in records}
        self.assertEqual(len(records), len(by_name))
        self.assertEqual(len(commands), sum(r["code"] is not None for r in records))
        with self.assertRaises(FileExistsError):
            governance.collect(root, out, run)
        return status, by_name, out, commands

    def test_results(self):
        status, rows, out, commands = self.reports(failures=True)
        self.assertNotEqual(status, 0)
        self.assertEqual(rows["review-admin"]["code"], 0)
        self.assertEqual(rows["review-admin"]["status"], "incomplete")
        self.assertEqual(rows["calls-studio"]["code"], 12)
        self.assertEqual(rows["review-studio"]["status"], "blocked")
        self.assertIsNone(rows["review-studio"]["code"])
        self.assertEqual(rows["review-settings"]["status"], "passed")
        self.assertEqual(rows["migration"]["code"], 1)
        self.assertEqual((out / "calls-studio.stdout").read_bytes(), b"partial\xff")
        self.assertEqual((out / "calls-studio.stderr").read_bytes(), b"diagnostic\xff\n")
        self.assertEqual(rows["calls-studio"]["cwd"], "interfaces/studio")
        self.assertIn(7, [r["code"] for r in rows.values()])
        status, rows, _, commands = self.reports()
        self.assertEqual(status, 0)
        self.assertEqual(sum(r["name"].startswith("graph-") for r in rows.values()), 4)
        self.assertEqual(sum("--calls" in cmd for cmd in commands), 4)
        self.assertEqual(sum("--macro-arguments" in cmd for cmd in commands), 4)
        for data in (b"", ROW.splitlines(keepends=True)[0], ROW.replace(b"kept", b"recheck"),
                     ROW.replace(b"kept", b"unknown"), ROW.replace(b"note.md", b"")):
            self.assertFalse(governance.complete(data))

    def test_frozen_inputs(self):
        # Preserving the frozen bytes alone cannot detect a changed include.
        status, rows, out, _ = self.reports(consumers=1)
        self.assertNotEqual(status, 0)
        self.assertEqual(rows["legacy"]["status"], "passed")
        self.assertEqual(rows["consumers"]["code"], 1)
        self.assertEqual(rows["review-core"]["status"], "passed")
        self.assertEqual((out / "consumers.stderr").read_bytes(), b"diagnostic\xff\n")
        status, rows, _, _ = self.reports(build=9)
        self.assertEqual(rows["consumers"]["status"], "passed")

    def test_workflow(self):
        # Parse as YAML with the system Ruby on macOS. No service or action runs.
        workflow = Path(__file__).resolve().parents[2] / ".github/workflows/architecture.yml"
        code = 'require "yaml";require "json";puts JSON.generate(YAML.safe_load(File.read(ARGV[0])))'
        doc = json.loads(subprocess.check_output(["ruby", "-e", code, workflow]))
        self.assertEqual(set(doc["on"]), {"workflow_dispatch"})
        self.assertEqual(doc["permissions"], {"contents": "read"})
        self.assertEqual(set(doc["jobs"]), {"report"})
        job = doc["jobs"]["report"]
        self.assertNotIn("permissions", job)
        steps = job["steps"]
        self.assertFalse(steps[0]["with"]["persist-credentials"])
        self.assertIn("!cancelled()", steps[-1]["if"])
        self.assertIn("actions/upload-artifact@", steps[-1]["uses"])
        for step in steps:
            self.assertFalse(step.get("continue-on-error"))
            if "uses" in step:
                self.assertRegex(step["uses"], r"^actions/(checkout|upload-artifact)@[a-f0-9]{40}$")
        commands = "\n".join(s.get("run", "") for s in steps)
        self.assertIn("tools/architecture/governance.py", commands)
        self.assertIn("sha256sum --check", commands)
        self.assertIn("39cb97f3b24b4a8d464051051b53abf9fa4620d152e9e99250bc1c6acd15091b", commands)
        self.assertNotRegex(commands, r"(cargo test|git push|gh release|[|][|] true)")

    def test_build_failure(self):
        status, rows, out, commands = self.reports(build=9)
        self.assertNotEqual(status, 0)
        self.assertEqual(rows["build"]["code"], 9)
        self.assertEqual(rows["legacy"]["status"], "passed")
        self.assertEqual(rows["migration"]["status"], "passed")
        self.assertEqual(rows["review-core"]["status"], "blocked")
        self.assertFalse(any("--calls" in cmd or "--macro-arguments" in cmd for cmd in commands))

    def test_schema(self):
        self.assertTrue(governance.complete(ROW))
        self.assertTrue(governance.complete(ROW.replace(b"kept", b"changed")))
        for data in (ROW.replace(b"file.rs", b""), ROW.replace(b"note.md", b"-"),
                     ROW.replace(b"5:1", b""), ROW.replace(b"open", b""),
                     ROW.replace(b"method", b"wrong"), ROW.replace(b"note.md", b"note.md\textra")):
            with self.subTest(data=data):
                self.assertFalse(governance.complete(data))
