"""Isolated Rust counters for live requested bytes or fresh allocations."""

# Live requested bytes for a single-threaded pilot, including successful
# reallocations. This excludes allocator bookkeeping and is not process RSS.
LIVE_COUNTER = r'''
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[global_allocator]
static ALLOCATOR: LiveCounter = LiveCounter;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
struct LiveCounter;

fn added(bytes: usize) {
    let before = LIVE.fetch_add(bytes, Relaxed);
    PEAK.fetch_max(before.wrapping_add(bytes), Relaxed);
}

// SAFETY: forward the original pointers and layouts to System. Accounting
// uses only non-allocating atomics. A failed realloc keeps the old block.
unsafe impl GlobalAlloc for LiveCounter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller supplied a valid non-zero layout.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() { added(layout.size()); }
        ptr
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the block belongs to System and size is valid for this layout.
        let next = unsafe { System.realloc(ptr, layout, size) };
        if !next.is_null() {
            LIVE.fetch_sub(layout.size(), Relaxed);
            added(size);
        }
        next
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        // SAFETY: release the original live block exactly once with its layout.
        unsafe { System.dealloc(ptr, layout) }
    }
}
'''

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
