//! Canonical identity text for policy, admission and installation receipts.
//! This checks representation only. Authentication stays with each caller.

/// Lowercase digits only, so that equal bytes always have equal text.
pub(crate) fn hex_text(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The text of a SHA-256: an APK, a certificate or a set of APKs.
pub(crate) fn hex(value: &str) -> bool {
    hex_text(value, 64)
}
