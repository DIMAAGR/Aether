"""AET-241. Exercise the offline timeline and the opt-in Darwin observer."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from tools.profile import build_report


class Concurrency(unittest.TestCase):
    def test_trace_landing(self):
        js = build_report.HTML_TEMPLATE.split('<script>')[1].split('</script>')[0]
        data = dict(apps=dict(trace=dict(pkg='fixture', concurrency=dict(
            samples=[[0, [[7, [1]]]]], cores=[], duration=10, processes=1, threads=1))))
        js = js.replace('__DATA_JSON__', json.dumps(data)).replace('__BASELINE_JSON__', 'null').replace('__REPO_ROOT__', '""')
        harness = """
const main = {};
global.Option = class {};
global.document = {getElementById: id => id === "main" ? main : {add(){}},
                   querySelectorAll: () => []};
"""
        out = subprocess.run(['node', '-e', harness + js + '\nconsole.log(main.innerHTML)'],
                             capture_output=True, text=True, check=True).stdout
        self.assertIn('PID 7', out)
        self.assertNotIn('Baseline uninstrumentada', out)

    def test_cpu_overlap(self):
        from tools.profile.concurrency import window
        tree = [[1, [1]], [2, [1]]]
        rows = [[10, tree, [], 12, [[1, 20, 7], [2, 21, 3]]],
                [30, tree, [], 32, [[1, 20, 21], [2, 21, 15]]],
                [40, tree, [], 42, [[1, 22, 200], [2, 21, 14]]],
                [49, tree, [], 51, [[1, 22, 220], [2, 21, 20]]]]
        got = window(rows, 10, 50)
        self.assertEqual(got['cpu'], [[0, 22, [[1, 14], [2, 12]]]])
        self.assertEqual(len(got['samples']), 3)
        self.assertEqual(window([r[:3] for r in rows], 10, 50)['cpu'], [])

    def test_inferred_chain(self):
        page = Path('interfaces/studio/src/pages/performance/timeline.rs').read_text()
        self.assertNotIn('"critical path"', page)
        self.assertNotIn('"concurrent"', page)
        self.assertIn('"Inferred from timestamps"', page)
        self.assertIn('"critical_basis": "timestamps_only"', page)

    def test_binding(self):
        from tools.profile.concurrency import bundle
        log = "bench · quickcore · 1 (build 2) · PID 42 · x\nbench startup_ns=10 shutdown_ns=7\n"
        preview = "startup pid=42 frame=1 received=19 presented=20\n"
        rows = [[12, [[42, [1]]], []]]
        for wrong in [preview + preview, preview.replace('42', '24'), '']:
            with self.assertRaises(ValueError):
                bundle(rows, log, wrong)
        for bad in [log + log, log.replace('10 shutdown', '0 shutdown'), log + 'fatal\n']:
            with self.assertRaises(ValueError):
                bundle(rows, bad, preview)
        # A matching worker PID alone cannot establish the observing root.
        with self.assertRaises(ValueError):
            bundle(rows, log, preview)

    def test_window(self):
        from tools.profile.concurrency import window
        rows = [[9, [[1, [3]]], [[0, 0]]],
                [10, [[1, [1, 3]]], [[10, 20]]],
                [15, [[1, [1]], [2, [3]]], [[12, 22]]],
                [20, [[2, [1, 1, 1]]], [[12, 22]]]]
        got = window(rows, 10, 20)
        self.assertEqual((got['processes'], got['threads']), (2, 2))
        self.assertEqual(got['cores'], [[0, 5, 0, 2, 4]])
        self.assertEqual(got['samples'][0], [0, [[1, [1, 3]]]])
        for bad in (rows[::-1], [[15, [[1, [9]]], []]], [[15, [[1, [True]]], []]]):
            with self.assertRaises(ValueError):
                window(bad, 10, 20)

    def test_observer(self):
        with tempfile.TemporaryDirectory() as d:
            binary = Path(d) / 'observe'
            path = Path(d) / 'samples'
            subprocess.run(['cc', '-Wall', '-Werror', 'tools/profile/observe.c', '-o', binary], check=True)
            command = [binary, path, '/bin/sh', '-c', 'sleep 0.15; exit 7']
            self.assertEqual(subprocess.run(command).returncode, 7)
            data = list(map(json.loads, path.read_text().splitlines()))
            self.assertTrue(any(len(r[1]) > 1 for r in data))
            self.assertTrue(any(t for r in data for _, t in r[1]))
            self.assertTrue(any(r[2] for r in data))
            self.assertTrue(all(r[3] >= r[0] and r[4] for r in data))
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 7)
            self.assertEqual(len(data), len(path.read_text().splitlines()))

    def test_timeline(self):
        js = build_report.HTML_TEMPLATE.split('<script>')[1].split('</script>')[0].split('\ninitSelectors();')[0]
        js = js.replace('__DATA_JSON__', '{"apps":{}}').replace('__BASELINE_JSON__', 'null').replace('__REPO_ROOT__', '""')
        js += """
const trace = {duration:20, processes:1, threads:2, samples:[[5,[[42,[1,3]]]]], cores:[[5,10,0,1,2]], cpu:[[5,15,[[42,12]]]]};
console.log(renderTimeline({concurrency:trace}));
"""
        out = subprocess.run(['node', '-e', js], capture_output=True, text=True, check=True).stdout
        for label in ('PID 42', 'T2', 'CPU 0', '50%', 'espera', 'host', 'T0', '1.20×'):
            self.assertIn(label, out)
