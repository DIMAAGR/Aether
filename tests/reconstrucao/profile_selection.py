"""AET-245. Trace, package scope and minimum duration of one Core opening.

The real collector, exporter, CLI adapter and reader run with a manual clock or
a synthetic Core. No application, session or guest takes part."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from .profile_gate import compile_and_run
from .profile_tree import CAPTURE, by_name
from .selecao import ROOT

# Two calls of "step" differ only in duration. "slow" outlives "opener", the
# scope that created it, so only the parent link can preserve that ancestor.
TREE = CAPTURE + r"""
// The window of a capture opens at its start, so rewind the clock before it.
fn rewind() { CLOCK.store(100, Relaxed); }
fn work(capture: &Capture) {
    CALLS.store(0, Relaxed);
    let main = capture.owned_producer(1, 1);
    let site = |name| Site { name, module: "probe", file: "probe.rs", line: 1 };
    main.timed(site("root"), 0, || {
        let slow = main.timed(site("opener"), 0, || { tick(2); main.handoff().unwrap() }).adopt(2);
        slow.timed(site("slow"), 0, || { tick(60); slow.mark(site("point")); });
        main.timed(site("step"), 0, || tick(9));
        main.timed(site("step"), 0, || { tick(40); main.timed(site("leaf"), 0, || tick(1)); });
        tick(5);
    });
}
"""


class Selection(unittest.TestCase):
    def test_events(self):
        whole, zero, some, none, seen = compile_and_run(TREE + r"""
fn main() {
    let mut seen = vec![];
    for minimum_ns in [None, Some(0), Some(41), Some(1000)] {
        rewind();
        let capture = begin(Mode::Detailed, Limits { minimum_ns, ..Limits::default() });
        work(&capture);
        let report = capture.finish().unwrap();
        seen.push((report.events, CALLS.load(Relaxed)));
        println!("{}", String::from_utf8(report.json).unwrap());
    }
    // The producer sends and times the same events whatever was requested.
    assert!(seen.iter().all(|s| *s == seen[0]), "{seen:?}");
    println!("{}", seen[0].0);
}
""")
        self.assertEqual(seen, 7)
        self.assertNotIn("selection", whole)
        self.assertEqual(zero["events"], whole["events"])
        self.assertEqual(zero["selection"], dict(min_ns="0", unit="events", total="7", selected="7"))
        self.assertEqual(some["selection"], dict(min_ns="41", unit="events", total="7", selected="4"))
        # "opener" lasted 2 and stays because "slow" hangs from it.
        self.assertEqual([e["name"] for e in some["events"]], ["opener", "slow", "step", "root"])
        # Each kept row states what the whole batch proved, unchanged.
        for row in some["events"]:
            self.assertIn(row, whole["events"])
        spans = {e["span"] for e in some["events"]}
        self.assertTrue(all(e["parent"] is None or e["parent"] in spans for e in some["events"]))
        step = by_name(some)["step"]
        self.assertEqual((step["inclusive_ns"], step["exclusive_ns"]), ("41", "40"))
        self.assertEqual((none["events"], none["selection"]["selected"]), ([], "0"))

    def test_loss(self):
        partial, = compile_and_run(TREE + r"""
fn main() {
    let capture = begin(Mode::Detailed, Limits { events: 4, minimum_ns: Some(41), ..Limits::default() });
    work(&capture);
    show(capture);
}
""")
        # The root itself was discarded. Selecting never hides that.
        self.assertEqual((partial["discarded"], partial["fragmented"]), ("3", True))
        self.assertEqual(partial["selection"], dict(min_ns="41", unit="events", total="4", selected="2"))
        self.assertEqual({e["exclusive_ns"] for e in partial["events"]}, {None})

    def test_aggregate(self):
        whole, some = compile_and_run(TREE + r"""
fn main() {
    for minimum_ns in [None, Some(41)] {
        rewind();
        let capture = begin(Mode::Aggregate, Limits { minimum_ns, ..Limits::default() });
        work(&capture);
        show(capture);
    }
}
""")
        self.assertNotIn("selection", whole)
        self.assertEqual(some["selection"], dict(min_ns="41", unit="methods", total="6", selected="3"))
        rows = by_name(some, "methods")
        self.assertEqual(sorted(rows), ["root", "slow", "step"])
        # One call qualifies the method. Its totals still cover both calls.
        self.assertEqual((rows["step"]["calls"], rows["step"]["total_ns"], rows["step"]["exclusive_ns"]),
                         ("2", "50", "49"))
        self.assertTrue(all(row in whole["methods"] for row in some["methods"]))

    def test_trace(self):
        trace, detailed, lost = compile_and_run(TREE + r"""
fn main() {
    let context = || Context { session: 1, generation: 2, process: 3, pid: 27 };
    for mode in [Mode::Trace, Mode::Detailed] {
        rewind();
        let capture = profile::start(context(), mode).unwrap();
        work(&capture);
        show(capture);
    }
    let capture = begin(Mode::Trace, Limits { events: 3, ..Limits::of(Mode::Trace) });
    work(&capture);
    show(capture);
}
""")
        self.assertEqual((trace["mode"], detailed["mode"], lost["mode"]), ("Trace", "Detailed", "Trace"))
        self.assertEqual(trace["events"], detailed["events"])
        self.assertNotIn("limits", detailed)
        bounds = {k: int(v) for k, v in trace["limits"].items()}
        self.assertEqual(set(bounds), {"queue", "events", "bytes", "duration_ns"})
        self.assertGreater(bounds["events"], 8192)
        # A full trace keeps its label and counts what it could not hold.
        self.assertEqual((lost["limits"]["events"], len(lost["events"]), lost["discarded"]), ("3", 3, "4"))
        self.assertTrue(lost["fragmented"])

    def test_trace_fits(self):
        size, limit = compile_and_run(CAPTURE + r"""
use crate::core::contracts::telemetry::{Event, Loss, Metrics, Outcome};
fn main() {
    let limits = Limits::of(Mode::Trace);
    let text: &'static str = "n".repeat(256).leak();
    let most = Some(u64::MAX);
    let event = Event {
        site: Site { name: text, module: text, file: text, line: u32::MAX },
        thread: u64::MAX, trace: u64::MAX, span: u64::MAX, parent: most, start_ns: u64::MAX, end_ns: u64::MAX,
        metrics: Metrics { bytes: u64::MAX, cpu_ns: most, wait_ns: most, allocations: most },
        outcome: Outcome::Returned,
    };
    let batch = crate::core::services::telemetry::Batch {
        context: Context { session: u64::MAX, generation: u64::MAX, process: u64::MAX, pid: u32::MAX },
        events: vec![event; limits.events], loss: Loss::default(), closed: true, fragmented: true,
    };
    let mut json = Vec::new();
    batch.write_json(&mut json, limits.bytes).unwrap();
    println!("{}\n{}", json.len(), limits.bytes);
}
""")
        # The header, the unknown derived values and the selection are smaller
        # than this margin. A full trace cannot be refused after the opening.
        self.assertLess(size + 1024 + 32 * 12_000, limit)


class Command(unittest.TestCase):
    def test_opening(self):
        """Replaces the demand of R245-RFSL1 for the three options now honoured."""
        opening = (ROOT / "src/interfaces/cli/profile/opening.rs").read_text().split("#[cfg(test)]")[0]
        request = (ROOT / "src/interfaces/cli/profile/request.rs").read_text()
        types = request[request.index("#[derive(Clone, Debug, PartialEq, Eq)]\npub(crate) struct CoreRequest"):
                        request.index("#[derive(Clone, Copy, PartialEq, Eq)]\npub(super) enum Source")]
        code = r"""
#![allow(dead_code, unused_imports)]
extern crate self as aether;
pub mod activity {
    use std::cell::Cell;
    #[derive(Clone, Copy, Debug, PartialEq)] pub enum ProfileMode { Aggregate, Detailed, Trace }
    #[derive(Clone, Copy)] pub enum Regime { QuickCore }
    impl Regime { pub fn parse(_: &str) -> Option<Self> { None } }
    thread_local! { pub static SEEN: Cell<Option<(ProfileMode, Option<u64>)>> = const { Cell::new(None) }; }
    pub fn launch_profiled(target: &str, _: Regime, what: impl Into<(ProfileMode, Option<u64>)>)
        -> std::io::Result<(bool, Vec<u8>)> {
        assert_eq!(target, "PRIVATE_MARKER");
        assert!(SEEN.replace(Some(what.into())).is_none());
        Ok((true, b"{}".to_vec()))
    }
}
mod interfaces { pub mod cli {
    pub mod exit { pub const OK:i32=0; pub const USAGE:i32=2; pub const REJECTED:i32=3; pub const HOST:i32=4; pub const CHILD_FAILED:i32=5; }
    pub mod profile { @TYPES@ pub mod opening { @OPENING@
        pub fn check() {
            use crate::interfaces::cli::profile::{Metric, Scope};
            use aether::activity::SEEN;
            let base = CoreRequest { target: "PRIVATE_MARKER".into(), regime: None, mode: ProfileMode::Aggregate,
                focuses: vec!["all".into()], scope: None, min_duration_ns: None, metrics: vec![], format: None, out_path: None };
            for (request, wanted) in [
                (base.clone(), (CaptureMode::Aggregate, None)),
                (CoreRequest { mode: ProfileMode::Trace, ..base.clone() }, (CaptureMode::Trace, None)),
                (CoreRequest { scope: Some(Scope::Package), ..base.clone() }, (CaptureMode::Aggregate, None)),
                (CoreRequest { min_duration_ns: Some(0), ..base.clone() }, (CaptureMode::Aggregate, Some(0))),
                (CoreRequest { mode: ProfileMode::Trace, scope: Some(Scope::Package), min_duration_ns: Some(7), ..base.clone() },
                 (CaptureMode::Trace, Some(7))),
            ] {
                assert_eq!(run(&request, Regime::QuickCore), exit::OK);
                assert_eq!(SEEN.take(), Some(wanted));
            }
            let full = CoreRequest { mode: ProfileMode::Trace, scope: Some(Scope::Package), min_duration_ns: Some(7), ..base };
            for (option, request) in [
                ("--profile-metrics", CoreRequest { metrics: vec![Metric::Cpu], ..full.clone() }),
                ("--focus", CoreRequest { focuses: vec!["memory".into()], ..full.clone() }),
                ("--html", CoreRequest { format: Some(Format::Html), ..full.clone() }),
                ("--out", CoreRequest { out_path: Some("PRIVATE_MARKER".into()), ..full.clone() }),
            ] {
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let status = execute(&request, Regime::QuickCore, &mut out, &mut err, |_, _, _| panic!("launched"));
                let text = String::from_utf8(err).unwrap();
                assert_eq!((status, out.len(), text.lines().count()), (exit::USAGE, 0, 1));
                assert!(text.contains(&format!("{option} ")), "{option}: {text}");
                assert!(!text.contains("PRIVATE_MARKER"));
            }
        }
    } }
} }
fn main() { interfaces::cli::profile::opening::check(); }
""".replace("@TYPES@", types).replace("@OPENING@", opening.replace("//!", "//"))
        with tempfile.TemporaryDirectory() as temp:
            Path(temp, "pilot.rs").write_text(code)
            subprocess.run(["rustc", "--edition=2024", "pilot.rs"], cwd=temp, check=True)
            subprocess.run(["./pilot"], cwd=temp, check=True, timeout=10)

    def test_next(self):
        from .profile_next_cli import PACKAGE, command

        with command() as run:
            for tail in (["--trace"], ["--profile-scope", "package"], ["--profile-min-duration", "5ms"],
                         ["--deep", "--profile-min-duration", "PRIVATE_MARKER"]):
                # The synthetic Core fails the pilot if it is ever called.
                answer = run("profile-next", "arm", PACKAGE, *tail)
                text = answer.stderr.decode()
                self.assertEqual((answer.returncode, answer.stdout), (2, b""), tail)
                option = next(t for t in tail if t.startswith("--") and t != "--deep")
                self.assertIn(f"{option} ", text.splitlines()[0])
                self.assertIn("--profile-source core", text)
                self.assertNotIn(PACKAGE, text)
                self.assertNotIn("PRIVATE_MARKER", text)
            plain = run("profile-next", "status", PACKAGE, "--trace").stderr
            self.assertEqual(plain, run("profile-next", "show", PACKAGE).stderr)


class Reader(unittest.TestCase):
    def setUp(self):
        from . import profile_openings

        self.make = profile_openings
        self.reader = profile_openings.Openings()

    def test_filtered(self):
        make, rows = self.make, self.reader.rows
        low = dict(min_ns="10", unit="events", total="5", selected="1")
        whole = make.header("Detailed", events=[make.event("a", 0, 90, "90", "90"), make.event("b", 1, 2, "1", "1")])
        some = make.header("Detailed", events=[make.event("a", 0, 90, "90", "90")], selection=low)
        self.assertEqual(rows(some)["selection"], dict(min_ns=10, unit="events", total=5, selected=1))
        self.assertIsNone(rows(whole)["selection"])
        self.assertIn("1 of 5", self.reader.tool(some).stdout)
        # Sums of the listed events are not sums of the method.
        found = rows(whole, some)
        self.assertEqual((found["comparable"], found["gone"], found["unknown"]), (False, None, ["a"]))
        everything = some | dict(selection=low | dict(min_ns="0", total="1"))
        self.assertTrue(rows(everything, everything)["comparable"])

    def test_filtered_methods(self):
        make, rows = self.make, self.reader.rows
        before = make.grouped(make.method("a", 1, 10, 10, 10), make.method("b", 1, 1, 1, 1))
        after = make.grouped(make.method("a", 1, 30, 30, 30),
                             selection=dict(min_ns="10", unit="methods", total="2", selected="1"))
        found = rows(before, after)
        # Totals of a listed method are whole. Only its absence proves nothing.
        self.assertEqual([r["name"] for r in found["regressions"]], ["a"])
        self.assertEqual((found["comparable"], found["appeared"], found["gone"]), (True, None, None))

    def test_trace(self):
        make = self.make
        limits = dict(queue="4", events="9", bytes="99", duration_ns="7")
        trace = make.header("Trace", events=[make.event("a", 0, 9, "9", "9")], limits=limits)
        found = self.reader.rows(trace)
        self.assertEqual((found["mode"], found["limits"]["events"]), ("Trace", 9))
        old = make.grouped(make.method("a", 1, 10, 10, 10))
        found = self.reader.rows(old)
        self.assertEqual((found["mode"], found["limits"]), ("Aggregate", None))
        selection = dict(min_ns="1", unit="events", total="1", selected="1")
        for bad in (trace | dict(mode="PRIVATE_MARKER"), old | dict(mode="Trace"),
                    trace | dict(limits=limits | dict(events="PRIVATE_MARKER")),
                    trace | dict(selection=selection | dict(selected="2")),
                    trace | dict(selection=selection | dict(unit="methods"))):
            answer = self.reader.tool(json.dumps(bad), code=1)
            self.assertNotIn("PRIVATE_MARKER", answer.stderr)

    def test_real_export(self):
        whole, some, trace = compile_and_run(TREE + r"""
fn main() {
    for (mode, minimum_ns) in [(Mode::Aggregate, None), (Mode::Aggregate, Some(41)), (Mode::Trace, Some(41))] {
        rewind();
        let capture = begin(mode, Limits { minimum_ns, ..Limits::of(mode) });
        work(&capture);
        show(capture);
    }
}
""")
        self.assertTrue(self.reader.rows(whole, some)["comparable"])
        self.assertFalse(self.reader.rows(whole, trace)["comparable"])
        self.assertEqual(self.reader.rows(trace)["selection"]["selected"], 4)


class Sites(unittest.TestCase):
    def test_catalogue(self):
        from tools.architecture import site_catalog

        from .site_catalog import TEXT, scan

        sources = {"src/lib.rs": TEXT}
        data = scan().replace(b"\tmark\tprocess.main\tpoint\t", b"\ttimed_result\tlaunch.admitted\tspan\t")
        call, = site_catalog.inspect(sources, "lib", (), data)["bodies"][0]["calls"]
        self.assertEqual((call["method"], call["measure"]), ("timed_result", "span"))
        for bad in (data.replace(b"\tspan\t", b"\tpoint\t"), data.replace(b"timed_result", b"timed_other")):
            with self.assertRaises(ValueError):
                site_catalog.inspect(sources, "lib", (), bad)
