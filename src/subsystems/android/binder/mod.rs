//! Binder Android. A descrição aberta pertence ao processo convidado.

mod context_transport;
mod domain;
pub(crate) mod host_service;
mod members;
mod node_refs;
mod parcel;
pub(crate) use node_refs::{STRONG, WEAK};
mod policy;
pub(crate) mod wire;

pub(crate) use context_transport::supervise;
use domain::Lease;
pub(crate) use domain::{ContextError, ContextNode, Domain};
pub(crate) use parcel::{
    CLEAR_BUF, Delivery, MAX_OFFSETS, MAX_PARCEL, Parcel, STATUS_CODE, valid_transaction_flags,
};
pub use policy::FixturePrincipal;

use std::{
    collections::{BTreeMap, VecDeque},
    fs::File,
    io,
    os::unix::fs::FileExt,
    sync::Arc,
};

pub(crate) const DEVICE: &[u8] = b"/dev/binder";
pub(crate) const VERSION: u32 = 8; // binder_uintptr_t de 64 bits.

#[derive(Default)]
struct Looper {
    entered: bool,
    exited: bool,
}

pub(crate) enum LooperCommand {
    Enter,
    Exit,
}

pub(crate) struct Receiver {
    pub(crate) base: usize,
    pub(crate) file: Arc<File>,
    capacity: usize,
    active: std::collections::BTreeSet<usize>,
    reserved: std::collections::BTreeSet<usize>,
}

impl Receiver {
    pub(crate) fn full(&self) -> bool {
        self.active.len() == self.capacity
    }

    pub(crate) fn reserve(&mut self) -> Option<u32> {
        let slot = (0..self.capacity)
            .find(|slot| !self.active.contains(slot) && !self.reserved.contains(slot))?;
        self.reserved.insert(slot);
        Some(slot as u32)
    }

    pub(crate) fn unreserve(&mut self, slot: u32) {
        self.reserved.remove(&(slot as usize));
    }

    pub(crate) fn address(&self, slot: u32) -> usize {
        self.base + slot as usize * crate::subsystems::linux::PAGE_SIZE
    }

    pub(crate) fn publish(&mut self, slot: u32, bytes: &[u8]) -> io::Result<()> {
        let slot = slot as usize;
        let page = crate::subsystems::linux::PAGE_SIZE;
        if !self.reserved.contains(&slot) || self.active.contains(&slot) || bytes.len() > page {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut buffer = vec![0; page];
        buffer[..bytes.len()].copy_from_slice(bytes);
        self.file.write_all_at(&buffer, (slot * page) as u64)?;
        self.active.insert(slot);
        Ok(())
    }

    pub(crate) fn free_pointer(&mut self, pointer: usize) -> io::Result<u32> {
        let page = crate::subsystems::linux::PAGE_SIZE;
        let delta = pointer
            .checked_sub(self.base)
            .filter(|delta| delta % page == 0)
            .ok_or(io::ErrorKind::InvalidInput)?;
        let slot = (delta / page)
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidInput)?;
        self.clear(slot)?;
        Ok(slot)
    }

    pub(crate) fn clear(&mut self, slot: u32) -> io::Result<()> {
        let page = crate::subsystems::linux::PAGE_SIZE;
        let slot = slot as usize;
        if !self.active.contains(&slot) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if self.active.last() == Some(&slot) {
            let remaining = self
                .active
                .range(..slot)
                .next_back()
                .map_or(0, |slot| slot + 1);
            self.file.set_len((remaining * page) as u64)?;
        } else {
            // Keep older parcels mapped while clearing the bytes of the released slot.
            self.file
                .write_all_at(&vec![0; page], (slot * page) as u64)?;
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
}

#[derive(Default)]
pub(crate) struct OpenFile {
    max_threads: u32,
    oneway_spam_detection: bool,
    loopers: BTreeMap<i64, Looper>,
    receiver: Option<Receiver>,
    // What each thread reads about its own submissions, in order.
    pub(crate) submissions: BTreeMap<i64, VecDeque<Submission>>,
    context_manager: Option<Lease>,
}

impl OpenFile {
    pub(crate) fn hold_context(&mut self, manager: Lease) {
        self.context_manager = Some(manager);
    }

    pub(crate) fn looper_command(&mut self, tid: i64, command: LooperCommand) {
        let looper = self.loopers.entry(tid).or_default();
        match command {
            LooperCommand::Enter => looper.entered = true,
            LooperCommand::Exit => looper.exited = true,
        }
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
            capacity: (len / crate::subsystems::linux::PAGE_SIZE).min(32),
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
