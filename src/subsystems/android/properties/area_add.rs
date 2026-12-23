//! Bionic prop_area insertion, with unpublished offsets staged before commit.

use super::{AREA_SIZE, Area, HEADER_SIZE, NODE_SIZE, VALUE_CAPACITY, data, invalid, word};
use std::{cmp::Ordering, io, sync::atomic::Ordering::Release};

const RECORD_SIZE: usize = 4 + VALUE_CAPACITY;
const LONG_FLAG: u32 = 1 << 16;
const LONG_LEGACY: &[u8] = b"Must use __system_property_read_callback() to read";

fn insert(bytes: &[u8], name: &str) -> io::Result<(usize, usize, Vec<u8>)> {
    let mut parts = name.split('.');
    let mut link = 16;
    for part in parts.by_ref() {
        let mut found = false;
        for _ in 0..=bytes.len() / NODE_SIZE {
            let offset = word(bytes, link).ok_or_else(invalid)? as usize;
            if offset == 0 {
                return Ok((
                    link,
                    bytes.len(),
                    std::iter::once(part)
                        .chain(parts)
                        .flat_map(|label| {
                            let mut node =
                                vec![0; (NODE_SIZE + label.len() + 1).next_multiple_of(4)];
                            put(&mut node, 0, label.len() as u32);
                            node[NODE_SIZE..NODE_SIZE + label.len()]
                                .copy_from_slice(label.as_bytes());
                            node
                        })
                        .collect(),
                ));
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
                    found = true;
                    break;
                }
            };
        }
        if !found {
            return Err(invalid());
        }
        // For the matched node, traverse its child link on the next iteration.
        link = word(bytes, link).ok_or_else(invalid)? as usize + 16;
    }
    let link = link - 12;
    if word(bytes, link) != Some(0) {
        return Err(invalid());
    }
    Ok((link, bytes.len(), Vec::new()))
}

fn put(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

impl Area {
    pub(super) fn add(&self, snapshot: &[u8], name: &str, value: &str) -> io::Result<()> {
        let bytes = data(snapshot).ok_or_else(invalid)?;
        let (link, start, mut staged) = insert(bytes, name)?;
        let record = staged.len();
        let mut node = 0;
        while node < record {
            let len = word(&staged, node).expect("staged node") as usize;
            let next = node + (NODE_SIZE + len + 1).next_multiple_of(4);
            let field = if next == record { 4 } else { 16 };
            put(&mut staged, node + field, (start + next) as u32);
            node = next;
        }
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
    use crate::platforms::memory::{self, Protection};
    if area.len() != AREA_SIZE {
        return Err(invalid());
    }
    // SAFETY: a new anonymous mapping, never executable and owned by the Area.
    let copy = Area(unsafe { memory::anonymous::map(None, AREA_SIZE, Protection::ReadWrite) }?);
    // SAFETY: both ranges hold AREA_SIZE bytes and the mapping is not shared.
    unsafe {
        std::ptr::copy_nonoverlapping(area.as_ptr(), copy.0 as *mut u8, AREA_SIZE);
    }
    let Some(record) = super::find_property(area, name) else {
        copy.add(area, name, value)?;
        return Ok(copy.snapshot());
    };
    let mut bytes = copy.snapshot();
    if value.len() >= VALUE_CAPACITY {
        return Err(io::ErrorKind::InvalidInput.into());
    }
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
