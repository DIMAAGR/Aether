//! Binder Android. A descrição aberta pertence ao processo convidado.

pub(crate) mod bridge;
pub(crate) mod bundle;
mod context_transport;
mod domain;
mod first_use;
pub(crate) mod kept;
pub(crate) mod host_service;
mod members;
mod node_refs;
mod offers;
mod parcel;
#[cfg(feature = "keystore")]
mod startup;
pub(crate) use node_refs::{STRONG, WEAK};
mod policy;
mod reference_capture;
mod transaction_count;
#[cfg(feature = "keystore")]
pub(crate) use policy::visual_property_policy;
pub(crate) mod wire;

pub(crate) use context_transport::{
    Arrival, ManagerChannel, SessionControl, hosted_visual_app, supervise, supervise_observed,
};
use domain::Lease;
pub(crate) use domain::{ContextError, ContextNode, Domain};
pub(crate) use parcel::{
    CLEAR_BUF, Delivery, FAILED_TRANSACTION, MAX_OFFSETS, MAX_PARCEL, Parcel, STATUS_CODE,
    SharedRegion, TYPE_FD, valid_transaction_flags,
};
pub use policy::FixturePrincipal;
pub(crate) use policy::PeerIdentity;

use std::{
    collections::{BTreeMap, VecDeque},
    fs::File,
    io,
    os::unix::fs::FileExt,
    sync::Arc,
};

use crate::subsystems::guest_abi::PAGE_SIZE;

pub(crate) const DEVICE: &[u8] = b"/dev/binder";
pub(crate) const HW_DEVICE: &[u8] = b"/dev/hwbinder";
pub(crate) const VERSION: u32 = 8; // binder_uintptr_t de 64 bits.

#[derive(Default)]
struct Looper {
    entered: bool,
    registered: bool,
    waiting: bool,
    exited: bool,
}

pub(crate) enum LooperCommand {
    Register,
    Enter,
    Exit,
}

const BROKER_SLOTS: usize = 32;
const RECEIVER_BYTES: usize = 1024 * 1024 - 2 * PAGE_SIZE;
const RECEIVER_PAGES: usize = RECEIVER_BYTES / PAGE_SIZE;

pub(crate) struct Receiver {
    pub(crate) base: usize,
    pub(crate) file: Arc<File>,
    capacity: usize,
    // Broker slots name outstanding deliveries. The mapped extent can span
    // more than one page, and only its first byte can release the slot.
    active: BTreeMap<usize, std::ops::Range<usize>>,
    // Before the size is known, each reader holds one page, independent of its ID.
    reserved: BTreeMap<usize, usize>,
}

impl Receiver {
    pub(crate) fn full(&self) -> bool {
        self.active.len() == BROKER_SLOTS
            || self
                .active
                .values()
                .map(std::ops::Range::len)
                .sum::<usize>()
                == self.capacity
    }

    // Only 62 guest pages fit. Mark them once while holding the open-file
    // lock, instead of searching both trees for every candidate page. This
    // temporary map says nothing about backing and dies before the next call.
    fn occupied(&self, except: Option<usize>) -> [bool; RECEIVER_PAGES] {
        let mut busy = [false; RECEIVER_PAGES];
        for pages in self.active.values() {
            busy[pages.clone()].fill(true);
        }
        for (&id, &page) in &self.reserved {
            if Some(id) != except {
                busy[page] = true;
            }
        }
        busy
    }

    pub(crate) fn reserve(&mut self) -> Option<u32> {
        let slot = (0..BROKER_SLOTS)
            .find(|id| !self.active.contains_key(id) && !self.reserved.contains_key(id))?;
        let page = self.occupied(None)[..self.capacity]
            .iter()
            .position(|busy| !busy)?;
        self.reserved.insert(slot, page);
        Some(slot as u32)
    }

    pub(crate) fn unreserve(&mut self, slot: u32) {
        self.reserved.remove(&(slot as usize));
    }

    fn address(&self, page: usize) -> usize {
        self.base + page * PAGE_SIZE
    }

    pub(crate) fn reserved_address(&self, slot: u32) -> Option<usize> {
        self.reserved
            .get(&(slot as usize))
            .map(|&page| self.address(page))
    }

    pub(crate) fn publish(
        &mut self,
        slot: u32,
        bytes: &[u8],
        mapped: impl Fn(usize) -> bool,
    ) -> io::Result<usize> {
        let slot = slot as usize;
        let count = bytes.len().max(1).div_ceil(PAGE_SIZE);
        if !self.reserved.contains_key(&slot)
            || self.active.contains_key(&slot)
            || count > self.capacity
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // A small hole at the reserved page must not hide a larger free run.
        // Check the backing of each candidate page at most once.
        let occupied = self.occupied(Some(slot));
        let mut run = 0;
        let mut unmapped = false;
        let end = (0..self.capacity)
            .find(|&i| {
                if occupied[i] {
                    run = 0;
                } else if !mapped(self.address(i)) {
                    unmapped = true;
                    run = 0;
                } else {
                    run += 1;
                }
                run == count
            })
            .ok_or(if unmapped {
                io::ErrorKind::InvalidData
            } else {
                io::ErrorKind::WouldBlock
            })?;
        let start = end + 1 - count;
        let offset = (start * PAGE_SIZE) as u64;
        if bytes.len() == count * PAGE_SIZE {
            // Already page-aligned. The caller retains the original Parcel
            // and its clearing policy, so no transport copy needs wiping.
            self.file.write_all_at(bytes, offset)?;
        } else {
            let mut buffer = vec![0; count * PAGE_SIZE];
            buffer[..bytes.len()].copy_from_slice(bytes);
            let result = self.file.write_all_at(&buffer, offset);
            parcel::wipe(&mut buffer[..bytes.len()]);
            result?;
        }
        self.active.insert(slot, start..start + count);
        Ok(self.address(start))
    }

    pub(crate) fn free_pointer(&mut self, pointer: usize) -> io::Result<u32> {
        let slot = self
            .active
            .iter()
            .find(|(_, pages)| self.address(pages.start) == pointer)
            .map(|(id, _)| *id as u32)
            .ok_or(io::ErrorKind::InvalidInput)?;
        self.clear(slot)?;
        Ok(slot)
    }

    pub(crate) fn clear(&mut self, slot: u32) -> io::Result<()> {
        let slot = slot as usize;
        let pages = self.active.get(&slot).ok_or(io::ErrorKind::InvalidInput)?;
        // Slot order no longer says which extent is last in the file.
        let remaining = self
            .active
            .iter()
            .filter(|(id, _)| **id != slot)
            .map(|(_, p)| p.end)
            .max()
            .unwrap_or(0);
        if pages.end > remaining {
            self.file.set_len((remaining * PAGE_SIZE) as u64)?;
        } else if pages.len() == 1 {
            static ZERO: [u8; PAGE_SIZE] = [0; PAGE_SIZE];
            self.file
                .write_all_at(&ZERO, (pages.start * PAGE_SIZE) as u64)?;
        } else {
            self.file.write_all_at(
                &vec![0; pages.len() * PAGE_SIZE],
                (pages.start * PAGE_SIZE) as u64,
            )?;
        }
        self.active.remove(&slot);
        Ok(())
    }
}

/// Outcome of a transaction a thread submitted.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Submission {
    Complete,
    /// The target died first: no reply will come.
    TargetDied,
    /// The call goes nowhere, and its thread learns it as from the kernel.
    Refused,
}

/// A pool thread slower than this to register is reported.
const SLOW_SPAWN: std::time::Duration = std::time::Duration::from_millis(50);

#[derive(Default)]
pub(crate) struct OpenFile {
    hardware: bool,
    max_threads: u32,
    spawn_pending: bool,
    // When the outstanding BR_SPAWN_LOOPER was handed out.
    spawn_requested: Option<std::time::Instant>,
    oneway_spam_detection: bool,
    loopers: BTreeMap<i64, Looper>,
    receiver: Option<Receiver>,
    // What each thread reads about its own submissions, in order.
    pub(crate) submissions: BTreeMap<i64, VecDeque<Submission>>,
    context_manager: Option<Lease>,
}

impl OpenFile {
    pub(crate) fn hardware() -> Self {
        Self {
            hardware: true,
            ..Self::default()
        }
    }

    pub(crate) fn device(&self) -> &'static [u8] {
        if self.hardware { HW_DEVICE } else { DEVICE }
    }

    pub(crate) fn hold_context(&mut self, manager: Lease) {
        self.context_manager = Some(manager);
    }

    pub(crate) fn looper_command(&mut self, tid: i64, command: LooperCommand) {
        let looper = self.loopers.entry(tid).or_default();
        match command {
            LooperCommand::Register => {
                if self.spawn_pending && !looper.entered && !looper.registered && !looper.exited {
                    self.spawn_pending = false;
                    looper.registered = true;
                    // Includes the runtime's own thread setup (JavaVM attach in
                    // Java processes). Reported only when it delays the pool.
                    if let Some(delay) = self.spawn_requested.take().map(|asked| asked.elapsed())
                        && delay >= SLOW_SPAWN
                    {
                        eprintln!(
                            "binder: thread do pool registrada {} ms depois do pedido tid={tid}",
                            delay.as_millis()
                        );
                    }
                }
            }
            LooperCommand::Enter if !looper.registered => looper.entered = true,
            LooperCommand::Enter => (),
            LooperCommand::Exit => looper.exited = true,
        }
    }

    pub(crate) fn waiting(&mut self, tid: i64, waiting: bool) {
        if let Some(looper) = self.loopers.get_mut(&tid) {
            looper.waiting = waiting;
        }
    }

    // The initial BC_ENTER_LOOPER thread is not charged against max_threads.
    // One BR_SPAWN_LOOPER remains outstanding until BC_REGISTER_LOOPER.
    pub(crate) fn request_looper(&mut self, tid: i64) -> bool {
        if self.spawn_pending
            || !self
                .loopers
                .get(&tid)
                .is_some_and(|l| (l.entered || l.registered) && !l.exited)
            || self.max_threads == 0
        {
            return false;
        }
        // A registered thread still counts against the limit after Exit
        // until thread_exit removes it. An exited waiter cannot serve work.
        let mut registered = 0;
        for looper in self.loopers.values() {
            if looper.waiting && !looper.exited && (looper.entered || looper.registered) {
                return false;
            }
            registered += u32::from(looper.registered);
            if registered >= self.max_threads {
                return false;
            }
        }
        self.spawn_pending = true;
        self.spawn_requested = Some(std::time::Instant::now());
        true
    }

    pub(crate) fn cancel_spawn(&mut self) {
        self.spawn_pending = false;
        self.spawn_requested = None;
    }

    pub(crate) fn thread_exit(&mut self, tid: i64) {
        self.loopers.remove(&tid);
        self.submissions.remove(&tid);
    }

    pub(crate) fn receiver_mapped(&self) -> bool {
        self.receiver.is_some()
    }

    pub(crate) fn register_receiver_mapping(&mut self, base: usize, len: usize, file: Arc<File>) {
        self.receiver = Some(Receiver {
            base,
            file,
            capacity: len.min(RECEIVER_BYTES) / PAGE_SIZE,
            active: Default::default(),
            reserved: Default::default(),
        });
    }

    pub(crate) fn receiver(&mut self) -> Option<&mut Receiver> {
        self.receiver.as_mut()
    }

    pub(crate) fn set_oneway_spam_detection(&mut self, enabled: bool) {
        self.oneway_spam_detection = enabled;
    }

    pub(crate) fn set_max_threads(&mut self, limit: u32) {
        self.max_threads = limit;
    }
}

#[cfg(test)]
mod arena_tests {
    use super::*;

    #[test]
    fn binder_pool_requests_one_thread_only_when_no_idle_looper_remains() {
        use LooperCommand::*;
        let mut file = OpenFile::default();
        file.looper_command(7, Enter);
        assert!(!file.request_looper(7));
        file.set_max_threads(1);
        file.looper_command(8, Register);
        assert!(!file.request_looper(8));
        assert!(file.request_looper(7));
        file.cancel_spawn();
        assert!(file.request_looper(7));
        assert!(!file.request_looper(7));
        file.looper_command(7, Register);
        assert!(!file.request_looper(7));
        file.looper_command(9, Register);
        assert!(!file.request_looper(9));
        file.set_max_threads(2);
        file.waiting(9, true);
        assert!(!file.request_looper(7));
        file.waiting(9, false);
        assert!(file.request_looper(7));
        file.looper_command(10, Register);
        assert!(!file.request_looper(7));
        file.thread_exit(9);
        file.looper_command(10, Exit);
        assert!(!file.request_looper(10));
        assert!(file.request_looper(7));
    }
    use crate::subsystems::linux::PAGE_SIZE;

    #[test]
    fn compositor_parcel_preserves_live_neighbors_and_exact_release() {
        let path = std::env::temp_dir().join(format!("aether-binder-arena-{}", std::process::id()));
        let file = File::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(path).unwrap();
        let mut arena = Receiver {
            base: PAGE_SIZE,
            file: Arc::new(file),
            capacity: 4,
            active: Default::default(),
            reserved: Default::default(),
        };
        let small = arena.reserve().unwrap();
        let first = arena.publish(small, &[7; 12], |_| true).unwrap();
        arena.unreserve(small);
        let large = arena.reserve().unwrap();
        let bytes = vec![0x5a; 21272 + 42 * 8 + 21];
        assert!(
            arena
                .publish(large, &bytes, |address| address != first + 2 * PAGE_SIZE)
                .is_err()
        );
        let next = arena.reserve().unwrap();
        assert!(arena.publish(large, &bytes, |_| true).is_err());
        arena.unreserve(next);
        let base = arena.publish(large, &bytes, |_| true).unwrap();
        arena.unreserve(large);
        assert!(arena.free_pointer(base + PAGE_SIZE).is_err());
        let last = arena.reserve().unwrap();
        let end = arena.publish(last, &[9; 12], |_| true).unwrap();
        arena.unreserve(last);
        assert!(arena.full());
        let file = arena.file.clone();
        let read = |at: usize, n: usize| {
            let mut data = vec![0; n];
            file.read_exact_at(&mut data, (at - PAGE_SIZE) as u64)
                .unwrap();
            data
        };
        assert_eq!(read(base, bytes.len()), bytes);
        assert_eq!(arena.free_pointer(base).unwrap(), large);
        assert!(arena.free_pointer(base).is_err());
        assert_eq!(read(base, 2 * PAGE_SIZE), vec![0; 2 * PAGE_SIZE]);
        assert_eq!(read(first, 12), [7; 12]);
        assert_eq!(read(end, 12), [9; 12]);
        let again = arena.reserve().unwrap();
        assert_eq!(arena.publish(again, &bytes, |_| true).unwrap(), base);
        arena.unreserve(again);
        for ptr in [end, base, first] {
            arena.free_pointer(ptr).unwrap();
        }
        assert_eq!(file.metadata().unwrap().len(), 0);
    }

    #[test]
    fn fragmented_receiver_places_large_reply_after_live_neighbor() {
        let path =
            std::env::temp_dir().join(format!("aether-binder-fragment-{}", std::process::id()));
        let file = File::options()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        std::fs::remove_file(path).unwrap();
        let mut binder = OpenFile::default();
        binder.register_receiver_mapping(PAGE_SIZE, 62 * PAGE_SIZE, Arc::new(file));
        let arena = binder.receiver().unwrap();
        let mut send = |bytes: &[u8]| {
            let slot = arena.reserve().unwrap();
            let pointer = arena.publish(slot, bytes, |_| true).unwrap();
            arena.unreserve(slot);
            (slot, pointer)
        };
        let (first, hole) = send(&[1]);
        let (second, neighbor) = send(&[2]);
        assert_eq!(arena.free_pointer(hole).unwrap(), first);
        let large = arena.reserve().unwrap();
        let bytes = vec![3; 5 * PAGE_SIZE];
        let ptr = arena.publish(large, &bytes, |_| true).unwrap();
        arena.unreserve(large);
        assert!(ptr > neighbor);
        assert!(arena.free_pointer(ptr + PAGE_SIZE).is_err());
        assert_eq!(arena.free_pointer(neighbor).unwrap(), second);
        let mut data = vec![0; bytes.len()];
        arena
            .file
            .read_exact_at(&mut data, (ptr - arena.base) as u64)
            .unwrap();
        assert_eq!(data, bytes);
        assert_eq!(arena.free_pointer(ptr).unwrap(), large);
        assert_eq!(arena.file.metadata().unwrap().len(), 0);

        // Fill all 62 pages with four deliveries, crossing the slot count.
        let mut deliveries = Vec::new();
        for pages in [16, 16, 16, 14] {
            let slot = arena.reserve().unwrap();
            let ptr = arena
                .publish(slot, &vec![1; pages * PAGE_SIZE], |_| true)
                .unwrap();
            arena.unreserve(slot);
            deliveries.push((slot, ptr));
        }
        assert!(arena.full());
        assert!(arena.reserve().is_none());
        for (slot, ptr) in deliveries {
            assert_eq!(arena.free_pointer(ptr).unwrap(), slot);
        }
        assert_eq!(arena.file.metadata().unwrap().len(), 0);
        for _ in 0..BROKER_SLOTS {
            arena.reserve().unwrap();
        }
        assert!(arena.reserve().is_none());
    }
}
