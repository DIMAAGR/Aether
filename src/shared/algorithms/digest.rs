//! Resumos criptográficos em representação hexadecimal.

use sha2::{Digest, Sha256};

/// SHA-256 de `bytes` em hexadecimal minúsculo.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    digest_hex(&Sha256::digest(bytes))
}

pub(crate) fn digest_hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}
