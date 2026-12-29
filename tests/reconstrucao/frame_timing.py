"""AET-241. Journal anchors, bounded Studio geometry and frame dependencies."""
import unittest

from .selecao import ROOT, pilot

ADMIN = ROOT / "interfaces/admin/src/timeline.rs"
PERF = ROOT / "interfaces/studio/src/pages/performance/mod.rs"


class FrameTiming(unittest.TestCase):
    def test_receipt_is_not_startup(self):
        timeline = ADMIN.read_text().split("#[cfg(test)]")[0]
        pilot(r"""
mod sessions {
    pub struct Event { pub name: &'static str, pub ms: f64 }
    pub struct Session { pub events: Vec<Event> }
}
mod timeline {
""" + timeline + r"""
}
use sessions::{Session, Event};
fn main() {
    let pair = |start, end| Session { events: vec![
        Event { name: "activity.spawn", ms: start },
        Event { name: "worker.preview.started", ms: end },
    ] };
    let s = pair(25., 100.);
    let expected = timeline::stages(&s, None);
    assert_eq!(expected.len(), 1);
    assert_eq!(expected[0].length(), 75.);
    assert_eq!(timeline::total(&expected), 100.);
    for delta in [20., -4., f64::INFINITY, f64::NAN] {
        assert_eq!(timeline::stages(&s, Some(delta)), expected);
    }
    for other in [pair(-1., 100.), pair(5., 4.), pair(0., f64::INFINITY), pair(f64::NAN, 3.)] {
        assert!(timeline::stages(&other, None).is_empty());
    }
    assert_eq!(timeline::total(&timeline::stages(&pair(0., 0.5), None)), 0.5);
}
""")

    def test_bounded_axis(self):
        source = PERF.with_name("timeline.rs").read_text()
        scale = source[source.index("let step = ["):source.index("let track =")]
        pilot(r"""
fn scale(total: f64) -> (f64, usize) {
""" + scale + r"""
    (step, lines)
}
fn main() {
    assert_eq!(scale(1.), (500., 0));
    assert_eq!(scale(3000.), (500., 6));
    assert_eq!(scale(3001.), (1000., 3));
    for total in [180000., 210000., 1e300, f64::MAX] {
        let (step, lines) = scale(total);
        assert!((1..=6).contains(&lines), "{total} yielded {lines} intervals");
        let last = step * lines as f64;
        assert!(last.is_finite() && last <= total && last >= total / 2.);
    }
}
""")

    def test_consumer_scope(self):
        page = PERF.read_text()
        # Reconstruct the old method order for the same scope assertions.
        cut = page.index("    fn resource(")
        source = "\n".join((page[:cut], PERF.with_name("timeline.rs").read_text(),
                            page[cut:], PERF.with_name("comparison.rs").read_text()))
        startup = source.split("fn startup(", 1)[1].split("fn resource(", 1)[0]
        compare = source.split("fn compare(", 1)[1]
        resource = source.split("fn resource(", 1)[1].split("fn compare(", 1)[0]
        for block in (startup, compare):
            self.assertNotIn("frames_of(", block)
            self.assertNotIn("Frames::read(", block)
            self.assertNotIn("Time to first frame", block)
        self.assertIn("before.iter().find(|y| y.name == x.name)", compare)
        self.assertEqual(startup.count("timeline::total(&stages)"), 1)
        self.assertIn("let observed = timeline::total(&stages);", startup)
        self.assertIn('"total_ms": observed', startup)
        graphics = resource.split("4 => {", 1)[1].split("5 =>", 1)[0]
        self.assertEqual(resource.count("frames_of("), 1)
        self.assertIn("self.frames_of(s)", graphics)
        self.assertIn("first receipt to display", graphics)
