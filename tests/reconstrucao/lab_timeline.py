"""AET-245. Exercise the real report script without the browser or laboratory."""
import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

from tools.profile import build_report, collect


def reference(*values):
    phases = collect.parse_bench("bench phases_ns " + " ".join(map(str, values)))
    return dict(phases, startup_ms=sum(values) / 1e6)


class LabTimeline(unittest.TestCase):
    def render(self, sample, *queries):
        # Only skip the two DOM entry calls. Run every helper from the same
        # template as the report, with fixtures on stdin, never as JS source.
        js = build_report.HTML_TEMPLATE.split("<script>")[1].split("</script>")[0]
        js, entry, rest = js.partition("\ninitSelectors();")
        self.assertTrue(entry)
        self.assertEqual(rest.strip(), "render();")
        js = js.replace("__DATA_JSON__", '{"apps":{}}').replace("__REPO_ROOT__", '""')
        js = js.replace("__BASELINE_JSON__", "null") + """
const {sample, queries} = JSON.parse(require('node:fs').readFileSync(0, 'utf8'));
process.stdout.write(JSON.stringify(queries.map(([baseline, q]) => {
  state.q = q;
  return renderTimeline({baseline, binder_qgk: sample});
})));
"""
        data = dict(sample=build_report._safe_sample(sample), queries=queries)
        p = subprocess.run(["node", "-e", js], input=json.dumps(data), text=True,
                           capture_output=True, timeout=10, env={"PATH": os.environ["PATH"]})
        self.assertEqual(p.returncode, 0, p.stderr[:500])
        return json.loads(p.stdout)

    def test_independent_filters(self):
        stamp = 2**63 + 7
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "authority.stderr").write_text("binder-offer us=1 pid=42 name=package\n" * 251)
            mark = json.dumps({"event": "session.prepare", "monotonic_ns": stamp})
            (folder / "activation.jsonl").write_text((mark + "\n") * 252)
            sample = collect.parse_binder_and_qgk(folder, "audio: note\n" * 103)
        full, binder, marks, audio = self.render(
            sample, ({}, ""), ({}, "package"), ({}, "prepare"), ({}, "audio"))
        for page, counts in zip((full, binder, marks, audio),
                                ((250, 250, 100), (250, 0, 0), (0, 250, 0), (0, 0, 100))):
            for i, (name, shown, limit) in enumerate(zip(
                    ("authority.stderr", "activation.jsonl", "stderr"), counts, (250, 250, 100)), 1):
                label = f"{name} · {shown} exibidos de {limit} retidos · read · corte · 0 inválidos · {i} omitidos"
                self.assertTrue(label in page, label)
            self.assertEqual(page.count("<td>package</td>"), counts[0])
            self.assertEqual(page.count(f"<td>{stamp}</td>"), counts[1])
            self.assertEqual(page.count("audio"), counts[2])
        self.assertEqual(binder.count("<td>0.001 ms</td>"), 250)

    def test_complete_phases(self):
        base = reference(*(i * 10**6 for i in range(1, 10)))
        zero = reference(0, *([100000] * 8))
        full, small = self.render({}, (dict(base, valid=True, rc=0), ""), (zero, ""))
        titles = re.findall("<title>(.*?)</title>", full)
        self.assertEqual(len(titles), 9)
        for i, title in enumerate(titles, 1):
            start = i * (i - 1) // 2
            self.assertIn(f"{start}.0 ms → {start + i}.0 ms ({i}.0 ms)", title)
        self.assertEqual(small.count("<rect "), 9)
        self.assertIn('width="0.0" height="16"', small)
        self.assertIn("0.7 ms → 0.8 ms", small)

    def test_missing_and_invalid(self):
        base = reference(*([1000000] * 9))
        missing = base["phases_ms"].copy()
        del missing["spawn"]
        cases = [None, {}, dict(base, valid=False), dict(base, rc=2), dict(base, startup_ms=9.000001),
                 dict(base, phases_ms=missing), reference(*([0] * 9)), reference(-1, *([1000000] * 8)),
                 dict(base, phases_ms=dict(base["phases_ms"], spawn="1"))]
        sample = {"regime": {"offers": ["package"]}, "activations": ["raw-legacy"]}
        for page in self.render(sample, *((case, "") for case in cases)):
            self.assertIn("Fases indisponíveis", page)
            self.assertNotIn("<svg", page)
            self.assertIn("legado sem cobertura", page)
            self.assertIn('class="pill">package', page)
            self.assertNotIn("raw-legacy", page)
