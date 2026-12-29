//! Opt-in exact Rust allocator, stack, time-series, and survivor profiler (AET-206).
//!
//! Compiled only with `--features alloc-profile` and activated at runtime only
//! when `AETHER_ALLOC_PROFILE=<path.jsonl>` is set. Uses `libc::calloc`/`free`
//! and direct `libc::write` to avoid recursing into `#[global_allocator]`.
//! Never changes runtime semantics, sandbox grants, or security checks.

use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU64, AtomicUsize, Ordering};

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

#[inline]
fn bucket_index(size: usize) -> usize {
    match size {
        0..=64 => 0,
        65..=256 => 1,
        257..=1_024 => 2,
        1_025..=4_096 => 3,
        4_097..=16_384 => 4,
        16_385..=65_536 => 5,
        65_537..=262_144 => 6,
        262_145..=1_048_576 => 7,
        1_048_577..=4_194_304 => 8,
        4_194_305..=16_777_216 => 9,
        16_777_217..=67_108_864 => 10,
        _ => 11,
    }
}

fn write_raw(fd: i32, data: &[u8]) {
    if fd < 0 {
        return;
    }
    let mut written = 0;
    while written < data.len() {
        let rest = &data[written..];
        // SAFETY: `fd` is an open output descriptor and `rest` is valid readable memory.
        let n = unsafe { libc::write(fd, rest.as_ptr().cast(), rest.len()) };
        if n <= 0 {
            break;
        }
        written += n as usize;
    }
}

struct Buf<const N: usize> {
    data: [u8; N],
    len: usize,
}

impl<const N: usize> Buf<N> {
    const fn new() -> Self {
        Self {
            data: [0; N],
            len: 0,
        }
    }
    fn push_bytes(&mut self, s: &[u8]) {
        let take = s.len().min(N.saturating_sub(self.len));
        self.data[self.len..self.len + take].copy_from_slice(&s[..take]);
        self.len += take;
    }
    fn push_str(&mut self, s: &str) {
        self.push_bytes(s.as_bytes());
    }
    fn push_json_str(&mut self, s: &str) {
        self.push_bytes(b"\"");
        for b in s.bytes() {
            match b {
                b'"' => self.push_bytes(b"\\\""),
                b'\\' => self.push_bytes(b"\\\\"),
                b'\n' => self.push_bytes(b"\\n"),
                b'\r' => self.push_bytes(b"\\r"),
                b'\t' => self.push_bytes(b"\\t"),
                0x20..=0x7e => self.push_bytes(&[b]),
                _ => self.push_bytes(b"?"),
            }
        }
        self.push_bytes(b"\"");
    }
    fn push_u64(&mut self, mut v: u64) {
        if v == 0 {
            self.push_bytes(b"0");
            return;
        }
        let mut tmp = [0u8; 20];
        let mut i = 0;
        while v > 0 {
            tmp[i] = b'0' + (v % 10) as u8;
            v /= 10;
            i += 1;
        }
        while i > 0 {
            i -= 1;
            self.push_bytes(&[tmp[i]]);
        }
    }
    fn push_hex(&mut self, mut v: usize) {
        self.push_bytes(b"\"0x");
        if v == 0 {
            self.push_bytes(b"0\"");
            return;
        }
        let mut tmp = [0u8; 16];
        let mut i = 0;
        while v > 0 {
            let d = (v & 0xf) as u8;
            tmp[i] = if d < 10 { b'0' + d } else { b'a' + (d - 10) };
            v >>= 4;
            i += 1;
        }
        while i > 0 {
            i -= 1;
            self.push_bytes(&[tmp[i]]);
        }
        self.push_bytes(b"\"");
    }
    fn as_bytes(&self) -> &[u8] {
        &self.data[..self.len]
    }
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

#[inline]
fn hash_ptr(ptr: usize) -> usize {
    let mut x = ptr as u64;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^= x >> 33;
    x as usize
}

fn hash_frames(frames: &[usize; MAX_FRAMES], count: usize) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &f in &frames[..count] {
        h ^= f as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    if h == 0 { 1 } else { h }
}

/// SAFETY: caller holds `LOCK` and `TABLES.stacks` is initialized.
unsafe fn intern_stack(fd: i32, frames: &[usize; MAX_FRAMES], count: usize) -> u32 {
    let hash = hash_frames(frames, count);
    let mask = STACK_SLOTS - 1;
    let mut idx = (hash as usize) & mask;
    // SAFETY: caller holds `LOCK`.
    let tables = unsafe { &mut *std::ptr::addr_of_mut!(TABLES) };
    if tables.stacks.is_null() {
        return 0;
    }
    for _ in 0..STACK_SLOTS {
        // SAFETY: `idx < STACK_SLOTS` and `tables.stacks` has `STACK_SLOTS` zeroed entries.
        let slot = unsafe { &mut *tables.stacks.add(idx) };
        if slot.hash == 0 {
            let id = tables.next_stack_id;
            tables.next_stack_id = tables.next_stack_id.wrapping_add(1).max(1);
            slot.hash = hash;
            slot.id = id;
            slot.count = count as u32;
            slot.frames = *frames;
            let mut buf = Buf::<1024>::new();
            buf.push_str("{\"ev\":\"stack\",\"id\":");
            buf.push_u64(id as u64);
            buf.push_str(",\"frames\":[");
            for i in 0..count {
                if i > 0 {
                    buf.push_bytes(b",");
                }
                buf.push_hex(frames[i]);
            }
            buf.push_str("]}\n");
            write_raw(fd, buf.as_bytes());
            return id;
        }
        if slot.hash == hash && slot.count as usize == count && slot.frames[..count] == frames[..count]
        {
            return slot.id;
        }
        idx = (idx + 1) & mask;
    }
    tables.dropped_stacks += 1;
    0
}

/// SAFETY: caller holds `LOCK`.
unsafe fn insert_alloc(entry: AllocEntry) {
    // SAFETY: caller holds `LOCK`.
    let tables = unsafe { &mut *std::ptr::addr_of_mut!(TABLES) };
    if tables.allocs.is_null() || entry.ptr <= 1 {
        return;
    }
    let mask = ALLOC_SLOTS - 1;
    let mut idx = hash_ptr(entry.ptr) & mask;
    let mut first_tomb = None;
    for _ in 0..ALLOC_SLOTS {
        // SAFETY: `idx < ALLOC_SLOTS` and `tables.allocs` holds `ALLOC_SLOTS` entries.
        let slot = unsafe { &mut *tables.allocs.add(idx) };
        if slot.ptr == entry.ptr {
            *slot = entry;
            return;
        }
        if slot.ptr == 1 && first_tomb.is_none() {
            first_tomb = Some(idx);
        }
        if slot.ptr == 0 {
            let target = first_tomb.unwrap_or(idx);
            // SAFETY: `target < ALLOC_SLOTS`.
            unsafe { *tables.allocs.add(target) = entry };
            return;
        }
        idx = (idx + 1) & mask;
    }
    if let Some(target) = first_tomb {
        // SAFETY: `target < ALLOC_SLOTS`.
        unsafe { *tables.allocs.add(target) = entry };
    } else {
        tables.dropped_allocs += 1;
    }
}

/// Copy under LOCK without vacating the slot. A failed resize must preserve
/// even the last occupied slot and its original allocation identity.
fn tracked(_guard: &Guard, ptr: usize, size: usize) -> Option<(usize, AllocEntry)> {
    if size < BT_MIN.load(Ordering::Relaxed) {
        return None;
    }
    // SAFETY: the live guard excludes concurrent access to the tables.
    let tables = unsafe { &*std::ptr::addr_of!(TABLES) };
    if tables.allocs.is_null() || ptr <= 1 {
        return None;
    }
    let mask = ALLOC_SLOTS - 1;
    let mut idx = hash_ptr(ptr) & mask;
    for _ in 0..ALLOC_SLOTS {
        // SAFETY: `idx < ALLOC_SLOTS`.
        let slot = unsafe { &*tables.allocs.add(idx) };
        if slot.ptr == 0 {
            return None;
        }
        if slot.ptr == ptr {
            return Some((idx, *slot));
        }
        idx = (idx + 1) & mask;
    }
    None
}

fn maybe_sample(fd: i32, now: u64, force: bool) {
    let last = LAST_SAMPLE_NS.load(Ordering::Relaxed);
    if !force && now.saturating_sub(last) < SAMPLE_INTERVAL_NS {
        return;
    }
    LAST_SAMPLE_NS.store(now, Ordering::Relaxed);
    let mut buf = Buf::<256>::new();
    buf.push_str("{\"ev\":\"sample\",\"t_ns\":");
    buf.push_u64(now);
    buf.push_str(",\"live\":");
    buf.push_u64(LIVE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"peak\":");
    buf.push_u64(PEAK_LIVE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"alloc\":");
    buf.push_u64(TOTAL_ALLOC_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"free\":");
    buf.push_u64(TOTAL_FREE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"count\":");
    buf.push_u64(LIVE_COUNT.load(Ordering::Relaxed));
    buf.push_str("}\n");
    write_raw(fd, buf.as_bytes());
}

fn record_alloc(guard: &Guard, ptr: *mut u8, size: usize) {
    let now = uptime_ns();
    let sz = size as u64;
    TOTAL_ALLOC_BYTES.fetch_add(sz, Ordering::Relaxed);
    TOTAL_ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
    let live = LIVE_BYTES.fetch_add(sz, Ordering::Relaxed) + sz;
    LIVE_COUNT.fetch_add(1, Ordering::Relaxed);
    let mut peak = PEAK_LIVE_BYTES.load(Ordering::Relaxed);
    while live > peak {
        match PEAK_LIVE_BYTES.compare_exchange_weak(
            peak,
            live,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => {
                PEAK_T_NS.store(now, Ordering::Relaxed);
                break;
            }
            Err(cur) => peak = cur,
        }
    }
    let bi = bucket_index(size);
    // SAFETY: holding `LOCK`.
    let tables = unsafe { &mut *std::ptr::addr_of_mut!(TABLES) };
    let b = &mut tables.buckets[bi];
    b.alloc_bytes += sz;
    b.alloc_count += 1;
    b.live_bytes += sz;
    b.live_count += 1;
    if b.live_bytes > b.peak_bytes {
        b.peak_bytes = b.live_bytes;
    }

    let fd = OUT_FD.load(Ordering::Relaxed);
    let bt_min = BT_MIN.load(Ordering::Relaxed);
    if size >= bt_min {
        let mut raw = [std::ptr::null_mut::<std::ffi::c_void>(); MAX_FRAMES + 2];
        // SAFETY: `raw` is writable stack storage of length `MAX_FRAMES + 2`.
        let n = unsafe { backtrace(raw.as_mut_ptr(), raw.len() as libc::c_int) };
        let mut frames = [0usize; MAX_FRAMES];
        let mut count = 0;
        let skip = 2usize; // skip record_alloc and GlobalAlloc wrapper
        if n > skip as libc::c_int {
            for &addr in raw[skip..n as usize].iter().take(MAX_FRAMES) {
                frames[count] = addr as usize;
                count += 1;
            }
        }
        // SAFETY: holding `LOCK`.
        let sid = unsafe { intern_stack(fd, &frames, count) };
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        // SAFETY: holding `LOCK`.
        unsafe {
            insert_alloc(AllocEntry {
                ptr: ptr as usize,
                id,
                size: sz,
                stack_id: sid,
                t_ns: now,
            });
        }
        let mut buf = Buf::<256>::new();
        buf.push_str("{\"ev\":\"alloc\",\"id\":");
        buf.push_u64(id);
        buf.push_str(",\"sz\":");
        buf.push_u64(sz);
        buf.push_str(",\"t_ns\":");
        buf.push_u64(now);
        buf.push_str(",\"tid\":");
        buf.push_u64(guard.0 as u64);
        buf.push_str(",\"sid\":");
        buf.push_u64(sid as u64);
        buf.push_str("}\n");
        write_raw(fd, buf.as_bytes());
        maybe_sample(fd, now, size >= LARGE_EVENT_BYTES);
    } else {
        maybe_sample(fd, now, false);
    }
}

fn record_free(guard: &Guard, tracked: Option<(usize, AllocEntry)>, size: usize) {
    let now = uptime_ns();
    let sz = size as u64;
    TOTAL_FREE_BYTES.fetch_add(sz, Ordering::Relaxed);
    TOTAL_FREE_COUNT.fetch_add(1, Ordering::Relaxed);
    let prev_live = LIVE_BYTES.load(Ordering::Relaxed);
    LIVE_BYTES.store(prev_live.saturating_sub(sz), Ordering::Relaxed);
    let prev_cnt = LIVE_COUNT.load(Ordering::Relaxed);
    LIVE_COUNT.store(prev_cnt.saturating_sub(1), Ordering::Relaxed);

    let bi = bucket_index(size);
    // SAFETY: holding `LOCK`.
    let tables = unsafe { &mut *std::ptr::addr_of_mut!(TABLES) };
    let b = &mut tables.buckets[bi];
    b.live_bytes = b.live_bytes.saturating_sub(sz);
    b.live_count = b.live_count.saturating_sub(1);

    let fd = OUT_FD.load(Ordering::Relaxed);
    let bt_min = BT_MIN.load(Ordering::Relaxed);
    if size >= bt_min {
        if let Some((idx, entry)) = tracked
            && idx < ALLOC_SLOTS
            && !tables.allocs.is_null()
        {
            // SAFETY: guard holds LOCK, the fixed table is live and idx is
            // bounded. Compare the saved numeric address and ID only. A
            // different allocation may already occupy the former slot.
            let slot = unsafe { &mut *tables.allocs.add(idx) };
            if slot.ptr == entry.ptr && slot.id == entry.id {
                slot.ptr = 1;
            }
            let mut buf = Buf::<256>::new();
            buf.push_str("{\"ev\":\"free\",\"id\":");
            buf.push_u64(entry.id);
            buf.push_str(",\"sz\":");
            buf.push_u64(sz);
            buf.push_str(",\"t_ns\":");
            buf.push_u64(now);
            buf.push_str(",\"tid\":");
            buf.push_u64(guard.0 as u64);
            buf.push_str(",\"sid\":");
            buf.push_u64(entry.stack_id as u64);
            buf.push_str("}\n");
            write_raw(fd, buf.as_bytes());
        }
        maybe_sample(fd, now, size >= LARGE_EVENT_BYTES);
    } else {
        maybe_sample(fd, now, false);
    }
}

pub struct TrackingAlloc;

// SAFETY: delegates every allocation/deallocation verbatim to `std::alloc::System`
// and only records metadata under an independent re-entrancy-guarded spinlock.
unsafe impl GlobalAlloc for TrackingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwards unchanged layout to `System`.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null()
            && let Some(guard) = Guard::active()
        {
            record_alloc(&guard, ptr, layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwards unchanged layout to `System`.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null()
            && let Some(guard) = Guard::active()
        {
            record_alloc(&guard, ptr, layout.size());
        }
        ptr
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
        let pending = Guard::active()
            .map(|guard| (guard.0, tracked(&guard, ptr as usize, layout.size())));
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
    let mut buf = Buf::<1024>::new();
    buf.push_str("{\"ev\":\"meta\",\"pid\":");
    // SAFETY: `getpid` takes no arguments.
    buf.push_u64(unsafe { libc::getpid() as u64 });
    buf.push_str(",\"t0_ns\":");
    buf.push_u64(t0);
    buf.push_str(",\"bt_min\":");
    buf.push_u64(BT_MIN.load(Ordering::Relaxed) as u64);
    buf.push_str(",\"load_addr\":");
    buf.push_hex(load_addr);
    buf.push_str(",\"exe\":");
    buf.push_json_str(&exe);
    buf.push_str("}\n");
    write_raw(fd, buf.as_bytes());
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
    let tables = unsafe { &mut *std::ptr::addr_of_mut!(TABLES) };
    if !tables.allocs.is_null() {
        for i in 0..ALLOC_SLOTS {
            // SAFETY: `i < ALLOC_SLOTS`.
            let e = unsafe { *tables.allocs.add(i) };
            if e.ptr > 1 {
                let mut buf = Buf::<256>::new();
                buf.push_str("{\"ev\":\"survivor\",\"id\":");
                buf.push_u64(e.id);
                buf.push_str(",\"sz\":");
                buf.push_u64(e.size);
                buf.push_str(",\"t_ns\":");
                buf.push_u64(e.t_ns);
                buf.push_str(",\"sid\":");
                buf.push_u64(e.stack_id as u64);
                buf.push_str("}\n");
                write_raw(fd, buf.as_bytes());
            }
        }
    }
    let mut buf = Buf::<2048>::new();
    buf.push_str("{\"ev\":\"exit\",\"t_ns\":");
    buf.push_u64(now);
    buf.push_str(",\"total_alloc_bytes\":");
    buf.push_u64(TOTAL_ALLOC_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"total_alloc_count\":");
    buf.push_u64(TOTAL_ALLOC_COUNT.load(Ordering::Relaxed));
    buf.push_str(",\"total_free_bytes\":");
    buf.push_u64(TOTAL_FREE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"total_free_count\":");
    buf.push_u64(TOTAL_FREE_COUNT.load(Ordering::Relaxed));
    buf.push_str(",\"live_bytes\":");
    buf.push_u64(LIVE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"live_count\":");
    buf.push_u64(LIVE_COUNT.load(Ordering::Relaxed));
    buf.push_str(",\"peak_live_bytes\":");
    buf.push_u64(PEAK_LIVE_BYTES.load(Ordering::Relaxed));
    buf.push_str(",\"peak_t_ns\":");
    buf.push_u64(PEAK_T_NS.load(Ordering::Relaxed));
    buf.push_str(",\"dropped_allocs\":");
    buf.push_u64(tables.dropped_allocs);
    buf.push_str(",\"dropped_stacks\":");
    buf.push_u64(tables.dropped_stacks);
    buf.push_str(",\"buckets\":[");
    for (i, b) in tables.buckets.iter().enumerate() {
        if i > 0 {
            buf.push_bytes(b",");
        }
        buf.push_str("{\"ab\":");
        buf.push_u64(b.alloc_bytes);
        buf.push_str(",\"ac\":");
        buf.push_u64(b.alloc_count);
        buf.push_str(",\"lb\":");
        buf.push_u64(b.live_bytes);
        buf.push_str(",\"lc\":");
        buf.push_u64(b.live_count);
        buf.push_str(",\"pb\":");
        buf.push_u64(b.peak_bytes);
        buf.push_bytes(b"}");
    }
    buf.push_str("]}\n");
    write_raw(fd, buf.as_bytes());
    if fd >= 0 {
        // SAFETY: descriptor owned exclusively by the profiler.
        unsafe { libc::close(fd) };
        OUT_FD.store(-1, Ordering::Relaxed);
    }
}
