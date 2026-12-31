"""Exercise the Linux sysinfo record with deterministic platform readings."""
import unittest

from .selecao import ROOT, function, pilot


class LinuxSysinfo(unittest.TestCase):
    def test_layout(self):
        source = (ROOT / "src/subsystems/linux/runtime/mod.rs").read_text()
        call = function(source, "sysinfo")
        self.assertNotIn("libc::getloadavg", call)
        pilot(r"""
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static CASE: AtomicUsize = AtomicUsize::new(0);
static WRITES: AtomicUsize = AtomicUsize::new(0);
#[derive(Debug, PartialEq)]
struct Pending(&'static str);
mod platforms {
    pub mod memory_pressure {
        use super::super::{CASE, Relaxed};
        pub struct HostMemory {
            pub total: u64, pub free: u64, pub speculative: u64,
            pub swap_free: u64, pub swap_used: u64,
        }
        impl HostMemory {
            pub fn current() -> Result<Self, ()> {
                if CASE.load(Relaxed) == 1 { return Err(()); }
                Ok(Self { total: 5000, free: 50, speculative: if CASE.load(Relaxed)==4 {51} else {7},
                          swap_free: 40, swap_used: 17 })
            }
        }
    }
    pub mod process {
        use super::super::{CASE, Relaxed};
        pub enum Clock { BootTime }
        pub fn clock_time(_: Clock) -> Result<(u64, u32), ()> {
            assert_ne!(CASE.load(Relaxed), 1);
            if CASE.load(Relaxed)==2 { Err(()) } else { Ok((70, 1)) }
        }
        pub fn load_average() -> Option<[f64; 3]> {
            assert!(!matches!(CASE.load(Relaxed), 1 | 2));
            (CASE.load(Relaxed)!=3).then_some([0.25, 1.0, 1.5])
        }
    }
}
fn write_result(address: usize, data: &[u8], result: i64) -> Result<i64, Pending> {
    assert_eq!((address, result), (1024, 0));
    let expected = [71u64,16384,65536,98304,5000,43,0,0,57,40,1,0,0,1];
    assert_eq!(data, expected.map(u64::to_le_bytes).concat());
    WRITES.fetch_add(1, Relaxed);
    Ok(result)
}
mod guest {
use super::*;
""" + call + "\n" + function(source, "system_information") + r"""
}
fn main() {
    for (case, reason) in [
        (1, "estatísticas de memória do Darwin indisponíveis"),
        (2, "relógio Darwin indisponível"),
        (3, "carga do Darwin indisponível"),
        (4, "contagem de páginas especulativas inconsistente"),
    ] {
        CASE.store(case, Relaxed);
        assert_eq!(guest::sysinfo(1024), Err(Pending(reason)));
        assert_eq!(WRITES.load(Relaxed), 0);
    }
    CASE.store(0, Relaxed);
    assert_eq!(guest::sysinfo(1024), Ok(0));
    assert_eq!(WRITES.load(Relaxed), 1);
}
""")
