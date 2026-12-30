//! A separate test binary keeps the allocator out of the admin library.
use aether_admin::bench::{Report, Sample, groups};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

const FIELD_LEN: usize = 4093;
thread_local! {
    static COPIES: Cell<usize> = const { Cell::new(0) };
}

struct Counter;
#[global_allocator]
static ALLOCATOR: Counter = Counter;

// SAFETY: All operations use System with the caller's layout and ownership.
// The counter is a per-thread integer with constant initialization, no drop,
// allocation, callbacks or locks. It never reads or alters allocated bytes.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() == FIELD_LEN {
            COPIES.set(COPIES.get().wrapping_add(1));
        }
        // SAFETY: GlobalAlloc's caller supplied a valid nonzero layout.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: System owns this allocation and receives its original layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[test]
fn repeated_conditions_are_copied_once_per_group() {
    let sample = Sample {
        regime: None,
        version: "v".repeat(FIELD_LEN),
        pressure: "p".repeat(FIELD_LEN),
        power: "w".repeat(FIELD_LEN),
        result: Err("refused".into()),
    };
    let reports = [Report {
        file: "r".into(),
        at: 1,
        app: "a".repeat(FIELD_LEN),
        regime: None,
        samples: vec![sample; 128],
    }];
    COPIES.set(0);
    let result = groups(&reports);
    let copies = COPIES.get();
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].rejected(), 128);
    assert_eq!(result[0].key.app, reports[0].app);
    assert_eq!(copies, 4);
}
