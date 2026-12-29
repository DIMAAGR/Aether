//! Linux iovec on the supported little-endian 64-bit guest. Each consumer
//! validates its own count and snapshots count * IOVEC_SIZE bytes under
//! SPACE. Parsing that snapshot conveys no access to the described memory.

pub(crate) const IOVEC_SIZE: usize = 16;
pub(crate) const MAX_IOVECS: usize = 1024;

/// Preserve order and empty segments. Streams that omit zero-length spans
/// and packet paths that validate each destination decide that locally.
pub(crate) fn entries(bytes: &[u8]) -> impl ExactSizeIterator<Item = (usize, usize)> + '_ {
    debug_assert_eq!(bytes.len() % IOVEC_SIZE, 0);
    bytes.chunks_exact(IOVEC_SIZE).map(|row| {
        let base = u64::from_le_bytes(row[..8].try_into().expect("iov_base"));
        let len = u64::from_le_bytes(row[8..].try_into().expect("iov_len"));
        (base as usize, len as usize)
    })
}
