//! Resumos criptográficos em representação hexadecimal.

use sha2::{Digest, Sha256};

/// SHA-256 de `bytes` em hexadecimal minúsculo.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
