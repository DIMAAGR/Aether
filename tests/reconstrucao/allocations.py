"""Rust fixture counting fresh allocations only, excluding Vec growth."""

FRESH_COUNTER = r'''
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
'''
