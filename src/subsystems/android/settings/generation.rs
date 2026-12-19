//! The global table's `MemoryIntArray` (AET-169 G8.4). r1 `GenerationRegistry`
//! creates it as ashmem named by a random UUID and sends apps a read-only
//! descriptor. Here the host creates the shared memory, keeps the only
//! writable mapping, and exports a read-only descriptor the broker carries
//! as `SharedRegion::Settings`.
use crate::platforms::{memory, process::entropy};
use std::{
    collections::BTreeMap,
    fs::File,
    io,
    os::fd::AsFd,
    sync::{
        Arc,
        atomic::{AtomicI32, Ordering},
    },
};

/// `MemoryIntArray.getMaxSize()`.
const SLOTS: usize = 1024;
/// The host object behind the 4 KiB ashmem region: one 16 KiB page, the
/// size the broker requires of a settings region.
const REGION_BYTES: usize = 16384;

/// The writable mapping, private to the authority.
struct Array(usize);

impl Array {
    fn map(file: &File) -> io::Result<Self> {
        // SAFETY: an unfixed mapping of a privately created backing, never
        // executable, owned by this Array until Drop.
        unsafe {
            memory::file::map(
                file.as_fd(),
                None,
                REGION_BYTES,
                0,
                true,
                memory::Protection::ReadWrite,
            )
        }
        .map(Self)
    }

    fn slot(&self, index: usize) -> &AtomicI32 {
        assert!(index < SLOTS);
        // SAFETY: an aligned word inside this live mapping. Apps map the
        // same pages read-only and r1 `MemoryIntArray` reads them atomically.
        unsafe { AtomicI32::from_ptr((self.0 + index * 4) as *mut i32) }
    }
}

impl Drop for Array {
    fn drop(&mut self) {
        // SAFETY: the address and length identify the mapping this Array owns.
        let _ = unsafe { memory::anonymous::unmap(self.0, REGION_BYTES) };
    }
}

/// `UUID.randomUUID().toString()`.
fn random_label() -> io::Result<[u8; 36]> {
    let mut bytes = [0u8; 16];
    entropy(&mut bytes)?;
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let mut label = [0u8; 36];
    let mut at = 0;
    for (i, byte) in bytes.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            label[at] = b'-';
            at += 1;
        }
        for nibble in [byte >> 4, byte & 15] {
            label[at] = b"0123456789abcdef"[nibble as usize];
            at += 1;
        }
    }
    Ok(label)
}

/// A region's label and its read-only descriptor.
pub(crate) type Region = ([u8; 36], Arc<File>);

/// The array and the index each key was given. A predefined or set key has
/// its own index, from the first free slot; every other unset key shares
/// the `""` index.
pub(crate) struct Generations {
    array: Option<Array>,
    /// The region's label and its read-only descriptor.
    region: Option<Region>,
    indices: BTreeMap<String, usize>,
}

impl Generations {
    pub(crate) fn create() -> io::Result<Self> {
        let (writer, reader) = memory::file::shared_memory(REGION_BYTES as u64, true)?;
        let reader = reader.ok_or(io::ErrorKind::InvalidData)?;
        Ok(Self {
            array: Some(Array::map(&writer)?),
            region: Some((random_label()?, Arc::new(reader))),
            indices: BTreeMap::new(),
        })
    }

    /// No backing store: r1 then answers without generation data, as when
    /// `GenerationRegistry` is at capacity.
    pub(crate) fn unavailable() -> Self {
        Self {
            array: None,
            region: None,
            indices: BTreeMap::new(),
        }
    }

    /// `getKeyIndexLocked` with `createIfNotExist`, then the generation at
    /// that index and the region to send with it.
    pub(super) fn track(&mut self, key: &str) -> Option<(usize, i32, Region)> {
        let array = self.array.as_ref()?;
        let index = match self.indices.get(key) {
            Some(&index) => index,
            None => {
                let index = (0..SLOTS).find(|&i| array.slot(i).load(Ordering::Acquire) == 0)?;
                array.slot(index).store(1, Ordering::Release);
                self.indices.insert(key.into(), index);
                index
            }
        };
        let generation = array.slot(index).load(Ordering::Acquire);
        Some((index, generation, self.region.clone()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_version_4_uuids() {
        let label = random_label().unwrap();
        assert_ne!(label, random_label().unwrap());
        assert!(label.iter().enumerate().all(|(i, &b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        }));
        assert_eq!(label[14], b'4');
        assert!(matches!(label[19], b'8' | b'9' | b'a' | b'b'));
    }

    #[test]
    fn apps_read_what_the_authority_writes() {
        let mut generations = Generations::create().unwrap();
        let (index, generation, (_, reader)) = generations.track("a").unwrap();
        assert_eq!((index, generation), (0, 1));
        assert!(memory::file::readonly_shm(&reader, REGION_BYTES as u64).unwrap());
        // SAFETY: a fresh read-only mapping of the exported descriptor,
        // unmapped before the test returns.
        let view = unsafe {
            memory::file::map(
                reader.as_fd(),
                None,
                REGION_BYTES,
                0,
                true,
                memory::Protection::Read,
            )
        }
        .unwrap();
        generations
            .array
            .as_ref()
            .unwrap()
            .slot(0)
            .store(7, Ordering::Release);
        // SAFETY: the first aligned word of the live view.
        let seen = unsafe { AtomicI32::from_ptr(view as *mut i32) }.load(Ordering::Acquire);
        // SAFETY: the view mapped above, no longer used.
        unsafe { memory::anonymous::unmap(view, REGION_BYTES) }.unwrap();
        assert_eq!(seen, 7);
        assert_eq!(generations.track("a").unwrap().1, 7);
        assert!(Generations::unavailable().track("a").is_none());
    }
}
