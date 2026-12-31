"""R244-COUNT. Compare identical real drains with and without cfg(test)."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from .selecao import ROOT


MODEL = r"""
#![allow(dead_code, unused_imports)]
mod core {
    pub mod foundation {
        #[path="@ROOT@/src/core/foundation/synchronization.rs"] pub mod synchronization;
    }
    pub mod constants {
        #[path="@ROOT@/src/core/constants/units/mod.rs"] pub mod units;
        #[path="@ROOT@/src/core/constants/telemetry/mod.rs"] pub mod telemetry;
    }
 pub mod contracts {
    #[path="@ROOT@/src/core/contracts/completion.rs"] pub mod completion;
    #[path="@ROOT@/src/core/contracts/telemetry.rs"] pub mod telemetry;
} }
mod activation { @MODE@ }
#[path="@ROOT@/src/core/services/telemetry/aggregate.rs"] mod aggregate;
#[path="@ROOT@/src/core/services/telemetry/export.rs"] mod export;
#[path="@ROOT@/src/core/services/telemetry/producer.rs"] mod producer;
use producer::{Session,Producer,Collector};
use aggregate::Batch;
mod session;

mod watched {
    pub use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::atomic::AtomicUsize as Real;
    pub static CREATED: Real = Real::new(0);
    pub static STORES: Real = Real::new(0);
    pub struct AtomicUsize(Real);
    impl AtomicUsize {
        pub fn new(n:usize) -> Self {
            CREATED.fetch_add(1, Ordering::Relaxed);
            Self(Real::new(n))
        }
        pub fn store(&self,n:usize,order:Ordering) {
            STORES.fetch_add(1, Ordering::Relaxed);
            self.0.store(n,order);
        }
        pub fn load(&self,order:Ordering)->usize { self.0.load(order) }
    }
}
use activation::Mode;
use session::{Capture,Limits};
use core::contracts::telemetry::{Context,Site,Loss};
fn main() {
    let mode=Mode::@KIND@;
    let quota=@QUOTA@;
    let capture=Capture::start(
        Context {session:8,generation:9,process:1,pid:7},mode,||42,
        Limits { queue:128, events:quota, ..Limits::default() }
    ).unwrap();
    let p=capture.producer(1,2);
    let site=Site {name:"count",module:"pilot",file:"pilot.rs",line:3};
    for n in 0..128 {
        assert_eq!(p.timed(site,3,||n),n);
    }
    #[cfg(test)] {
        let until=std::time::Instant::now()+std::time::Duration::from_secs(2);
        while capture.collected()<quota && std::time::Instant::now()<until {
            std::thread::yield_now();
        }
        assert_eq!(capture.collected(),quota);
    }
    let report=capture.finish().unwrap();
    assert_eq!(report.events,quota);
    assert_eq!(report.discarded,(128-quota) as u64);
    assert_eq!(report.loss,Loss::default());
    assert!(!report.expired);
    std::fs::write("report.json",report.json).unwrap();
    let created=watched::CREATED.load(watched::Ordering::Relaxed);
    let stores=watched::STORES.load(watched::Ordering::Relaxed);
    println!("cfg(test)={} created={created} stores={stores}",cfg!(test));
    std::fs::write("counts",format!("{created} {stores}")).unwrap();
}
"""


class CaptureCost(unittest.TestCase):
    def check_mode(self, mode, quota):
        base = ROOT / "src/core/services/telemetry"
        source = (base / "session.rs").read_text().split("#[cfg(test)]\nmod reconstrucao_capture", 1)[0]
        # Only the progress counter is wrapped. The wrapper forwards all
        # operations to the real atomics with the original ordering.
        source = source.replace("use std::sync::atomic::", "use crate::watched::")
        activation = (base / "activation.rs").read_text()
        start = activation.rindex("#[derive", 0, activation.index("pub enum Mode"))
        enum = activation[start:activation.index("\n}", start) + 2]
        body = (MODEL.replace("@ROOT@", ROOT.as_posix()).replace("@MODE@", enum)
                .replace("@KIND@", mode).replace("@QUOTA@", str(quota)))
        counts, payloads = [], []
        # Unlike selecao.pilot this test needs explicit rustc cfg switches.
        with tempfile.TemporaryDirectory() as temp:
            directory = Path(temp)
            (directory / "session.rs").write_text(source)
            (directory / "pilot.rs").write_text(body)
            for flags in ([], ["--cfg", "test"]):
                subprocess.run(["rustc", "--edition", "2024", "--cfg", 'feature="telemetry"',
                                *flags, "pilot.rs"], cwd=temp, check=True)
                subprocess.run(["./pilot"], cwd=temp, check=True)
                counts.append((directory / "counts").read_text())
                payloads.append((directory / "report.json").read_bytes())
        self.assertEqual(payloads[0], payloads[1])
        data = json.loads(payloads[0])
        self.assertEqual(data["mode"], mode)
        self.assertEqual(data["fragmented"], quota < 128)
        self.assertEqual(data["discarded"], str(128 - quota))
        self.assertEqual(set(data["loss"].values()), {"0"})
        if mode == "Aggregate":
            self.assertEqual(len(data["methods"]), 1)
            self.assertEqual(data["methods"][0]["calls"], str(quota))
            self.assertEqual(data["methods"][0]["bytes"], str(3 * quota))
        else:
            self.assertEqual([e["span"] for e in data["events"]], list(map(str, range(1, 129))))
            self.assertTrue(all(e["exclusive_ns"] == "0" for e in data["events"]))
        self.assertEqual(counts[1], f"1 {quota}")
        self.assertEqual(counts[0], "0 0")

    def test_detailed(self):
        self.check_mode("Detailed", 128)

    def test_aggregate_quota(self):
        self.check_mode("Aggregate", 7)
