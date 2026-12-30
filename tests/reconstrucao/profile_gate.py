"""AET-244. Link real Core measurements to isolated, synthetic Gate boundaries."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from .selecao import ROOT, function
from .trace_decision import source


COMMON = r"""
#![allow(dead_code, unused_imports, unused_macros)]
mod core {
    pub mod constants {
        #[path="@SRC@/core/constants/environment/mod.rs"] pub mod environment;
        #[path="@SRC@/core/constants/gates.rs"] pub mod gates;
        #[path="@SRC@/core/constants/units/mod.rs"] pub mod units;
        #[path="@SRC@/core/constants/telemetry/mod.rs"] pub mod telemetry;
    }

    pub mod contracts {
        #[path="@SRC@/core/contracts/profile_storage.rs"] pub mod profile_storage;
        #[path="@SRC@/core/contracts/telemetry.rs"] pub mod telemetry;
    }
    pub mod services {
        #[path="@SRC@/core/services/telemetry/mod.rs"] pub mod telemetry;
    }
}
use crate::core::services::telemetry::{Producer, session::{Capture, Limits}};
use crate::core::contracts::telemetry::{Context, Site};
use std::{io::{self, Write}, fs::File, sync::atomic::{AtomicU64, Ordering::Relaxed}};
static CLOCK: AtomicU64 = AtomicU64::new(100);
static CALLS: AtomicU64 = AtomicU64::new(0);
mod process {
    use super::*;
    #[derive(Debug)]
    pub enum Clock { Monotonic, ThreadCpuTime, Realtime, BootTime }
    pub fn clock_ns(c: Clock) -> io::Result<i64> {
        assert!(matches!(c, Clock::BootTime), "v1 clock {:?}",c);
        CALLS.fetch_add(1, Relaxed);
        Ok(CLOCK.load(Relaxed) as i64)
    }
    // Host facts read once by the opening context, outside the clock count.
    pub struct Usage { pub ri_proc_start_abstime: u64 }
    pub struct Sample { pub usage: Usage }
    pub fn current_usage() -> io::Result<Sample> {
        Ok(Sample { usage: Usage { ri_proc_start_abstime: 5 } })
    }
}
#[path="@SRC@/platforms/macos/stages.rs"] mod stages;
mod profile {
    use super::*;
    use std::{panic::Location, rc::Rc};
    @OBSERVER@
}
"""


def compile_and_run(body):
    adapter = (ROOT / "src/core/app/profile.rs").read_text()
    observer = adapter[adapter.index("pub(crate) fn start("):adapter.index("#[cfg(test)]")]
    code = COMMON.replace("@SRC@", str(ROOT / "src")).replace("@OBSERVER@", observer) + body
    with tempfile.TemporaryDirectory() as temp:
        path = Path(temp) / "probe.rs"
        path.write_text(code)
        subprocess.run(["rustc", "--edition=2024", "--cfg", 'feature="telemetry"', "probe.rs"],
                       cwd=temp, check=True)
        return [json.loads(line) for line in subprocess.check_output(
            ["./probe"], cwd=temp, text=True, timeout=15).splitlines()]


def grant_probe():
    hooks = source("visual/profiling")
    ticket = hooks[hooks.index("use crate::core::contracts"):hooks.index("\nimpl Ticket {\n    ///")]
    grant = source("binder_domain/grants")
    health = grant[grant.index('            "health" =>'):grant.index('            "manager" |')]
    return r"""
use std::{path::Path,process::Command};
static OPENS: AtomicU64 = AtomicU64::new(0);
static GRANTS: AtomicU64 = AtomicU64::new(0);
mod gate_trace {
    use super::*;
    pub fn destination(_: &Path) -> io::Result<File> {
        OPENS.fetch_add(1,Relaxed);
        File::open("probe.rs")
    }
}
fn grant(_: &mut Command, _: File) { GRANTS.fetch_add(1,Relaxed); }
use crate::core::constants::environment as env_keys;
mod broker {
    use super::*;
    mod process {
        use super::*;
        pub fn inherit_private_fd(_: &mut Command, _: std::os::fd::OwnedFd) -> u32 {
            GRANTS.fetch_add(1,Relaxed);
            25
        }
    }
    @BROKER@
}
struct Grants { trace: bool }
impl Grants {
    fn configure(&self, command: &mut Command, logs: &Path) {
        match "health" {
            @HEALTH@
            _ => unreachable!(),
        }
    }
}
fn decisions(full: bool, flag: bool) -> (u64,u64) {
    let mut command = Command::new("never-run");
    if flag { command.env("AETHER_TEST_ACTIVATION_TRACE","1"); }
    let dir = Path::new("unused");
    Grants{trace:full}.configure(&mut command,dir);
    broker::grant_trace(&mut command,full,dir);
    (OPENS.swap(0,Relaxed),GRANTS.swap(0,Relaxed))
}
mod opening {
    use super::{io, process, profile, stages::{self,timed}, decisions, CALLS, Relaxed};
    enum Environment { Installed }
    enum Mode { Consumer }
    enum Window { Interactive(u16) }
    enum LaunchLogs { Off, Full }
    pub enum Regime { SystemServer }
    @TICKET@
    fn launch_request(_: &str, _: Option<()>, _: Environment, _: Mode, _: Window, logs: LaunchLogs,
                      _:Regime, ticket: Option<&Ticket>) -> io::Result<bool> {
        let ticket = ticket.unwrap();
        let token = [91;16];
        let binding = Binding {owner:1, volume:(1,2),instance:[6;16],generation:9,session:Some(token)};
        assert!(ticket.capture(binding,[4;16],7,|| -> io::Result<()> {panic!()}).is_err());
        assert_eq!(CALLS.load(Relaxed),0);
        ticket.capture(binding,token,7,|| {
            // Deliberately preserve the command flag as a negative control.
            let (opens,grants) = decisions(matches!(logs,LaunchLogs::Full),true);
            println!("[{opens},{grants}]");
            stages::mark("dispatch");
            Ok(true)
        })
    }
}
fn main() {
    use opening::{ProfileMode, Regime, launch_profiled};
    for (full,flag) in [(false,false),(false,true),(true,false)] {
        assert_eq!(decisions(full,flag),(0,0));
    }
    assert_eq!(decisions(true,true),(2,2));
    let (ok,report) = launch_profiled("private.target",Regime::SystemServer,ProfileMode::Detailed).unwrap();
    assert!(ok);
    assert_eq!(CALLS.load(Relaxed),4); // start, enter, mark and drop
    println!("{}",String::from_utf8(report).unwrap());
    // A trace and a minimum change the report, never the grants or the clock.
    CALLS.store(0,Relaxed);
    let (ok,report) = launch_profiled("private.target",Regime::SystemServer,(ProfileMode::Trace,Some(0))).unwrap();
    assert!(ok);
    assert_eq!(CALLS.load(Relaxed),4);
    println!("{}",String::from_utf8(report).unwrap());
}
""".replace("@BROKER@", function(source("session_broker"), "grant_trace")).replace(
        "@HEALTH@", health).replace("@TICKET@", ticket)


def attribution_probe():
    health = source("gate_trace")
    sample = (ROOT / "src/subsystems/android/health/inspection.rs").read_text()
    return r"""
use crate::core::services::telemetry::activation::Mode;
mod health {
use super::*;
@SAMPLE@
@EMIT@
@APPEND@
pub(super) fn delivered() {
    let mut bytes=Vec::new();
    emit(&mut bytes,Observation{consumers:1,generation:1,resources:1},9001,27).unwrap();
    assert_eq!(bytes.last(),Some(&b'\n'));
    println!("{}",String::from_utf8(bytes).unwrap().trim());
    CLOCK.fetch_add(7,Relaxed);
}
}
use health::delivered;
fn work(scoped: bool) {
    stages::timed("outer",|| {
        CLOCK.fetch_add(3,Relaxed);
        if scoped {
            stages::timed("pilot.delivery",delivered);
        } else {
            stages::mark("pilot.delivery");
            delivered();
        }
        CLOCK.fetch_add(5,Relaxed);
    });
}
fn main() {
    work(true);
    assert_eq!(CALLS.load(Relaxed),0);
    for (scoped, quota) in [(true,8),(false,8),(true,1)] {
        let capture = Capture::start(Context{session:1,generation:2,process:3,pid:27},Mode::Detailed,
            ||process::clock_ns(process::Clock::BootTime).unwrap() as u64,
            Limits{events:quota,..Limits::default()}).unwrap();
        profile::observe(&capture,1,1,||work(scoped));
        let report=capture.finish().unwrap();
        println!("{}",String::from_utf8(report.json).unwrap());
        let before=CALLS.swap(0,Relaxed);
        assert_eq!(before,if scoped {5} else {4});
        stages::mark("detached");
        assert_eq!(CALLS.load(Relaxed),0);
    }
}
""".replace("@SAMPLE@", sample[sample.index("pub(crate) struct Observation"):sample.index("impl Observation")]).replace(
        "@EMIT@", function(health, "emit")).replace("@APPEND@", function(health, "append"))


class ProfileGate(unittest.TestCase):
    def test_separate_channels(self):
        grants, report, again, trace = compile_and_run(grant_probe())
        self.assertEqual(grants, [0, 0])
        self.assertEqual(report["session"], "7")
        self.assertEqual(report["generation"], "9")
        self.assertEqual([item["name"] for item in report["events"]], ["dispatch", "launch.admitted"])
        self.assertEqual(report["events"][0]["parent"], report["events"][1]["span"])
        for private in ("private.target", "qgk.snapshot", "activation.jsonl", "consumers"):
            self.assertNotIn(private, json.dumps(report))
            self.assertNotIn(private, json.dumps(trace))
        self.assertEqual((again, trace["mode"]), ([0, 0], "Trace"))
        self.assertEqual([item["name"] for item in trace["events"]], ["dispatch", "launch.admitted"])
        self.assertEqual(trace["selection"]["selected"], "2")

    def test_attribution(self):
        off, row1, scoped, row2, point, row3, partial = compile_and_run(attribution_probe())
        self.assertEqual([row1, row2, row3], [off] * 3)
        self.assertEqual(off["event"], "qgk.snapshot")
        self.assertEqual(off["monotonic_ns"], 9001)
        for report, measured in ((scoped, 7), (point, 0)):
            self.assertNotIn("qgk.snapshot", json.dumps(report))
            child, parent = report["events"]
            self.assertEqual(parent["inclusive_ns"], "15")
            self.assertEqual(child["parent"], parent["span"])
            self.assertEqual(child["inclusive_ns"], str(measured))
            self.assertEqual(parent["exclusive_ns"], str(15 - measured))
            for key in ("cpu_ns", "wait_ns", "allocations"):
                self.assertIsNone(child[key])
        self.assertTrue(partial["fragmented"])
        self.assertEqual(partial["discarded"], "1")
        self.assertIsNone(partial["events"][0]["exclusive_ns"])
