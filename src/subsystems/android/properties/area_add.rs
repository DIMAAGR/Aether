//! Bionic prop_area insertion, with unpublished offsets staged before commit.

use super::{AREA_SIZE, Area, HEADER_SIZE, NODE_SIZE, VALUE_CAPACITY, data, invalid, word};
use std::{cmp::Ordering, io, sync::atomic::Ordering::Release};

const RECORD_SIZE: usize = 4 + VALUE_CAPACITY;
const LONG_FLAG: u32 = 1 << 16;
const LONG_LEGACY: &[u8] = b"Must use __system_property_read_callback() to read";

fn insert(bytes: &[u8], name: &str) -> io::Result<(usize, Vec<u8>)> {
    let mut parts = name.split('.');
    let mut link = 16;
    for part in parts.by_ref() {
        let mut found = None;
        for _ in 0..=bytes.len() / NODE_SIZE {
            let offset = word(bytes, link).ok_or_else(invalid)? as usize;
            if offset == 0 {
                // Node offsets are relative to the data section. The last
                // node points directly at the record appended after the chain.
                let suffix = std::iter::once(part).chain(parts);
                let size = |label: &str| (NODE_SIZE + label.len() + 1).next_multiple_of(4);
                let mut staged = vec![0; suffix.clone().map(size).sum()];
                let mut node = 0;
                for label in suffix {
                    let next = node + size(label);
                    let field = if next == staged.len() { 4 } else { 16 };
                    put(&mut staged, node, label.len() as u32);
                    put(&mut staged, node + field, (bytes.len() + next) as u32);
                    let start = node + NODE_SIZE;
                    staged[start..start + label.len()].copy_from_slice(label.as_bytes());
                    node = next;
                }
                return Ok((link, staged));
            }
            if offset < NODE_SIZE + VALUE_CAPACITY || offset % 4 != 0 {
                return Err(invalid());
            }
            let length = word(bytes, offset).ok_or_else(invalid)? as usize;
            let start = offset + NODE_SIZE;
            let label = bytes.get(start..start + length).ok_or_else(invalid)?;
            link = match part
                .len()
                .cmp(&length)
                .then_with(|| part.as_bytes().cmp(label))
            {
                Ordering::Less => offset + 8,
                Ordering::Greater => offset + 12,
                Ordering::Equal => {
                    found = Some(offset);
                    break;
                }
            };
        }
        // The matching offset is the parent for the next component.
        link = found.ok_or_else(invalid)? + 16;
    }
    let link = link - 12;
    if word(bytes, link) != Some(0) {
        return Err(invalid());
    }
    Ok((link, Vec::new()))
}

fn put(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// No reachable byte changes until the entire insertion fits. Live and
/// offline writers share the layout, but only live readers require atomics.
struct Insertion {
    link: usize,
    start: usize,
    staged: Vec<u8>,
}

fn plan(bytes: &[u8], name: &str, value: &str) -> io::Result<Insertion> {
    let start = bytes.len();
    let (link, mut staged) = insert(bytes, name)?;
    let record = staged.len();
    let record_len = (RECORD_SIZE + name.len() + 1).next_multiple_of(4);
    staged.resize(record + record_len, 0);
    staged[record + RECORD_SIZE..record + RECORD_SIZE + name.len()]
        .copy_from_slice(name.as_bytes());
    if value.len() < VALUE_CAPACITY {
        put(&mut staged, record, (value.len() as u32) << 24);
        staged[record + 4..record + 4 + value.len()].copy_from_slice(value.as_bytes());
    } else if name.starts_with("ro.") {
        put(
            &mut staged,
            record,
            (LONG_LEGACY.len() as u32) << 24 | LONG_FLAG,
        );
        staged[record + 4..record + 4 + LONG_LEGACY.len()].copy_from_slice(LONG_LEGACY);
        put(&mut staged, record + 4 + 56, record_len as u32);
        staged.extend_from_slice(value.as_bytes());
        staged.resize((staged.len() + 1).next_multiple_of(4), 0);
    } else {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let end = start + staged.len();
    if start % 4 != 0 || end > AREA_SIZE - HEADER_SIZE {
        return Err(io::ErrorKind::StorageFull.into());
    }
    Ok(Insertion { link, start, staged })
}

impl Area {
    pub(super) fn add(&self, snapshot: &[u8], name: &str, value: &str) -> io::Result<()> {
        let bytes = data(snapshot).ok_or_else(invalid)?;
        let Insertion { link, start, staged } = plan(bytes, name, value)?;
        let end = start + staged.len();
        // SAFETY: the range is checked above and unreachable until the release
        // publication. Only the session writer can allocate or modify this area.
        unsafe {
            std::ptr::copy_nonoverlapping(
                staged.as_ptr(),
                (self.0 + HEADER_SIZE + start) as *mut u8,
                staged.len(),
            );
        }
        self.serial(0).store(end as u32, Release);
        self.serial(HEADER_SIZE + link).store(start as u32, Release);
        Ok(())
    }
}

/// A copy of `area` where `name` is `value`, for a snapshot nobody maps yet.
#[cfg(any(test, feature = "keystore"))]
pub(crate) fn with_property(area: &[u8], name: &str, value: &str) -> io::Result<Vec<u8>> {
    if area.len() != AREA_SIZE {
        return Err(invalid());
    }
    let used = data(area).ok_or_else(invalid)?;
    let Some(record) = super::find_record(used, name) else {
        let Insertion { link, start, staged } = plan(used, name, value)?;
        let mut bytes = area.to_vec();
        let end = start + staged.len();
        bytes[HEADER_SIZE + start..HEADER_SIZE + end].copy_from_slice(&staged);
        put(&mut bytes, 0, end as u32);
        put(&mut bytes, HEADER_SIZE + link, start as u32);
        return Ok(bytes);
    };
    if value.len() >= VALUE_CAPACITY {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = area.to_vec();
    put(&mut bytes, record, (value.len() as u32) << 24);
    let slot = &mut bytes[record + 4..record + 4 + VALUE_CAPACITY];
    slot.fill(0);
    slot[..value.len()].copy_from_slice(value.as_bytes());
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_long_read_only_record_without_rewriting_reachable_data() {
        use crate::platforms::memory::{self, Protection};
        // SAFETY: the test owns the anonymous nonexecutable mapping exclusively.
        let base =
            unsafe { memory::anonymous::map(None, AREA_SIZE, Protection::ReadWrite) }.unwrap();
        let area = Area(base);
        area.serial(0)
            .store((NODE_SIZE + VALUE_CAPACITY) as u32, Release);
        area.serial(8).store(0x504f5250, Release);
        area.serial(12).store(0xfc6ed0ab, Release);
        let name = "ro.aether.long";
        let value = "a".repeat(VALUE_CAPACITY + 1);
        area.add(&area.snapshot(), name, &value).unwrap();
        let snapshot = area.snapshot();
        let record = super::super::find_property(&snapshot, name).unwrap();
        assert_eq!(word(&snapshot, record).unwrap() & LONG_FLAG, LONG_FLAG);
        let value_offset = record + word(&snapshot, record + 4 + 56).unwrap() as usize;
        assert_eq!(
            &snapshot[value_offset..value_offset + value.len()],
            value.as_bytes()
        );
        assert_eq!(snapshot[value_offset + value.len()], 0);
        let copy = with_property(&snapshot, "persist.sys.timezone", "America/Bahia").unwrap();
        let record = super::super::find_property(&copy, "persist.sys.timezone").unwrap();
        assert_eq!(&copy[record + 4..record + 18], b"America/Bahia\0");
        assert!(super::super::find_property(&copy, name).is_some());
        let copy = with_property(&copy, "persist.sys.timezone", "UTC").unwrap();
        assert_eq!(
            super::super::find_property(&copy, "persist.sys.timezone"),
            Some(record)
        );
        assert_eq!(word(&copy, record), Some(3 << 24));
        assert_eq!(&copy[record + 4..record + 18], b"UTC\0\0\0\0\0\0\0\0\0\0\0");
        assert!(with_property(&snapshot[1..], "a.b", "c").is_err());
        assert!(area.add(&snapshot, name, "replace").is_err());
        assert_eq!(snapshot, area.snapshot());
    }
}
