//! Tracking tables and counters. The caller holds the allocator guard
//! throughout each transition, including the synchronous output.
use super::*;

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
            report::stack(fd, id, &frames[..count]);
            return id;
        }
        if slot.hash == hash
            && slot.count as usize == count
            && slot.frames[..count] == frames[..count]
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
pub(super) fn tracked(_guard: &Guard, ptr: usize, size: usize) -> Option<(usize, AllocEntry)> {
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
    report::sample(fd, now);
}

pub(super) fn record_alloc(guard: &Guard, ptr: *mut u8, size: usize) {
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
        report::transition(fd, report::Change::Alloc, id, sz, now, guard.0, sid);
        maybe_sample(fd, now, size >= LARGE_EVENT_BYTES);
    } else {
        maybe_sample(fd, now, false);
    }
}

pub(super) fn record_free(guard: &Guard, tracked: Option<(usize, AllocEntry)>, size: usize) {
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
            report::transition(
                fd,
                report::Change::Free,
                entry.id,
                sz,
                now,
                guard.0,
                entry.stack_id,
            );
        }
        maybe_sample(fd, now, size >= LARGE_EVENT_BYTES);
    } else {
        maybe_sample(fd, now, false);
    }
}
