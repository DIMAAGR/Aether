//! Linux iovec on the supported little-endian 64-bit guest. Each consumer
//! validates its own count and snapshots count * IOVEC_SIZE bytes under
//! SPACE. Parsing that snapshot conveys no access to the described memory.

use crate::shared::codecs::binary::little_endian::u64_at;

pub(crate) const IOVEC_SIZE: usize = 16;
pub(crate) const MAX_IOVECS: usize = 1024;

/// Preserve order and empty segments. Streams that omit zero-length spans
/// and packet paths that validate each destination decide that locally.
pub(crate) fn entries(bytes: &[u8]) -> impl ExactSizeIterator<Item = (usize, usize)> + '_ {
    debug_assert_eq!(bytes.len() % IOVEC_SIZE, 0);
    bytes.chunks_exact(IOVEC_SIZE).map(|row| {
        let base = u64_at(row, 0);
        let len = u64_at(row, 8);
        (base as usize, len as usize)
    })
}
