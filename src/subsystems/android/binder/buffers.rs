//! Mapping geometry is a guest ABI fact. The backing is checked by Linux
//! at reservation and again at publication, never cached across the wait.
use super::parcel;
use crate::subsystems::guest_abi::PAGE_SIZE;
use std::{collections::BTreeMap, fs::File, io, os::unix::fs::FileExt, sync::Arc};

pub(super) const BROKER_SLOTS: usize = 32;
pub(super) const RECEIVER_BYTES: usize =
    crate::core::constants::units::MIB as usize - 2 * PAGE_SIZE;
const RECEIVER_PAGES: usize = RECEIVER_BYTES / PAGE_SIZE;

pub(crate) struct Receiver {
    pub(crate) base: usize,
    pub(crate) file: Arc<File>,
    pub(super) capacity: usize,
    // Broker slots name outstanding deliveries. The mapped extent can span
    // more than one page, and only its first byte can release the slot.
    pub(super) active: BTreeMap<usize, std::ops::Range<usize>>,
    // Before the size is known, each reader holds one page, independent of its ID.
    pub(super) reserved: BTreeMap<usize, usize>,
}

impl Receiver {
    pub(super) fn new(base: usize, len: usize, file: Arc<File>) -> Self {
        Self {
            base,
            file,
            capacity: len.min(RECEIVER_BYTES) / PAGE_SIZE,
            active: Default::default(),
            reserved: Default::default(),
        }
    }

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
    // Publishing only needs the pages. Its empty callback avoids computing
    // a slot mask that the broker has already assigned.
    fn occupied(
        &self,
        except: Option<usize>,
        mut visit: impl FnMut(usize),
    ) -> [bool; RECEIVER_PAGES] {
        let mut busy = [false; RECEIVER_PAGES];
        for (&id, pages) in &self.active {
            visit(id);
            busy[pages.clone()].fill(true);
        }
        for (&id, &page) in &self.reserved {
            visit(id);
            if Some(id) != except {
                busy[page] = true;
            }
        }
        busy
    }

    pub(crate) fn reserve(&mut self) -> Option<u32> {
        if self.active.len() == BROKER_SLOTS {
            return None;
        }
        // The first clear bit is the lowest free broker ID. The page is
        // independent: a large live parcel can cover several pages.
        const { assert!(BROKER_SLOTS == u32::BITS as usize) }
        let mut slots = 0u32;
        let busy = self.occupied(None, |id| slots |= 1 << id);
        let slot = slots.trailing_ones() as usize;
        if slot == BROKER_SLOTS {
            return None;
        }
        let page = busy[..self.capacity].iter().position(|busy| !busy)?;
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
        let occupied = self.occupied(Some(slot), |_| {});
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
