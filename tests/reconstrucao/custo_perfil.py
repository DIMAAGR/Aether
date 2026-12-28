"""P244-14. Count fresh allocations in the actual detail writer, outside Cargo."""
import unittest

from .selecao import ROOT, pilot


class Cost(unittest.TestCase):
    def test_detail_numbers_in_place(self):
        # This standalone process has no competing exporter, test runner or TLS.
        pilot(r'''
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[global_allocator]
static ALLOCATOR: Counter = Counter;
static FRESH: AtomicUsize = AtomicUsize::new(0);
struct Counter;

// SAFETY: no allocation, reentry or unwinding in the counter. System owns
// every block, including reallocations, with the original layout preserved.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        FRESH.fetch_add(1, Relaxed);
        // SAFETY: forward the caller's valid nonzero layout unchanged.
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: forward this live System block and valid new size unchanged.
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: release this System allocation exactly once with its layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

mod core { pub mod contracts {
    #[path = "@ROOT@/src/core/contracts/telemetry.rs"] pub mod telemetry;
} }
use core::contracts::telemetry::*;
mod activation { #[derive(Debug)] pub enum Mode { Detailed } }
#[path = "@ROOT@/src/core/services/telemetry/aggregate.rs"] mod aggregate;
#[path = "@ROOT@/src/core/services/telemetry/export.rs"] mod export;
use aggregate::Batch;

fn main() {
    const LIMIT: usize = 64 * 1024;
    let mut batch = Batch {
        context: Context { session: 1, generation: 2, process: 3, pid: 4 },
        loss: Loss::default(), closed: true, fragmented: false,
        events: (1..=64).map(|span| Event {
            site: Site { name: "open", module: "m", file: "m.rs", line: 1 },
            thread: 1, trace: 1, span, parent: None,
            start_ns: span, end_ns: span + 1,
            metrics: Metrics {
                cpu_ns: Some(0), wait_ns: None, allocations: Some(u64::MAX), bytes: 0,
            },
            outcome: Outcome::Ok,
        }).collect(),
    };
    // Root spans avoid the child index. Preallocate the destination and
    // count fresh allocations only, excluding growth of the staging Vec.
    let mut out = Vec::with_capacity(LIMIT);
    FRESH.store(0, Relaxed);
    batch.write_json(&mut out, LIMIT).unwrap();
    let allocations = FRESH.load(Relaxed);
    let json = std::str::from_utf8(&out).unwrap();
    assert_eq!(json.matches(r#""parent":null"#).count(), 64);
    assert_eq!(json.matches(r#""inclusive_ns":"1","exclusive_ns":"1""#).count(), 64);
    assert_eq!(json.matches(r#""cpu_ns":"0","wait_ns":null,"allocations":"18446744073709551615""#).count(), 64);
    println!("fresh={allocations} bytes={}", out.len());
    let mut check = Vec::new();
    assert!(batch.write_json(&mut check, out.len() - 1).is_err());
    assert!(check.is_empty());
    batch.write_json(&mut check, out.len()).unwrap();
    assert_eq!(check, out);
    batch.events[0].end_ns = 3;
    batch.events[1].parent = Some(1);
    out.clear();
    batch.write_json(&mut out, LIMIT).unwrap();
    assert!(std::str::from_utf8(&out).unwrap().contains(r#""parent":"1""#));
    assert_eq!(allocations, 1, "only the private staging buffer");
}
'''.replace("@ROOT@", ROOT.as_posix()))
