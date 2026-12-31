//! Publication of an admitted existing short Bionic property.
//! Layout and ordering follow bionic android-15.0.0_r1's prop_area, prop_info
//! and SystemProperties::Update. Guests only receive read-only descriptors.

use crate::core::constants::session as session_files;
use crate::core::constants::units::KIB;

use crate::platforms::{memory, wait_address::SharedWake};
use std::{
    fs::File,
    io,
    os::{
        fd::AsFd,
        unix::fs::{FileExt, MetadataExt},
    },
    sync::atomic::{AtomicU32, Ordering},
};

mod area_add;
mod info;
mod persistent;
mod reader;
mod readiness;
mod service;
#[cfg(feature = "keystore")]
pub(crate) use area_add::with_property;
pub(crate) use reader::{PropertyReader, parse_bool};
#[cfg(feature = "keystore")]
pub(crate) use readiness::omit_text_classifier;
pub(crate) use readiness::{Readiness, SessionProduct, serve_readiness};
pub(crate) use service::{POWER_CONTROL, PropertyClient, SessionAreas, serve_participant};

const AREA_SIZE: usize = 128 * KIB as usize;
const PROPERTY_INFO_LIMIT: u64 = 4 * crate::core::constants::units::MIB;
const HEADER_SIZE: usize = 128;
const VALUE_CAPACITY: usize = 92;
const NODE_SIZE: usize = 20;
const DIRTY_BACKUP: usize = HEADER_SIZE + NODE_SIZE;
const GLOBAL_SERIAL: usize = 4;
const AREA_MAGIC: u32 = 0x504f5250;
const AREA_VERSION: u32 = 0xfc6ed0ab;
const INITIAL_USED: usize = NODE_SIZE + VALUE_CAPACITY;

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "invalid Bionic property area or record",
    )
}

fn word(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// A new Bionic area accounts for the root node and dirty backup in its
/// used byte count. The initial serial and all remaining bytes are zero.
pub(crate) fn empty_area() -> Vec<u8> {
    let mut area = vec![0; AREA_SIZE];
    for (slot, value) in area
        .chunks_exact_mut(4)
        .zip([INITIAL_USED as u32, 0, AREA_MAGIC, AREA_VERSION])
    {
        slot.copy_from_slice(&value.to_le_bytes());
    }
    area
}

fn data(bytes: &[u8]) -> Option<&[u8]> {
    if word(bytes, 8)? != AREA_MAGIC || word(bytes, 12)? != AREA_VERSION {
        return None;
    }
    let used = word(bytes, 0)? as usize;
    if used < INITIAL_USED {
        return None;
    }
    bytes.get(HEADER_SIZE..HEADER_SIZE.checked_add(used)?)
}

fn find_sibling(bytes: &[u8], mut offset: usize, name: &[u8]) -> Option<usize> {
    use std::cmp::Ordering;
    // A cycle in a malformed trie must not keep the publisher running.
    for _ in 0..bytes.len() / NODE_SIZE {
        if offset == 0 || offset % 4 != 0 {
            return None;
        }
        let len = word(bytes, offset)? as usize;
        let start = offset + NODE_SIZE;
        let label = bytes.get(start..start.checked_add(len + 1)?)?;
        if label.last() != Some(&0) {
            return None;
        }
        offset = match name.len().cmp(&len).then_with(|| name.cmp(&label[..len])) {
            Ordering::Less => word(bytes, offset + 8)? as usize,
            Ordering::Greater => word(bytes, offset + 12)? as usize,
            Ordering::Equal => return Some(offset),
        };
    }
    None
}

fn find_property(bytes: &[u8], name: &str) -> Option<usize> {
    find_record(data(bytes)?, name)
}

/// Search the validated data slice, returning the record's file offset.
/// Readers distinguish a malformed area header from an absent property.
fn find_record(bytes: &[u8], name: &str) -> Option<usize> {
    let mut node = 0;
    for part in name.split('.') {
        if part.is_empty() {
            return None;
        }
        node = find_sibling(bytes, word(bytes, node + 16)? as usize, part.as_bytes())?;
    }
    let record = word(bytes, node + 4)? as usize;
    if record < NODE_SIZE + VALUE_CAPACITY || record % 4 != 0 {
        return None;
    }
    let label = record + 4 + VALUE_CAPACITY;
    let name_with_nul = bytes.get(label..label.checked_add(name.len() + 1)?)?;
    (name_with_nul.last() == Some(&0) && &name_with_nul[..name.len()] == name.as_bytes())
        .then_some(HEADER_SIZE + record)
}

struct Area(usize);

impl Area {
    fn map(file: &File) -> io::Result<Self> {
        // SAFETY: an unfixed mapping of a privately owned backing, never executable.
        unsafe {
            memory::file::map(
                file.as_fd(),
                None,
                AREA_SIZE,
                0,
                true,
                memory::Protection::ReadWrite,
            )
        }
        .map(Self)
    }

    fn snapshot(&self) -> Vec<u8> {
        let mut bytes = vec![0; AREA_SIZE];
        // SAFETY: the entire mapping is readable and stable under the
        // publisher's exclusive writer capability. Guest mappings are read-only.
        unsafe {
            std::ptr::copy_nonoverlapping(self.0 as *const u8, bytes.as_mut_ptr(), AREA_SIZE);
        }
        bytes
    }

    fn serial(&self, offset: usize) -> &AtomicU32 {
        // SAFETY: offsets are aligned words within this pinned shared mapping.
        // All access to its serial by the publisher and Bionic is atomic.
        unsafe { AtomicU32::from_ptr((self.0 + offset) as *mut u32) }
    }
}

impl Drop for Area {
    fn drop(&mut self) {
        // SAFETY: the address and length identify the mapping owned by this Area.
        let _ = unsafe { memory::anonymous::unmap(self.0, AREA_SIZE) };
    }
}

/// A capability for one existing mutable property in a session-private context.
pub struct SessionProperty {
    context: Area,
    record: usize,
    publisher: Publisher,
}

struct Publisher {
    global: Area,
    wake: SharedWake,
    writer_lock: File,
}

fn validate_area(file: &File) -> io::Result<std::fs::Metadata> {
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() != AREA_SIZE as u64 || metadata.nlink() != 1 {
        return Err(invalid());
    }
    Ok(metadata)
}

impl Publisher {
    fn open(serial: File) -> io::Result<Self> {
        validate_area(&serial)?;
        memory::file::lock_exclusive(serial.as_fd())?;
        // The serial area may contain only the root and dirty backup.
        // data rejects a used count larger than this fixed prefix.
        let mut bytes = [0; HEADER_SIZE + NODE_SIZE + VALUE_CAPACITY];
        serial.read_exact_at(&mut bytes, 0)?;
        if data(&bytes).map(<[u8]>::len) != Some(NODE_SIZE + VALUE_CAPACITY) {
            return Err(invalid());
        }
        Ok(Self {
            global: Area::map(&serial)?,
            wake: SharedWake::load()?,
            writer_lock: serial,
        })
    }

    fn map_context(&self, context: &File) -> io::Result<Area> {
        let c = validate_area(context)?;
        let s = self.writer_lock.metadata()?;
        if (c.dev(), c.ino()) == (s.dev(), s.ino()) {
            return Err(invalid());
        }
        Area::map(context)
    }
}

impl SessionProperty {
    /// The trusted publisher supplies the allowed property and its context file.
    /// Read-only properties and service readiness require different capabilities.
    ///
    /// # Safety
    /// Both files must be installed by the supervisor for this session alone.
    /// Their size must remain fixed, the guest may receive only read-only
    /// mappings, and any other publisher must honor the lock on the serial file.
    pub unsafe fn open(context: File, serial: File, name: &str) -> io::Result<Self> {
        if name.starts_with("ro.") || name == session_files::SERVICE_MANAGER_READY {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        // SAFETY: the caller supplies the private and fixed-size backing described above.
        unsafe { Self::open_existing(context, serial, name) }
    }

    unsafe fn open_existing(context: File, serial: File, name: &str) -> io::Result<Self> {
        let publisher = Publisher::open(serial)?;
        let area = publisher.map_context(&context)?;
        let record = find_property(&area.snapshot(), name).ok_or_else(invalid)?;
        Ok(Self {
            context: area,
            record,
            publisher,
        })
    }

    /// Publishes first, then notifies waiters. A notification error can occur
    /// after the new value is observable and must not be treated as a rollback.
    /// Returns whether the property and global notifications found waiters.
    pub fn update(&mut self, value: &str) -> io::Result<(bool, bool)> {
        self.publisher.update(&self.context, self.record, value)
    }
}

impl Publisher {
    fn notify_global(&self) -> io::Result<bool> {
        self.global
            .serial(GLOBAL_SERIAL)
            .fetch_add(1, Ordering::Release);
        // SAFETY: the aligned serial remains mapped during the host wake.
        unsafe { self.wake.call(self.global.0 + GLOBAL_SERIAL) }
    }

    fn update(&self, context: &Area, record: usize, value: &str) -> io::Result<(bool, bool)> {
        if value.len() >= VALUE_CAPACITY || value.as_bytes().contains(&0) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let serial = context.serial(record);
        let old = serial.load(Ordering::Relaxed);
        let previous_len = (old >> 24) as usize;
        if old & 1 != 0 || previous_len >= VALUE_CAPACITY {
            return Err(invalid());
        }
        let slot = (context.0 + record + 4) as *mut u8;
        // SAFETY: the single writer owns the mapped context, the validated
        // layout has distinct backup and value slots, and readers follow the
        // Bionic serial protocol and use the backup while the serial is dirty.
        unsafe {
            std::ptr::copy_nonoverlapping(
                slot,
                (context.0 + DIRTY_BACKUP) as *mut u8,
                previous_len + 1,
            );
            serial.store(old | 1, Ordering::Release);
            // Dirty must be observed before subsequent writes to the value.
            std::sync::atomic::fence(Ordering::SeqCst);
            std::ptr::copy_nonoverlapping(value.as_ptr(), slot, value.len());
            slot.add(value.len()).write(0);
        }
        serial.store(
            ((value.len() as u32) << 24) | ((old.wrapping_add(2)) & 0x00ff_ffff),
            Ordering::Release,
        );
        self.global
            .serial(GLOBAL_SERIAL)
            .fetch_add(1, Ordering::Release);
        // SAFETY: both serial words remain mapped and aligned for the host calls.
        let (property, global) = unsafe {
            (
                self.wake.call(context.0 + record),
                self.wake.call(self.global.0 + GLOBAL_SERIAL),
            )
        };
        Ok((property?, global?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_trie_cannot_resolve_a_property() {
        let mut bytes = [0; 80];
        bytes[20..24].copy_from_slice(&1u32.to_le_bytes());
        bytes[32..36].copy_from_slice(&20u32.to_le_bytes());
        bytes[40] = b'a';
        assert_eq!(find_sibling(&bytes, 20, b"a"), Some(20));
        assert_eq!(find_sibling(&bytes, 20, b"b"), None);
        assert_eq!(find_sibling(&bytes, u32::MAX as usize, b"b"), None);
    }

    #[test]
    fn publisher_cannot_claim_services_ready_or_update_read_only_keys() {
        for name in ["servicemanager.ready", "ro.build.version.sdk"] {
            let open = || File::open("Cargo.toml").unwrap();
            // SAFETY: policy rejects the name before inspecting or mapping either file.
            let error = unsafe { SessionProperty::open(open(), open(), name) }
                .err()
                .unwrap();
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        }
    }
}
