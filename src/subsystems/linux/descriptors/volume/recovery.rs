//! Revocable shared writable mappings of Icing and SQLite WAL indexes: the
//! SystemServer recovery database, and an app's own `*-shm` sidecars.
//! The descriptor table serializes admission with both ways to truncate.
//! Descriptor closure retires POSIX locks, but not an existing VMA.
use super::*;
use crate::platforms::memory::file::WriterLease;
use crate::subsystems::linux::memory::{
    IndexFormat, IndexPin, MappingSource, RECOVERY_INDEX_BYTES,
};
use std::sync::Weak;

const PATH: &[u8] = b"/data/system/recoverablekeystore.db-shm";
// PersistentHashMap::kMetadataFileSize (r1) is sizeof(Crcs) + sizeof(Info).
const HEADER_BYTES: u64 = 32;
const HEADER: &[u8] =
    b"/data/system_ce/0/appsearch/icing/document_dir/uri_mapper/persistent_hash_map.m";
// IntegerIndex::kMetadataFileSize (r1) is sizeof(Crcs) + sizeof(Info).
const INTEGER_HEADER_BYTES: u64 = 24;
const INTEGER_HEADER: &[u8] =
    b"/data/system_ce/0/appsearch/icing/integer_index_dir/integer_index.m";
// EmbeddingIndex::kMetadataFileSize (r1) is sizeof(Crcs) + sizeof(Info).
const EMBEDDING_HEADER_BYTES: u64 = 1024;
const EMBEDDING_HEADER: &[u8] = b"/data/system_ce/0/appsearch/icing/embedding_index_dir/metadata";
const JOIN_HEADER: &[u8] = b"/data/system_ce/0/appsearch/icing/qualified_id_join_index_dir/schema_joinable_id_to_posting_list_mapper/persistent_hash_map.m";
const JOIN_PREFIX: &[u8] = b"/data/system_ce/0/appsearch/icing/qualified_id_join_index_dir/schema_joinable_id_to_posting_list_mapper/persistent_hash_map.";
const JOIN_MAX_ENTRIES: u64 = 1 << 20;
const VECTOR_HEADER_BYTES: u64 = 24;
const DOCUMENT_ID_MAPPER: &[u8] =
    b"/data/system_ce/0/appsearch/icing/document_dir/document_id_mapper";
// DocumentStore allows 2^22 document ids. FileBackedVector<int64_t>
// rounds header plus elements up in 16K-element increments.
const DOCUMENT_ID_MAPPER_MAX: u64 =
    (VECTOR_HEADER_BYTES + (1 << 22) * 8).next_multiple_of(GROW_ELEMENTS * 8);
const CORPUS_SCORE_CACHE: &[u8] =
    b"/data/system_ce/0/appsearch/icing/document_dir/corpus_score_cache";
// Each corpus requires at least its int32_t value and a terminator in the
// 128 KiB suffix array. CorpusAssociatedScoreData occupies eight bytes.
const CORPUS_SCORE_CACHE_MAX: u64 =
    (VECTOR_HEADER_BYTES + (ARRAY_BYTES / 5) * 8).next_multiple_of(GROW_ELEMENTS * 8);
const DOCUMENT_SCORE_CACHE: &[u8] = b"/data/system_ce/0/appsearch/icing/document_dir/score_cache";
// DocumentAssociatedScoreData is a packed 20-byte value for each DocumentId.
const DOCUMENT_SCORE_CACHE_MAX: u64 =
    (VECTOR_HEADER_BYTES + (1 << 22) * 20).next_multiple_of(GROW_ELEMENTS * 20);
const DOCUMENT_FILTER_CACHE: &[u8] = b"/data/system_ce/0/appsearch/icing/document_dir/filter_cache";
// DocumentFilterData is a packed 12-byte value for each DocumentId.
const DOCUMENT_FILTER_CACHE_MAX: u64 =
    (VECTOR_HEADER_BYTES + (1 << 22) * 12).next_multiple_of(GROW_ELEMENTS * 12);
const USAGE_SCORES: &[u8] =
    b"/data/system_ce/0/appsearch/icing/document_dir/usage_store/usage-scores";
// UsageScores contains six 32-bit fields per DocumentId.
const USAGE_SCORES_MAX: u64 =
    (VECTOR_HEADER_BYTES + (1 << 22) * 24).next_multiple_of(GROW_ELEMENTS * 24);
const DOCUMENT_LOG: &[u8] = b"/data/system_ce/0/appsearch/icing/document_dir/document_log_v1";
// PortableFileBackedProtoLog reserves 256 bytes for its header.
const DOCUMENT_LOG_HEADER: u64 = 256;
// DocumentStore uses a 384 KiB budget per DynamicTrieKeyMapper.
// Nodes, nexts and suffixes each reserve one third before growing.
const ARRAY_BYTES: u64 = crate::core::contracts::bytes::kibibytes(128);
const PAGE: u64 = crate::subsystems::linux::PAGE_SIZE as u64;

// LiteIndexOptions of Icing r1 and the reference's default
// IcingOptionsConfig.DEFAULT_INDEX_MERGE_SIZE. TermIdHitPair is nine bytes.
const LITE_MERGE_BYTES: u64 = crate::core::contracts::bytes::mebibytes(1);
const LITE_HIT_CAPACITY: u64 = 2 * (LITE_MERGE_BYTES / 9 + (u16::MAX as u64 / 5) * 10);
const HIT_BUFFER: &[u8] = b"/data/system_ce/0/appsearch/icing/index_dir/idx/lite.hb";
const HIT_HEADER_BYTES: u64 = 24;
const HIT_BYTES: u64 = 9 * LITE_HIT_CAPACITY;
const HIT_MAX_FILE: u64 = (PAGE + HIT_BYTES).next_multiple_of(GROW_ELEMENTS * 9);
const LITE_NODE_BYTES: u64 = 2 * LITE_HIT_CAPACITY * 4;
const LITE_SUFFIX_BYTES: u64 = (crate::core::contracts::bytes::mebibytes(1) * LITE_HIT_CAPACITY)
    / (crate::core::contracts::bytes::kibibytes(100));
const GROW_ELEMENTS: u64 = 1 << 14; // IcingArrayStorage::kGrowElts
// MainIndex::Init uses the default r1 IcingDynamicTrie::Options with
// kExplicitFlush. The arrays are private, while the header is shared.
const MAIN_NODE_BYTES: u64 = (1 << 20) * 4;
const MAIN_SUFFIX_BYTES: u64 = 5 << 20;

const BITMAP_BLOCK: u64 = 4096; // IcingFlashBitmap::kGrowSize

fn header_size(path: &[u8]) -> Option<u64> {
    match path {
        HEADER | JOIN_HEADER => Some(HEADER_BYTES),
        INTEGER_HEADER => Some(INTEGER_HEADER_BYTES),
        EMBEDDING_HEADER => Some(EMBEDDING_HEADER_BYTES),
        _ => None,
    }
}

fn vector_limit(path: &[u8]) -> Option<u64> {
    if path == DOCUMENT_ID_MAPPER {
        return Some(DOCUMENT_ID_MAPPER_MAX);
    }
    if path == CORPUS_SCORE_CACHE {
        return Some(CORPUS_SCORE_CACHE_MAX);
    }
    if path == DOCUMENT_SCORE_CACHE {
        return Some(DOCUMENT_SCORE_CACHE_MAX);
    }
    if path == DOCUMENT_FILTER_CACHE {
        return Some(DOCUMENT_FILTER_CACHE_MAX);
    }
    if path == USAGE_SCORES {
        return Some(USAGE_SCORES_MAX);
    }
    let bytes_per_entry = match path.strip_prefix(JOIN_PREFIX)? {
        // PersistentHashMap::Options uses load factor 100 for the V2
        // qualified ID mapper, with four-byte buckets and eight-byte entries.
        b"b" => 4,
        b"e" => 8,
        b"k" => 10,
        _ => return None,
    };
    Some(VECTOR_HEADER_BYTES + JOIN_MAX_ENTRIES * bytes_per_entry)
}

#[derive(Clone, Copy)]
enum TrieFile {
    Header,
    Array {
        requested: u64,
        max_file: u64,
        shared: bool,
    },
    Deleted {
        max_bytes: u64,
    },
}

impl TrieFile {
    fn array(requested: u64, element_bytes: u64, shared: bool) -> Self {
        Self::Array {
            requested,
            max_file: requested.next_multiple_of(GROW_ELEMENTS * element_bytes),
            shared,
        }
    }

    fn bitmap(bits: u64) -> Self {
        // The four u32 header words precede complete u32 bitmap words.
        Self::Deleted {
            max_bytes: (16 + bits.div_ceil(32) * 4).next_multiple_of(BITMAP_BLOCK),
        }
    }
}

fn trie_file(path: &[u8]) -> Option<TrieFile> {
    let path = path.strip_prefix(b"/data/system_ce/0/appsearch/icing/")?;
    if let Some(suffix) = path.strip_prefix(b"index_dir/idx/lite.lexicon.") {
        return match suffix {
            b"h" => Some(TrieFile::Header),
            b"n" | b"x" => Some(TrieFile::array(LITE_NODE_BYTES, 4, true)),
            b"s" => Some(TrieFile::array(LITE_SUFFIX_BYTES, 1, true)),
            // Value size zero, including the index at the end of a suffix.
            b"deleted" | b"prop.0" | b"prop.2" => Some(TrieFile::bitmap(LITE_SUFFIX_BYTES + 1)),
            _ => None,
        };
    }
    if let Some(suffix) = path.strip_prefix(b"index_dir/idx/main/main-lexicon.") {
        return match suffix {
            b"h" => Some(TrieFile::Header),
            b"n" | b"x" => Some(TrieFile::array(MAIN_NODE_BYTES, 4, false)),
            b"s" => Some(TrieFile::array(MAIN_SUFFIX_BYTES, 1, false)),
            // ValueIndexToPropertyBitmapIndex divides by the terminator
            // plus the four-byte value; include the last possible index.
            b"deleted" => Some(TrieFile::bitmap((MAIN_SUFFIX_BYTES - 4) / 5 + 1)),
            _ => None,
        };
    }
    // SchemaStore builds the same 384 KiB shared trie in schema_dir_temp
    // before swapping it into schema_dir. SchemaTypeId is int16_t in r1.
    let (tail, id_bytes) = [
        (b"document_dir/namespace_mapper/".as_slice(), 2),
        (b"document_dir/corpus_mapper/".as_slice(), 4),
        (b"schema_dir_temp/schema_type_mapper/".as_slice(), 2),
        (b"schema_dir/schema_type_mapper/".as_slice(), 2),
    ]
    .into_iter()
    .find_map(|(prefix, id_bytes)| path.strip_prefix(prefix).map(|tail| (tail, id_bytes)))?;
    match tail.strip_prefix(b"key_mapper_dir/key_mapper.")? {
        b"h" => Some(TrieFile::Header),
        b"n" | b"x" => Some(TrieFile::array(ARRAY_BYTES, 4, true)),
        b"s" => Some(TrieFile::array(ARRAY_BYTES, 1, true)),
        b"deleted" => {
            // One bit per value (terminated suffix plus id), after four u32s.
            let bits = ARRAY_BYTES / (id_bytes + 1);
            Some(TrieFile::bitmap(bits))
        }
        _ => None,
    }
}

use crate::core::contracts::guest_files::SYSTEM_DATA as LABEL;
const EBUSY: i64 = -16;
// An app index may grow to 64 regions (about 260 thousand WAL frames).
const APP_INDEX_BYTES: u64 = 64 * RECOVERY_INDEX_BYTES;

#[derive(Default)]
pub(super) struct Index {
    recovery_granted: bool,
    search_granted: bool,
    inode: (u64, u64),
    lease: Option<Arc<WriterLease>>,
    pins: Vec<((u64, u64), Weak<IndexPin>)>,
}

impl Index {
    fn writer(&mut self, root: &File) -> Outcome<Arc<WriterLease>> {
        let lease = match &self.lease {
            Some(lease) => Arc::clone(lease),
            None => {
                let lease = Arc::new(WriterLease::acquire(root).map_err(|_| EBUSY)?);
                self.lease = Some(Arc::clone(&lease));
                lease
            }
        };
        Ok(lease)
    }

    fn admits(&self, path: &[u8]) -> bool {
        if path == PATH {
            return self.recovery_granted;
        }
        // Only the observed mappers and lexicon files of the unlocked user.
        const PREFIX: &[u8] =
            b"/data/system_ce/0/appsearch/icing/document_dir/uri_mapper/persistent_hash_map.";
        self.search_granted
            && (matches!(path.strip_prefix(PREFIX), Some(b"b" | b"e" | b"k" | b"m"))
                || trie_file(path).is_some()
                || path == HIT_BUFFER
                || path == DOCUMENT_LOG
                || path == INTEGER_HEADER
                || path == JOIN_HEADER
                || path == EMBEDDING_HEADER
                || vector_limit(path).is_some())
    }

    pub(super) fn allow_resize(&self, file: &File, length: u64) -> Outcome<()> {
        if !self.pins.iter().any(|(_, pin)| pin.strong_count() > 0) {
            return Ok(());
        }
        let key = inode(file)?;
        for (pinned, weak) in &self.pins {
            if *pinned != key {
                continue;
            }
            let Some(pin) = weak.upgrade() else {
                continue;
            };
            if let IndexFormat::IcingArray { max_file, .. } = pin.format {
                if length < file.metadata().map_err(host)?.len()
                    || length > max_file
                    || length % PAGE != 0
                {
                    return Err(EBUSY);
                }
            } else if let IndexFormat::IcingBitmap { max_file } = pin.format {
                if length < file.metadata().map_err(host)?.len()
                    || length > max_file
                    || length % BITMAP_BLOCK != 0
                {
                    return Err(EBUSY);
                }
            } else if let IndexFormat::IcingVector { max_file } = pin.format {
                if length < pin.end || length > max_file {
                    return Err(EBUSY);
                }
            } else if matches!(pin.format, IndexFormat::IcingHeader { .. }) {
                if length != pin.end {
                    return Err(EBUSY);
                }
            } else if length < pin.end {
                return Err(EBUSY);
            }
        }
        Ok(())
    }

    fn pin(
        &mut self,
        key: (u64, u64),
        lease: Arc<WriterLease>,
        end: u64,
        format: IndexFormat,
    ) -> Arc<IndexPin> {
        self.pins.retain(|(_, pin)| pin.strong_count() > 0);
        let pin = Arc::new(IndexPin {
            format,
            _lease: lease,
            end,
        });
        self.pins.push((key, Arc::downgrade(&pin)));
        pin
    }
}

impl Volume {
    fn index_lease(&self, path: &[u8], resource: &FileResource) -> Outcome<Arc<IndexPin>> {
        let wal = path == PATH;
        let trie = trie_file(path);
        let entry = self.status(path)?;
        let file = &resource.file;
        let metadata = file.metadata().map_err(host)?;
        let key = (metadata.dev(), metadata.ino());
        let id = Identity::of(file).map_err(host)?;
        if std::env::var_os(crate::core::contracts::activation_trace_key()).is_some() {
            eprintln!(
                "recovery-index: bytes={} links={} mode={:o} owner={} label={} binding={}",
                metadata.len(),
                metadata.nlink(),
                id.mode,
                id.uid == UID && id.gid == UID,
                id.label == LABEL,
                (entry.metadata.dev(), entry.metadata.ino()) == key
                    && resource.observed_inode == Some(key)
            );
        }
        if !metadata.is_file()
            || metadata.nlink() != 1
            || (wal && metadata.len() != RECOVERY_INDEX_BYTES)
            || (!wal && (metadata.len() > MAX_FILE_SIZE || id.mode != 0o600))
            || vector_limit(path).is_some_and(|max| !(VECTOR_HEADER_BYTES..=max).contains(&metadata.len()))
            || match trie {
                Some(TrieFile::Header) => metadata.len() != PAGE,
                Some(TrieFile::Deleted { max_bytes }) =>
                    metadata.len() == 0 || metadata.len() > max_bytes || metadata.len() % BITMAP_BLOCK != 0,
                Some(TrieFile::Array { max_file, .. }) => metadata.len() > max_file || metadata.len() % PAGE != 0,
                None if path == DOCUMENT_LOG => metadata.len() < DOCUMENT_LOG_HEADER,
                None if path == HIT_BUFFER => metadata.len() < PAGE || metadata.len() > HIT_MAX_FILE || metadata.len() % PAGE != 0,
                None if path == INTEGER_HEADER => !matches!(metadata.len(), 0 | INTEGER_HEADER_BYTES),
                None if path == JOIN_HEADER => !matches!(metadata.len(), 0 | HEADER_BYTES),
                None if path == EMBEDDING_HEADER => !matches!(metadata.len(), 0 | EMBEDDING_HEADER_BYTES),
                None => metadata.len() == 0 && header_size(path).is_none(),
            }
            || entry.metadata.dev() != key.0
            || entry.metadata.ino() != key.1
            || resource.observed_inode != Some(key)
            || id.uid != UID
            || id.gid != UID
            // Android creates the sidecar with umask 077, then reopens it
            // with the database group bits. Both principals must be system.
            || !matches!(id.mode, 0o600 | 0o660)
            || metadata.mode() & 0o077 != 0
            || metadata.uid() != self.root.metadata().map_err(host)?.uid()
            || id.label != LABEL
        {
            return Err(EACCES);
        }
        let rights = READ | OPEN | MAP | GETATTR | if path == DOCUMENT_LOG { 0 } else { WRITE };
        self.require(LABEL, FILE, if wal { rights | LOCK } else { rights })?;
        let mut state = self.recovery.borrow_mut();
        if wal {
            if key != state.inode
                && state
                    .pins
                    .iter()
                    .any(|(inode, pin)| *inode == state.inode && pin.strong_count() != 0)
            {
                return Err(EBUSY);
            }
            state.inode = key;
        }
        let lease = state.writer(&self.root)?;
        if path == HIT_BUFFER {
            let mapped = PAGE + HIT_BYTES.next_multiple_of(PAGE);
            return Ok(state.pin(
                key,
                lease,
                mapped,
                IndexFormat::IcingArray {
                    backed: metadata.len().min(mapped),
                    requested: HIT_BYTES,
                    max_file: HIT_MAX_FILE,
                    offset: PAGE,
                    header: Some(HIT_HEADER_BYTES),
                    shared: true,
                },
            ));
        }
        if let Some(TrieFile::Array {
            requested,
            max_file,
            shared,
        }) = trie
        {
            let mapped = requested.next_multiple_of(PAGE);
            return Ok(state.pin(
                key,
                lease,
                mapped,
                IndexFormat::IcingArray {
                    backed: metadata.len().min(mapped),
                    requested,
                    max_file,
                    offset: 0,
                    header: None,
                    shared,
                },
            ));
        }
        if matches!(path, INTEGER_HEADER | JOIN_HEADER | EMBEDDING_HEADER) || metadata.len() == 0 {
            let bytes = header_size(path).ok_or(EACCES)?;
            return Ok(state.pin(
                key,
                lease,
                bytes,
                IndexFormat::IcingHeader {
                    backed: metadata.len() != 0,
                },
            ));
        }
        let format = if wal {
            IndexFormat::Wal
        } else if path == DOCUMENT_LOG {
            IndexFormat::IcingLog
        } else if let Some(TrieFile::Deleted { max_bytes }) = trie {
            IndexFormat::IcingBitmap {
                max_file: max_bytes,
            }
        } else if let Some(max_file) = vector_limit(path) {
            IndexFormat::IcingVector { max_file }
        } else {
            IndexFormat::Icing
        };
        Ok(state.pin(key, lease, metadata.len(), format))
    }

    // One host-only file in CE, excluded from listings and without an
    // Android identity. Both CE and DE use the same lock namespace. A byte
    // collision only denies concurrency. Each new lease needs a fresh open.
    fn app_writer(&self, key: (u64, u64)) -> Outcome<Arc<WriterLease>> {
        for (pinned, weak) in &self.recovery.borrow().pins {
            if *pinned == key
                && let Some(pin) = weak.upgrade()
            {
                return Ok(Arc::clone(&pin._lease));
            }
        }
        let name = b".aether-wal-locks==deleted==";
        let root = self.locks.as_ref().unwrap_or(&self.root);
        let open = |create| private_files::open(root, name, true, true, create);
        let file = match open(false) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => match open(true) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => open(false),
                result => result,
            },
            result => result,
        }
        .map_err(host)?;
        let meta = file.metadata().map_err(host)?;
        if !meta.is_file()
            || meta.nlink() != 1
            || meta.mode() & 0o077 != 0
            || meta.uid() != root.metadata().map_err(host)?.uid()
            || crate::android::inode::has_guest_metadata(&file).map_err(host)?
        {
            return Err(EACCES);
        }
        WriterLease::inode(file, key.1).map(Arc::new).map_err(|e| {
            if e.kind() == io::ErrorKind::WouldBlock {
                EBUSY
            } else {
                host(e)
            }
        })
    }

    /// Hold through set_len, even if an open descriptor has since been renamed.
    pub(super) fn resize_guard(&self, file: &File) -> Outcome<Option<Arc<WriterLease>>> {
        if self.scope.is_none() {
            return Ok(None);
        }
        let meta = file.metadata().map_err(host)?;
        self.app_writer((meta.dev(), meta.ino())).map(Some)
    }

    /// An app's own WAL index, under its private directories only.
    fn app_index(
        &self,
        path: &[u8],
        resource: &FileResource,
        trace: bool,
    ) -> Outcome<Arc<IndexPin>> {
        let reject = |stage: &str, errno| {
            if trace {
                eprintln!("app-wal: rejected stage={stage} errno={errno}");
            }
            errno
        };
        let scope = self.scope.as_ref().ok_or(EACCES)?;
        let name = path.rsplit(|b| *b == b'/').next().unwrap_or_default();
        if self.apk_reader
            || name.len() <= 4
            || !name.ends_with(b"-shm")
            || !scope
                .iter()
                .any(|(prefix, _)| scoped(path, prefix).is_some())
        {
            return Err(reject("scope", EACCES));
        }
        // Serialize against other tables before reading the backing length.
        let observed = resource
            .observed_inode
            .ok_or_else(|| reject("identity", EACCES))?;
        let lease = self.app_writer(observed).map_err(|e| reject("writer", e))?;
        let entry = self.status(path).map_err(|e| reject("lookup", e))?;
        let file = &resource.file;
        let metadata = file.metadata().map_err(|e| reject("metadata", host(e)))?;
        let key = (metadata.dev(), metadata.ino());
        let id = Identity::of(file).map_err(|e| reject("metadata", host(e)))?;
        let uid = self.credentials.uid;
        let end = metadata.len() / RECOVERY_INDEX_BYTES * RECOVERY_INDEX_BYTES;
        if end == 0 || metadata.len() > APP_INDEX_BYTES {
            return Err(reject("size", EACCES));
        }
        if !metadata.is_file()
            || metadata.nlink() != 1
            || (entry.metadata.dev(), entry.metadata.ino()) != key
            || resource.observed_inode != Some(key)
            || (id.uid, id.gid) != (uid, uid)
            || !matches!(id.mode, 0o600 | 0o660)
            || metadata.mode() & 0o077 != 0
            || metadata.uid()
                != self
                    .root
                    .metadata()
                    .map_err(|e| reject("metadata", host(e)))?
                    .uid()
            || id.label != format!("u:object_r:app_data_file:{}", self.credentials.level)
        {
            return Err(reject("identity", EACCES));
        }
        self.require(&id.label, FILE, READ | WRITE | OPEN | MAP | GETATTR | LOCK)
            .map_err(|e| reject("policy", e))?;
        let mut state = self.recovery.borrow_mut();
        if trace {
            eprintln!("app-wal: admitted bytes={end}");
        }
        Ok(state.pin(key, lease, end, IndexFormat::Wal))
    }
}

impl Descriptors {
    #[cfg(feature = "recovery-fault")]
    pub(super) fn interrupt_recovery_frame(&self, fd: i32, offset: Option<u64>) {
        let Some(at) = offset else { return };
        if self.opened[&fd].name != b"/data/system/recoverablekeystore.db-wal"
            || !self
                .volume
                .as_ref()
                .is_some_and(|v| v.recovery.borrow().recovery_granted)
            || std::env::var_os("AETHER_TEST_RECOVERY_FAULT").as_deref()
                != Some(std::ffi::OsStr::new("1"))
        {
            return;
        }
        eprintln!("recovery-index: interrupt after frame header offset={at}");
        // SAFETY: Darwin _exit takes only an integer, terminates every thread in
        // this disposable worker and deliberately skips SQLite and Rust cleanup.
        unsafe { libc::_exit(43) }
    }

    pub(in crate::subsystems::linux) fn grant_recovery_index(&mut self) -> io::Result<()> {
        let volume = self.volume.as_mut().ok_or(io::ErrorKind::NotFound)?;
        if volume.apk_reader || volume.scope.is_some() || volume.recovery.get_mut().lease.is_some()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        // Only grant_volume can install a non-artd volume outside unit tests.
        // No second writer generation, even if the first FD table is gone.
        volume.recovery.get_mut().lease = Some(Arc::new(WriterLease::acquire(&volume.root)?));
        volume.recovery.get_mut().recovery_granted = true;
        Ok(())
    }

    pub(in crate::subsystems::linux) fn grant_search_index(&mut self) -> io::Result<()> {
        let volume = self.volume.as_mut().ok_or(io::ErrorKind::NotFound)?;
        if volume.apk_reader || volume.scope.is_some() || volume.recovery.get_mut().search_granted {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        volume.recovery.get_mut().search_granted = true;
        Ok(())
    }

    pub(in crate::subsystems::linux::descriptors) fn recovery_mapping(
        &self,
        number: i32,
    ) -> Option<MappingSource> {
        let descriptor = self.opened.get(&number)?;
        if descriptor.name == PATH
            && std::env::var_os(crate::core::contracts::activation_trace_key()).is_some()
        {
            eprintln!(
                "recovery-index: descriptor flags={:x} granted={}",
                descriptor.status_flags,
                self.volume
                    .as_ref()
                    .is_some_and(|v| v.recovery.borrow().recovery_granted)
            );
        }
        let trace = descriptor.name.ends_with(b"-shm")
            && std::env::var_os("AETHER_TEST_WAL_TRACE").is_some();
        let read_only = descriptor.name == DOCUMENT_LOG;
        let access = if read_only { 0 } else { 2 };
        if descriptor.status_flags & (3 | O_APPEND | O_PATH) != access {
            if trace {
                eprintln!(
                    "app-wal: rejected stage=flags flags={:#x}",
                    descriptor.status_flags
                );
            }
            return None;
        }
        let volume = self.volume.as_ref()?;
        let app = volume.scope.is_some();
        if !app && !volume.recovery.borrow().admits(&descriptor.name) {
            return None;
        }
        let resource = self.volume_file(number, !read_only)?.ok()?;
        let pin = if app {
            volume.app_index(&descriptor.name, resource, trace)
        } else {
            volume.index_lease(&descriptor.name, resource)
        }
        .inspect_err(|errno| {
            if std::env::var_os(crate::core::contracts::activation_trace_key()).is_some() {
                eprintln!("recovery-index: rejected errno={errno}");
            }
        })
        .ok()?;
        Some(MappingSource::RecoveryIndex {
            key: resource.observed_inode?,
            file: Arc::clone(&resource.file),
            pin,
            name: Arc::from(descriptor.name.as_slice()),
        })
    }

    // Called under SPACE then FILES only after a successful ftruncate.
    pub(in crate::subsystems::linux) fn resized_search_array(&self, fd: i32) -> Option<(u64, u64)> {
        let name = &self.opened.get(&fd)?.name;
        if (name != HIT_BUFFER && !matches!(trie_file(name), Some(TrieFile::Array { .. })))
            || !self.volume.as_ref()?.recovery.borrow().search_granted
        {
            return None;
        }
        self.volume_file(fd, true)?.ok()?.observed_inode
    }

    // Called under SPACE then FILES after a successful guest write. Avoid a
    // metadata lookup or a VMA walk on unrelated file traffic.
    pub(in crate::subsystems::linux) fn written_search_header(
        &self,
        fd: i32,
    ) -> Option<(u64, u64)> {
        let name = &self.opened.get(&fd)?.name;
        let size = header_size(name)?;
        if !self.volume.as_ref()?.recovery.borrow().search_granted {
            return None;
        }
        let resource = self.volume_file(fd, true)?.ok()?;
        let meta = resource.file.metadata().ok()?;
        let key = (meta.dev(), meta.ino());
        let complete = if name == HEADER {
            meta.len() >= size
        } else {
            meta.len() == size
        };
        (complete && resource.observed_inode == Some(key)).then_some(key)
    }

    pub(in crate::subsystems::linux::descriptors) fn release_recovery_locks(
        &self,
        descriptor: &Descriptor,
    ) {
        if descriptor.name != PATH || descriptor.status_flags & O_PATH != 0 {
            return;
        }
        let Content::File(resource) = &descriptor.content else {
            return;
        };
        if !resource.in_volume()
            || !self
                .volume
                .as_ref()
                .is_some_and(|v| v.recovery.borrow().recovery_granted)
        {
            return;
        }
        // F_SETLK locks belong to the process, so closing *any* guest
        // descriptor for the inode must release them, even when mapped.
        let _ = RecordLock {
            kind: LockKind::None,
            whence: 0,
            start: 0,
            length: 0,
            pid: 0,
        }
        .set(&resource.file);
    }
}
