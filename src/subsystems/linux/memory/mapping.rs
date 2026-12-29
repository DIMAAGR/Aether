use super::AddressSpace;
use crate::platforms::memory::Reservation;
use crate::subsystems::android::binder::OpenFile;
use std::{
    fs::File,
    ops::Range,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Backing {
    Anonymous,
    PrivateFile,
    SharedReadOnlyFile,
    PendingIndex {
        backed: u64,
    },
    RecoveryIndex,
    ReadOnlyIndex,
    BinderReceiver,
    ExecutableFile,
    Relro {
        sealed: bool,
    },
    /// A page of data that opens with `code` bytes, of which the first `data`
    /// are headers. It runs once the linker makes it read-only (ADR 109).
    LateCode {
        code: usize,
        data: usize,
    },
    /// Memory shared with the owner of its descriptor, or a data file.
    SharedMemory {
        may_write: bool,
    },
}

pub(in crate::subsystems::linux) enum MappingSource {
    File(FileMapping),
    ApkSnapshot(Result<FileMapping, i64>),
    /// A data file of the app, with the access mode of its descriptor.
    Data {
        file: Arc<File>,
        name: Arc<[u8]>,
        access: u32,
    },
    RecoveryIndex {
        file: Arc<File>,
        pin: Arc<IndexPin>,
        name: Arc<[u8]>,
        key: (u64, u64),
    },
    Binder(Arc<Mutex<OpenFile>>),
    SharedMemory(Arc<crate::subsystems::linux::ashmem::Region>),
}

pub(in crate::subsystems::linux) struct FileMapping {
    pub file: std::sync::Arc<File>,
    pub relro: Option<Range<u64>>,
    pub late: Option<crate::platforms::thread_pointer::CodeSegment>,
    pub name: Arc<[u8]>,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::subsystems::linux) enum IndexFormat {
    Wal,
    Icing,
    IcingLog,
    IcingVector {
        max_file: u64,
    },
    IcingBitmap {
        max_file: u64,
    },
    IcingHeader {
        backed: bool,
    },
    IcingArray {
        backed: u64,
        requested: u64,
        max_file: u64,
        offset: u64,
        header: Option<u64>,
        shared: bool,
    },
}

/// One admitted index view. Every fragment keeps the
/// volume writer lease until the last fragment goes away. For a growing
/// array, end bounds the page-rounded reservation, the format bounds the
/// separate file growth, and shrink is forbidden at any size.
#[derive(Debug)]
pub(in crate::subsystems::linux) struct IndexPin {
    pub(in crate::subsystems::linux) format: IndexFormat,
    pub(in crate::subsystems::linux) _lease: Arc<crate::platforms::memory::file::WriterLease>,
    pub(in crate::subsystems::linux) end: u64,
}

#[derive(Clone, Debug)]
pub(super) enum ViewSource {
    File(Arc<File>),
    // Darwin retains the mapped vnode. Do not retain a second open
    // description: its later close could revoke unrelated SQLite locks.
    Index {
        _pin: Arc<IndexPin>,
        key: (u64, u64),
        // The explicit-flush trie needs the same file after guest descriptor
        // closure to recreate a private view on MADV_DONTNEED. The shared
        // SQLite and Icing paths retain no extra file description.
        private_file: Option<Arc<File>>,
    },
}

#[derive(Clone, Debug)]
pub(super) struct FileView {
    // A split mapping keeps this charge until both fragments are unmapped.
    pub(super) _credit: Option<Arc<File>>,
    pub(super) name: Arc<[u8]>,
    pub(super) offset: u64,
    pub(super) source: ViewSource,
}

#[derive(Debug)]
pub(super) struct Mapping {
    pub(super) range: Range<usize>,
    pub(super) backing: Backing,
    aux: Option<std::sync::Arc<Reservation>>,
    pub(super) file: Option<FileView>,
}

impl AddressSpace {
    pub(super) fn overlaps_immutable_file(&self, range: &Range<usize>) -> bool {
        let first = self.owned.partition_point(|m| m.range.end <= range.start);
        self.owned[first..]
            .iter()
            .take_while(|m| m.range.start < range.end)
            .any(|m| {
                matches!(
                    m.backing,
                    Backing::BinderReceiver
                        | Backing::PendingIndex { .. }
                        | Backing::RecoveryIndex
                        | Backing::ReadOnlyIndex
                        | Backing::ExecutableFile
                        | Backing::Relro { sealed: true }
                )
            })
    }

    /// The mappings that share a byte with `range`, in address order.
    pub(super) fn overlapping(&self, range: &Range<usize>) -> &[Mapping] {
        let first = self.owned.partition_point(|m| m.range.end <= range.start);
        let met = &self.owned[first..];
        &met[..met.partition_point(|m| m.range.start < range.end)]
    }

    pub(super) fn remove(&mut self, range: &Range<usize>) {
        // Only the sorted window that meets `range` changes; the rest of
        // `owned` keeps its place.
        let mut first = self.owned.partition_point(|m| m.range.end <= range.start);
        let mut last = first + self.owned[first..].partition_point(|m| m.range.start < range.end);
        if first < last && self.owned[first].range.start < range.start {
            let left = &mut self.owned[first];
            if left.range.end > range.end {
                // Only a split needs two holders of the reservation and credit.
                // Leave the original start on the suffix until offset adjustment.
                let prefix = Mapping {
                    range: left.range.start..range.start,
                    backing: left.backing,
                    aux: left.aux.clone(),
                    file: left.file.clone(),
                };
                self.owned.insert(first, prefix);
                last += 1;
            } else {
                left.range.end = range.start;
            }
            first += 1;
        }
        if first < last && self.owned[last - 1].range.end > range.end {
            last -= 1;
            let right = &mut self.owned[last];
            if let Some(file) = &mut right.file {
                file.offset += (range.end - right.range.start) as u64;
            }
            right.range.start = range.end;
        }
        if first < last {
            self.owned.drain(first..last);
        }
        self.clear_names(range);
    }

    pub(super) fn clear_names(&mut self, range: &Range<usize>) {
        // Names are disjoint but follow insertion order. At most one straddles
        // both edges, and its suffix must remain next to the retained prefix.
        let mut kept = 0;
        let mut split = None;
        self.names.retain_mut(|(named, name)| {
            if named.start < range.end && named.end > range.start {
                if named.start < range.start {
                    if named.end > range.end {
                        split = Some((kept + 1, (range.end..named.end, name.clone())));
                    }
                    named.end = range.start;
                } else if named.end > range.end {
                    named.start = range.end;
                } else {
                    return false;
                }
            }
            kept += 1;
            true
        });
        if let Some((at, right)) = split {
            self.names.insert(at, right);
        } else if self.names.is_empty() {
            self.names = Vec::new();
        }
    }

    pub(super) fn insert(
        &mut self,
        range: Range<usize>,
        backing: Backing,
        aux: Option<std::sync::Arc<Reservation>>,
        file: Option<FileView>,
    ) {
        self.remove(&range);
        let at = self.owned.partition_point(|r| r.range.start < range.start);
        self.owned.insert(
            at,
            Mapping {
                range,
                backing,
                aux,
                file,
            },
        );
    }

    /// Fim do trecho contínuo do convidado que começa em `range.start`.
    pub(super) fn mapped_prefix(&self, range: &Range<usize>) -> usize {
        let first = self.owned.partition_point(|m| m.range.end <= range.start);
        let mut end = range.start;
        for mapping in &self.owned[first..] {
            if mapping.range.start > end {
                break;
            }
            end = mapping.range.end.min(range.end);
            if end == range.end {
                break;
            }
        }
        end
    }
}
