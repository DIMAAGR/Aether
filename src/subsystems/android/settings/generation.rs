//! The global table's `MemoryIntArray` (AET-169 G8.4). r1 `GenerationRegistry`
//! creates it as ashmem named by a random UUID and sends apps a read-only
//! descriptor. Here the host creates the shared memory, keeps the only
//! writable mapping, and exports a read-only descriptor the broker carries
//! as `SharedRegion::Settings`.
use crate::core::constants::units::KIB;
use crate::{
    android::{binder::refusal::note, uuid::random_v4},
    platforms::memory,
};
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
const REGION_BYTES: usize = 16 * KIB as usize;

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

/// A region's label and its read-only descriptor.
pub(super) type Region = ([u8; 36], Arc<File>);

/// The array and the index each key was given. A predefined or set key has
/// its own index, from the first free slot; every other unset key shares
/// the `""` index.
#[derive(Default)]
pub(super) struct Generations {
    backing: Option<Backing>,
    indices: BTreeMap<String, usize>,
}

struct Backing {
    array: Array,
    region: Region,
}

impl Backing {
    fn create() -> io::Result<Self> {
        let (writer, reader) = memory::file::shared_memory(REGION_BYTES as u64, true)?;
        let reader = reader.ok_or(io::ErrorKind::InvalidData)?;
        Ok(Self {
            array: Array::map(&writer)?,
            region: (random_v4()?, Arc::new(reader)),
        })
    }
}

impl Generations {
    #[cfg(test)]
    pub(super) fn allocated(&self) -> bool {
        self.backing.is_some()
    }

    /// r1 getBackingStoreLocked only creates a region for an authorized
    /// tracking read. On failure omit the fields and let the next read retry.
    pub(super) fn track(&mut self, key: &str) -> Option<(usize, i32, Region)> {
        self.track_with(key, Backing::create)
    }

    fn track_with(
        &mut self,
        key: &str,
        create: impl FnOnce() -> io::Result<Backing>,
    ) -> Option<(usize, i32, Region)> {
        if self.backing.is_none() {
            match create() {
                Ok(backing) => self.backing = Some(backing),
                Err(error) => {
                    note(format_args!(
                        "settings-authority: generation tracker unavailable kind={:?}",
                        error.kind()
                    ));
                    return None;
                }
            }
        }
        let Backing { array, region } = self.backing.as_ref()?;
        let index = match self.indices.get(key) {
            Some(&index) => index,
            None => {
                // This registry starts zeroed, owns the sole writable mapping
                // and never retires individual keys. Its dense prefix therefore
                // ends at the first free slot, even after a failed acquisition.
                let index = self.indices.len();
                if index == SLOTS {
                    return None;
                }
                array.slot(index).store(1, Ordering::Release);
                self.indices.insert(key.into(), index);
                index
            }
        };
        let generation = array.slot(index).load(Ordering::Acquire);
        Some((index, generation, region.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_version_4_uuids() {
        let label = random_v4().unwrap();
        assert_ne!(label, random_v4().unwrap());
        assert!(label.iter().enumerate().all(|(i, &b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
        }));
        assert_eq!(label[14], b'4');
        assert!(matches!(label[19], b'8' | b'9' | b'a' | b'b'));
    }

    #[test]
    fn apps_read_what_the_authority_writes() {
        let mut generations = Generations::default();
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
            .backing
            .as_ref()
            .unwrap()
            .array
            .slot(0)
            .store(7, Ordering::Release);
        // SAFETY: the first aligned word of the live view.
        let seen = unsafe { AtomicI32::from_ptr(view as *mut i32) }.load(Ordering::Acquire);
        // SAFETY: the view mapped above, no longer used.
        unsafe { memory::anonymous::unmap(view, REGION_BYTES) }.unwrap();
        assert_eq!(seen, 7);
        assert_eq!(generations.track("a").unwrap().1, 7);
    }

    #[test]
    fn a_failed_acquisition_consumes_no_index_and_allows_a_retry() {
        let mut generations = Generations::default();
        assert!(
            generations
                .track_with("lost", || Err(io::ErrorKind::OutOfMemory.into()))
                .is_none()
        );
        assert!(!generations.allocated());
        assert_eq!(generations.track("other").unwrap().0, 0);
        assert_eq!(
            generations
                .track_with("lost", || panic!("region already held"))
                .unwrap()
                .0,
            1
        );
    }
}
