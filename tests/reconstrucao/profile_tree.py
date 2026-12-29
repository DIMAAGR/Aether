"""AET-244. Verdicts, thread handoff and derived times through the real bridge.

The mount of profile_gate supplies the actual stages, collector and exporter
with a manual clock. No session, application or guest takes part."""
import subprocess
import tempfile
import unittest
from pathlib import Path

from .allocations import FRESH_COUNTER
from .profile_gate import compile_and_run
from .selecao import ROOT, function

CAPTURE = r"""
use crate::core::services::telemetry::activation::Mode;
fn tick(n: u64) { CLOCK.fetch_add(n, Relaxed); }
fn begin(mode: Mode, limits: Limits) -> Capture {
    Capture::start(Context{session:1,generation:2,process:3,pid:27}, mode,
        || process::clock_ns(process::Clock::BootTime).unwrap() as u64, limits).unwrap()
}
fn show(capture: Capture) {
    println!("{}", String::from_utf8(capture.finish().unwrap().json).unwrap());
}
"""


def by_name(report, key="events"):
    return {row["name"]: row for row in report[key]}


class ProfileTree(unittest.TestCase):
    def test_verdict(self):
        detailed, grouped, partial = compile_and_run(CAPTURE + r"""
fn work() {
    let text = String::from("borrow");
    assert_eq!(stages::timed_result("good", 5, || { tick(2); Ok::<_, u8>(text.as_str()) }), Ok("borrow"));
    assert_eq!(stages::timed_result("bad", 0, || { tick(3); Err::<(), _>(9u8) }), Err(9));
    assert_eq!(stages::timed("opaque", || { tick(4); Err::<(), _>(7u8) }), Err(7));
}
fn main() {
    work();
    assert_eq!(CALLS.load(Relaxed), 0);
    for mode in [Mode::Detailed, Mode::Aggregate] {
        let capture = begin(mode, Limits::default());
        profile::observe(&capture, 1, 1, work);
        show(capture);
    }
    let capture = begin(Mode::Detailed, Limits { events: 1, ..Limits::default() });
    profile::observe(&capture, 1, 1, work);
    show(capture);
}
""")
        events = by_name(detailed)
        self.assertEqual({n: e["outcome"] for n, e in events.items()},
                         {"good": "Ok", "bad": "Error", "opaque": "Returned"})
        self.assertEqual(events["good"]["bytes"], "5")
        # The module follows the caller's file and is no longer the adapter's.
        self.assertEqual({e["module"] for e in events.values()}, {"probe"})
        methods = by_name(grouped, "methods")
        self.assertEqual({n: (m["errors"], m["unclassified"]) for n, m in methods.items()},
                         {"good": ("0", "0"), "bad": ("1", "0"), "opaque": ("0", "1")})
        self.assertEqual(partial["discarded"], "2")

    def test_handoff(self):
        detailed, grouped, late, identity = compile_and_run(CAPTURE + r"""
use std::sync::Barrier;
fn work() {
    stages::timed("outer", || {
        tick(1);
        let together = Barrier::new(2);
        std::thread::scope(|pool| {
            for name in ["left", "right"] {
                let link = stages::link();
                let together = &together;
                pool.spawn(move || link.run(|| {
                    // Both children are open at once while the clock moves.
                    stages::timed(name, || {
                        together.wait();
                        if name == "left" { tick(10); }
                        together.wait();
                        stages::timed("leaf", || ());
                    });
                }));
            }
            pool.spawn(|| stages::mark("stranger"));
        });
        tick(4);
    });
}
fn main() {
    for mode in [Mode::Detailed, Mode::Aggregate] {
        let capture = begin(mode, Limits::default());
        profile::observe(&capture, stages::routing::thread_identity(), 6, work);
        show(capture);
    }
    let capture = begin(Mode::Detailed, Limits::default());
    let link = profile::observe(&capture, 1, 1, || stages::link());
    show(capture);
    let before = CALLS.load(Relaxed);
    assert_eq!(link.run(|| stages::timed("revoked", || 42)), 42);
    assert_eq!(CALLS.load(Relaxed), before);
    stages::link().run(|| stages::mark("nothing"));
    let own = stages::routing::thread_identity();
    assert_eq!(own, stages::routing::thread_identity());
    let other = std::thread::spawn(stages::routing::thread_identity).join().unwrap();
    println!("[{own},{other}]");
}
""")
        self.assertNotEqual(*identity)
        events = by_name(detailed)
        self.assertNotIn("stranger", events)
        outer, left, right = (events[n] for n in ("outer", "left", "right"))
        self.assertEqual(outer["thread"], str(identity[0]))
        self.assertEqual(len({outer["thread"], left["thread"], right["thread"]}), 3)
        self.assertEqual({left["parent"], right["parent"]}, {outer["span"]})
        self.assertEqual({e["trace"] for e in detailed["events"]}, {"6"})
        self.assertFalse(detailed["fragmented"])
        # Concurrent children never reduce or multiply the caller's own time.
        self.assertEqual((outer["inclusive_ns"], outer["exclusive_ns"]), ("15", "15"))
        leaves = [e for e in detailed["events"] if e["name"] == "leaf"]
        self.assertEqual({e["parent"] for e in leaves}, {left["span"], right["span"]})
        for e in leaves:
            parent = left if e["parent"] == left["span"] else right
            self.assertEqual(e["thread"], parent["thread"])
        self.assertEqual(by_name(grouped, "methods")["outer"]["exclusive_ns"], "15")
        # A link that nobody ran leaves work unaccounted for.
        self.assertTrue(late["fragmented"])
        self.assertEqual(late["events"], [])

    def test_disabled(self):
        source = (ROOT / "src/platforms/macos/stages.rs").read_text().split("#[cfg(test)]")[0]
        for needle, counter in [("ON.load(Ordering::Relaxed)", "LOADS"), ("OUTPUT.lock()", "LOCKS")]:
            self.assertIn(needle, source)
            source = source.replace(needle, "{crate::" + counter + ".fetch_add(1, crate::Relaxed); " + needle + "}")
        body = FRESH_COUNTER + r"""
static LOADS:AtomicUsize=AtomicUsize::new(0);
static LOCKS:AtomicUsize=AtomicUsize::new(0);
static CLOCKS:AtomicUsize=AtomicUsize::new(0);
mod process {
    pub enum Clock { Monotonic, Realtime, ThreadCpuTime }
    pub fn clock_ns(_:Clock)->std::io::Result<i64>{ Ok(crate::CLOCKS.fetch_add(1,crate::Relaxed) as i64) }
}
mod stages {
""" + source + r"""
}
fn main() {
    let mut calls=0;
    FRESH.store(0,Relaxed);
    for _ in 0..64 {
        assert_eq!(stages::timed_result("error",3,||{calls+=1;Err::<(),u8>(3)}),Err(3));
        stages::link().run(||calls+=1);
    }
    let seen=(FRESH.load(Relaxed),LOADS.load(Relaxed),CLOCKS.load(Relaxed),LOCKS.load(Relaxed));
    let links=if cfg!(feature="telemetry"){64}else{0};
    assert_eq!((calls,seen),(128,(0,64+links,0,0)));
    // The v1 writer keeps its clocks and record whatever the verdict is.
    stages::enable();
    let before=CLOCKS.load(Relaxed);
    assert!(stages::timed_result("error",3,||Err::<(),u8>(3)).is_err());
    assert_eq!(CLOCKS.load(Relaxed)-before,4);
}
"""
        for flags in ([], ["--cfg", 'feature="telemetry"']):
            with tempfile.TemporaryDirectory() as temp:
                Path(temp, "pilot.rs").write_text("#![allow(dead_code, unused_imports)]\n" + body)
                subprocess.run(["rustc", "--edition=2024", *flags, "pilot.rs"], cwd=temp, check=True)
                subprocess.run(["./pilot"], cwd=temp, check=True, timeout=10)

    def test_aggregate_exclusive(self):
        whole, partial = compile_and_run(CAPTURE + r"""
fn work() {
    for _ in 0..2 {
        stages::timed("outer", || {
            tick(1);
            stages::timed("inner", || { tick(5); stages::mark("point"); stages::timed("leaf", || tick(2)); });
            stages::timed("inner", || tick(3));
            tick(4);
        });
    }
}
fn main() {
    for events in [64, 9] {
        let capture = begin(Mode::Aggregate, Limits { events, ..Limits::default() });
        profile::observe(&capture, 1, 1, work);
        show(capture);
    }
}
""")
        methods = by_name(whole, "methods")
        # Two "inner" sites have different lines and keep separate rows.
        rows = [(m["name"], m["total_ns"], m["exclusive_ns"]) for m in whole["methods"]]
        self.assertEqual(sorted(rows), [("inner", "14", "10"), ("inner", "6", "6"), ("leaf", "4", "4"),
                                        ("outer", "30", "10"), ("point", "0", "0")])
        self.assertEqual(methods["outer"]["max_ns"], "15")
        # One refused event makes every own time unknown, never smaller.
        self.assertEqual({m["exclusive_ns"] for m in partial["methods"]}, {None})

    def test_critical(self):
        whole, partial = compile_and_run(CAPTURE + r"""
use crate::core::services::telemetry::Handoff;
fn main() {
    for quota in [64, 3] {
        let capture = begin(Mode::Detailed, Limits { events: quota, ..Limits::default() });
        // Fixed interleaving: two producers, one clock, one real thread.
        let main = capture.owned_producer(1, 1);
        let site = |name| Site { name, module: "probe", file: "probe.rs", line: 1 };
        main.timed(site("root"), 0, || {
            tick(10);
            let slow = main.handoff().unwrap().adopt(2);
            let fast = main.handoff().unwrap().adopt(3);
            slow.timed(site("slow"), 0, || {
                tick(5);
                fast.timed(site("fast"), 0, || tick(20));
                slow.timed(site("deep"), 0, || tick(30));
                tick(1);
            });
            tick(7);
            main.timed(site("tail"), 0, || tick(3));
        });
        drop(main);
        show(capture);
    }
}
""")
        events = by_name(whole)
        critical = {n: int(e["critical_ns"]) for n, e in events.items()}
        # fast runs beside slow, so its 20 are not added to the path.
        self.assertEqual(critical, {"root": 17, "slow": 26, "deep": 30, "fast": 0, "tail": 3})
        self.assertEqual(sum(critical.values()), int(events["root"]["inclusive_ns"]))
        self.assertEqual({e["critical_ns"] for e in partial["events"]}, {None})

    def test_identity(self):
        source = (ROOT / "src/core/app/activity/visual/profiling.rs").read_text()
        report, thread = compile_and_run(r"""
mod opening {
    use super::{io, profile, stages::{self, timed}};
    use crate::core::contracts::telemetry::Context;
    use crate::core::services::telemetry::activation::{Binding, Mode};
    mod process {
        pub struct Usage { pub ri_proc_start_abstime: u64 }
        pub struct Sample { pub usage: Usage }
        pub fn current_usage() -> std::io::Result<Sample> {
            Ok(Sample { usage: Usage { ri_proc_start_abstime: 77_001 } })
        }
    }
""" + function(source, "context") + function(source, "measure") + r"""
    pub fn run() {
        let binding = Binding { owner:1, volume:(1,2), instance:[6;16], generation:9, session:None };
        let capture = profile::start(context(binding, 5), Mode::Detailed).unwrap();
        let (value, json) = measure(capture, || Err::<(), io::Error>(io::ErrorKind::NotFound.into()));
        assert_eq!(value.unwrap_err().kind(), io::ErrorKind::NotFound);
        println!("{}", String::from_utf8(json.unwrap()).unwrap());
    }
}
fn main() { opening::run(); println!("{}", stages::routing::thread_identity()); }
""")
        event, = report["events"]
        self.assertEqual(event["outcome"], "Error")
        self.assertEqual(event["thread"], str(thread))
        self.assertEqual(report["process"], "77001")


class Opening(unittest.TestCase):
    def test_refusal(self):
        opening = (ROOT / "src/interfaces/cli/profile/opening.rs").read_text().split("#[cfg(test)]")[0]
        request = (ROOT / "src/interfaces/cli/profile/request.rs").read_text()
        types = request[request.index("#[derive(Clone, Debug, PartialEq, Eq)]\npub(crate) struct CoreRequest"):
                        request.index("#[derive(Clone, Copy, PartialEq, Eq)]\npub(super) enum Source")]
        code = r"""
#![allow(dead_code, unused_imports)]
extern crate self as aether;
pub mod activity {
    #[derive(Clone, Copy, Debug, PartialEq)] pub enum ProfileMode { Aggregate, Detailed, Trace }
    #[derive(Clone, Copy)] pub enum Regime { QuickCore }
    impl Regime { pub fn parse(_: &str) -> Option<Self> { None } }
    pub fn launch_profiled(_: &str, _: Regime, _: (ProfileMode, Option<u64>)) -> std::io::Result<(bool, Vec<u8>)> { panic!() }
}
mod interfaces { pub mod cli {
    pub mod exit { pub const OK:i32=0; pub const USAGE:i32=2; pub const REJECTED:i32=3; pub const HOST:i32=4; pub const CHILD_FAILED:i32=5; }
    pub mod profile { @TYPES@ pub mod opening { @OPENING@
        pub fn check() {
            let base = CoreRequest { target: "PRIVATE_MARKER".into(), regime: None, mode: ProfileMode::Aggregate,
                focuses: vec!["all".into()], scope: None, min_duration_ns: None, metrics: vec![], format: None, out_path: None };
            use crate::interfaces::cli::profile::{Metric, Scope};
            for (option, request) in [
                ("--profile-metrics", CoreRequest { metrics: vec![Metric::Cpu], ..base.clone() }),
                ("--focus", CoreRequest { focuses: vec!["memory".into()], ..base.clone() }),
                ("--html", CoreRequest { format: Some(Format::Html), ..base.clone() }),
                ("--out", CoreRequest { out_path: Some("PRIVATE_MARKER".into()), ..base.clone() }),
            ] {
                let (mut out, mut err) = (Vec::new(), Vec::new());
                let status = execute(&request, Regime::QuickCore, &mut out, &mut err, |_, _, _| panic!("launched"));
                let text = String::from_utf8(err).unwrap();
                assert_eq!((status, out.len(), text.lines().count()), (exit::USAGE, 0, 1));
                assert!(text.contains(&format!("{option} ")), "{option}: {text}");
                assert!(!text.contains("PRIVATE_MARKER"));
            }
            let accepted = execute(&base, Regime::QuickCore, io::sink(), io::sink(), |_, _, mode| {
                assert_eq!(mode, CaptureMode::Aggregate);
                Ok((true, b"{}".to_vec()))
            });
            assert_eq!(accepted, exit::OK);
        }
    } }
} }
fn main() { interfaces::cli::profile::opening::check(); }
""".replace("@TYPES@", types).replace("@OPENING@", opening.replace("//!", "//"))
        with tempfile.TemporaryDirectory() as temp:
            Path(temp, "pilot.rs").write_text(code)
            subprocess.run(["rustc", "--edition=2024", "pilot.rs"], cwd=temp, check=True)
            subprocess.run(["./pilot"], cwd=temp, check=True, timeout=10)
