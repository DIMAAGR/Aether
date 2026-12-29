//! Opt-in exact Rust allocator, stack, time-series, and survivor profiler (AET-206).
//!
//! Compiled only with `--features alloc-profile` and activated at runtime only
//! when `AETHER_ALLOC_PROFILE=<path.jsonl>` is set. Tables allocated by
//! `libc::calloc` live for the process. Direct writes avoid recursing into
//! `#[global_allocator]`. Only this module owns the FD and lifecycle.
//! Never changes runtime semantics, sandbox grants, or security checks.

use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU64, AtomicUsize, Ordering};

mod records;
mod report;

use records::{record_alloc, record_free, tracked};

/// Inactive before `init()` or when `AETHER_ALLOC_PROFILE` is unset.
const STATE_OFF: u8 = 0;
const STATE_ON: u8 = 1;
const STATE_DONE: u8 = 2;

const MAX_FRAMES: usize = 24;
const BUCKETS: usize = 12;
const ALLOC_SLOTS: usize = 65_536; // power of 2
const STACK_SLOTS: usize = 4_096; // power of 2
const SAMPLE_INTERVAL_NS: u64 = 25_000_000; // 25 ms
const LARGE_EVENT_BYTES: usize = 256 * 1024;
const DEFAULT_BT_MIN: usize = 64 * 1024;

static STATE: AtomicU8 = AtomicU8::new(STATE_OFF);
static OUT_FD: AtomicI32 = AtomicI32::new(-1);
static BT_MIN: AtomicUsize = AtomicUsize::new(DEFAULT_BT_MIN);
static T0_NS: AtomicU64 = AtomicU64::new(0);
static LAST_SAMPLE_NS: AtomicU64 = AtomicU64::new(0);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static FINISHED: AtomicBool = AtomicBool::new(false);

// Simple unfair spinlock paired with OWNER_TID to guarantee zero TLS allocation
// and immediate re-entrancy bypass on the owning thread.
static LOCK: AtomicBool = AtomicBool::new(false);
static OWNER_TID: AtomicUsize = AtomicUsize::new(0);

// Exact counters across every allocation of every size.
static TOTAL_ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
static TOTAL_ALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
static TOTAL_FREE_BYTES: AtomicU64 = AtomicU64::new(0);
static TOTAL_FREE_COUNT: AtomicU64 = AtomicU64::new(0);
static LIVE_BYTES: AtomicU64 = AtomicU64::new(0);
static LIVE_COUNT: AtomicU64 = AtomicU64::new(0);
static PEAK_LIVE_BYTES: AtomicU64 = AtomicU64::new(0);
static PEAK_T_NS: AtomicU64 = AtomicU64::new(0);

#[repr(C)]
#[derive(Clone, Copy)]
struct Bucket {
    alloc_bytes: u64,
    alloc_count: u64,
    live_bytes: u64,
    live_count: u64,
    peak_bytes: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AllocEntry {
    ptr: usize, // 0 = empty, 1 = tombstone
    id: u64,
    size: u64,
    stack_id: u32,
    t_ns: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct StackEntry {
    hash: u64, // 0 = empty
    id: u32,
    count: u32,
    frames: [usize; MAX_FRAMES],
}

struct Tables {
    buckets: [Bucket; BUCKETS],
    allocs: *mut AllocEntry,
    stacks: *mut StackEntry,
    next_stack_id: u32,
    dropped_allocs: u64,
    dropped_stacks: u64,
}

// SAFETY: accessed exclusively while holding `LOCK`.
static mut TABLES: Tables = Tables {
    buckets: [Bucket {
        alloc_bytes: 0,
        alloc_count: 0,
        live_bytes: 0,
        live_count: 0,
        peak_bytes: 0,
    }; BUCKETS],
    allocs: std::ptr::null_mut(),
    stacks: std::ptr::null_mut(),
    next_stack_id: 1,
    dropped_allocs: 0,
    dropped_stacks: 0,
};

unsafe extern "C" {
    fn _dyld_get_image_header(image_index: u32) -> *const std::ffi::c_void;
    fn clock_gettime_nsec_np(clock_id: libc::clockid_t) -> u64;
    fn backtrace(buffer: *mut *mut std::ffi::c_void, size: libc::c_int) -> libc::c_int;
    fn atexit(func: extern "C" fn()) -> libc::c_int;
}

#[inline]
fn uptime_ns() -> u64 {
    // SAFETY: `clock_gettime_nsec_np` takes a scalar clock id and has no pointers.
    unsafe { clock_gettime_nsec_np(libc::CLOCK_UPTIME_RAW) }
}

#[inline]
fn current_tid() -> usize {
    // SAFETY: `pthread_self` takes no arguments and returns an opaque thread token.
    unsafe { libc::pthread_self() as usize }
}

// A guard is local to one synchronous allocator call. The token already
// checked for re-entry is also the token written into that call's records.
struct Guard(usize, std::marker::PhantomData<*const ()>);

impl Guard {
    #[inline]
    fn acquire(me: usize) -> Option<Self> {
        if OWNER_TID.load(Ordering::Relaxed) == me {
            return None;
        }
        while LOCK
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            std::hint::spin_loop();
        }
        OWNER_TID.store(me, Ordering::Relaxed);
        Some(Self(me, std::marker::PhantomData))
    }

    #[inline]
    fn active() -> Option<Self> {
        if STATE.load(Ordering::Relaxed) != STATE_ON {
            return None;
        }
        let guard = Self::acquire(current_tid())?;
        // finish may have closed the output while we waited for LOCK.
        (STATE.load(Ordering::Relaxed) == STATE_ON).then_some(guard)
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        OWNER_TID.store(0, Ordering::Relaxed);
        LOCK.store(false, Ordering::Release);
    }
}

pub struct TrackingAlloc;

/// Both allocation paths record only after System returns. A failed
/// allocation has no owner and must not enter the profiler, even to
/// look up the thread. This only tracks the address, never its contents.
/// Resizing needs the identity captured *before* System can reuse it.
#[inline]
fn allocated(ptr: *mut u8, layout: Layout) -> *mut u8 {
    if !ptr.is_null()
        && let Some(guard) = Guard::active()
    {
        record_alloc(&guard, ptr, layout.size());
    }
    ptr
}

// SAFETY: delegates every allocation/deallocation verbatim to `std::alloc::System`
// and only records metadata under an independent re-entrancy-guarded spinlock.
unsafe impl GlobalAlloc for TrackingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwards unchanged layout to `System`.
        let ptr = unsafe { System.alloc(layout) };
        allocated(ptr, layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwards unchanged layout to `System`.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        allocated(ptr, layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if let Some(guard) = Guard::active() {
            let old = tracked(&guard, ptr as usize, layout.size());
            record_free(&guard, old, layout.size());
        }
        // SAFETY: forwards unchanged pointer and layout to `System`.
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // No profiler lock across System. Snapshot before giving up the
        // old pointer, commit both counters only on a successful return.
        let pending =
            Guard::active().map(|guard| (guard.0, tracked(&guard, ptr as usize, layout.size())));
        // SAFETY: forwards unchanged arguments to `System`.
        let new_ptr = unsafe { System.realloc(ptr, layout, new_size) };
        if !new_ptr.is_null()
            && let Some((tid, old)) = pending
            && let Some(guard) = Guard::acquire(tid)
            && STATE.load(Ordering::Relaxed) == STATE_ON
        {
            record_free(&guard, old, layout.size());
            record_alloc(&guard, new_ptr, new_size);
        }
        new_ptr
    }
}

extern "C" fn atexit_finish() {
    finish();
}

/// Enable exact allocation profiling if `AETHER_ALLOC_PROFILE=<path>` is set
/// and this is the main CLI (never `__hosted` sandboxed children).
pub fn init() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("__hosted")) {
        return;
    }
    let Some(path) = std::env::var_os("AETHER_ALLOC_PROFILE") else {
        return;
    };
    if let Ok(min_str) = std::env::var("AETHER_ALLOC_BT_MIN")
        && let Ok(min) = min_str.parse::<usize>()
    {
        BT_MIN.store(min, Ordering::Relaxed);
    }
    let Ok(cpath) = CString::new(path.as_bytes()) else {
        return;
    };
    // SAFETY: valid NUL-terminated path and private mode 0600.
    let fd = unsafe {
        libc::open(
            cpath.as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC | libc::O_CLOEXEC | libc::O_NOFOLLOW,
            0o600 as libc::c_int,
        )
    };
    if fd < 0 {
        return;
    }
    let Some(_guard) = Guard::acquire(current_tid()) else {
        // SAFETY: closes the descriptor we just opened.
        unsafe { libc::close(fd) };
        return;
    };
    // SAFETY: holding `LOCK`; allocate tables once using `libc::calloc`.
    unsafe {
        let tables = &mut *std::ptr::addr_of_mut!(TABLES);
        tables.allocs = libc::calloc(ALLOC_SLOTS, size_of::<AllocEntry>()).cast();
        tables.stacks = libc::calloc(STACK_SLOTS, size_of::<StackEntry>()).cast();
        if tables.allocs.is_null() || tables.stacks.is_null() {
            libc::close(fd);
            return;
        }
    }
    let t0 = uptime_ns();
    T0_NS.store(t0, Ordering::Relaxed);
    LAST_SAMPLE_NS.store(t0, Ordering::Relaxed);
    OUT_FD.store(fd, Ordering::Relaxed);
    // SAFETY: `_dyld_get_image_header(0)` returns the main executable header pointer.
    let load_addr = unsafe { _dyld_get_image_header(0) as usize };
    let exe = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    // SAFETY: getpid takes no arguments.
    report::metadata(fd, unsafe { libc::getpid() as u64 }, t0, load_addr, &exe);
    // SAFETY: registers our idempotent exit writer once.
    unsafe {
        atexit(atexit_finish);
    }
    STATE.store(STATE_ON, Ordering::Release);
}

/// Flush exact final totals, histogram, and all surviving tracked allocations.
pub fn finish() {
    if STATE.load(Ordering::Acquire) != STATE_ON {
        return;
    }
    if FINISHED.swap(true, Ordering::AcqRel) {
        return;
    }
    STATE.store(STATE_DONE, Ordering::Release);
    let Some(_guard) = Guard::acquire(current_tid()) else {
        return;
    };
    let fd = OUT_FD.load(Ordering::Relaxed);
    let now = uptime_ns();
    // SAFETY: holding `LOCK` after switching `STATE` to `STATE_DONE`.
    let tables = unsafe { &*std::ptr::addr_of!(TABLES) };
    let slots = if tables.allocs.is_null() {
        &[][..]
    } else {
        // SAFETY: the fixed allocation table is initialized before STATE_ON
        // and cannot change during the final report while we hold LOCK.
        unsafe { std::slice::from_raw_parts(tables.allocs, ALLOC_SLOTS) }
    };
    report::summary(fd, now, tables, slots);
    if fd >= 0 {
        // SAFETY: descriptor owned exclusively by the profiler.
        unsafe { libc::close(fd) };
        OUT_FD.store(-1, Ordering::Relaxed);
    }
}
