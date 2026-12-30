"""Offline Core v2 captures must keep the time base, hierarchy and missing values."""
import json
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from tools.profile import build_report


def capture():
    def event(span, parent, thread, start, end):
        origin = 2**60
        return dict(name="launch.select", module="app", file="src/app.rs", line=5,
                    thread=str(thread), trace="2", span=str(span), parent=parent,
                    start_ns=str(origin+start), end_ns=str(origin+end),
                    inclusive_ns=str(end-start), exclusive_ns="3", critical_ns=None,
                    cpu_ns=None, wait_ns=None, allocations=None, bytes="0", outcome="Ok")

    return dict(v=2, mode="Trace", pid=11, session="private", closed=True, fragmented=False,
                loss=dict(full="0", disconnected="0", invalid="0", depth="0"),
                expired=False, discarded="0", events=[
                    event(2, "1", 9, 5, 8), event(1, None, 8, 1, 11)])


class CoreTimeline(unittest.TestCase):
    def test_core_export(self):
        from .profile_tree import CAPTURE, compile_and_run
        report, = compile_and_run(CAPTURE + r"""
fn main() {
    let capture = begin(Mode::Trace, Limits::default());
    profile::observe(&capture, stages::routing::thread_identity(), 6, || {
        stages::timed("outer", || {
            tick(1);
            let link = stages::link();
            std::thread::spawn(move || link.run(|| {
                stages::timed("worker", || tick(7));
            })).join().unwrap();
            tick(2);
        });
    });
    show(capture);
}
""")
        graph = self.read(report)
        self.assertFalse(graph['partial'])
        spans = {r['name']: r for r in graph['rows']}
        self.assertNotEqual(spans['outer']['thread'], spans['worker']['thread'])
        self.assertEqual(spans['outer']['span'], spans['worker']['parent'])
        self.assertEqual(spans['worker']['inclusive_ns'], 7)
        self.assertEqual(spans['outer']['exclusive_ns'], '10')

    def read(self, record):
        with TemporaryDirectory() as folder:
            path = Path(folder)/'trace.json'
            path.write_text(json.dumps(record))
            return build_report._report_data(path)['apps']['trace']['spans']

    def test_relationships(self):
        record = capture()
        graph = self.read(record)
        self.assertNotIn('private', json.dumps(graph))
        self.assertEqual(graph['duration'], 10)
        self.assertFalse(graph['partial'])
        self.assertEqual(graph['rows'][0]['parent'], '1')
        self.assertEqual(graph['rows'][0]['offset'], 4)
        self.assertIsNone(graph['rows'][0]['cpu_ns'])
        record['events'].pop()
        self.assertTrue(self.read(record)['partial'])
        record = capture()
        record['loss']['full'] = '1'
        self.assertTrue(self.read(record)['partial'])

    def test_invalid(self):
        for field, value in [('name', '</script>'), ('span', '1'), ('parent', '2'),
                             ('thread', '0'), ('end_ns', '1'), ('start_ns', True),
                             ('inclusive_ns', '18'), ('exclusive_ns', '12')]:
            record = capture()
            record['events'][0][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.read(record)

    def test_chart(self):
        record = capture()
        record['events'][0]['critical_ns'] = "2"
        app = dict(spans=self.read(record))
        js = build_report.HTML_TEMPLATE.split('<script>')[1].split('</script>')[0].split('\ninitSelectors();')[0]
        js = js.replace('__DATA_JSON__', '{"apps":{}}').replace('__BASELINE_JSON__', 'null').replace('__REPO_ROOT__', '""')
        js += '\nconsole.log(renderTimeline(' + json.dumps(app) + '))'
        out = subprocess.run(['node', '-e', js], capture_output=True, text=True, check=True).stdout
        for label in ('PID 11', 'T9', 'T8', 'launch.select', 'CPU', 'n/d', '2 chamadas', '#1',
                      'Estimativa temporal', '2 ns'):
            self.assertIn(label, out)
        self.assertNotIn('Binder/QGK', out)
