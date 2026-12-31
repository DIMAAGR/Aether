//! Selection of diagnostic labels, independent of service authorization.

/// Only platform AIDL descriptors may be named in counts and selected captures.
pub(super) fn platform_interface(name: &str) -> bool {
    (name.starts_with("android.") || name.starts_with("com.android."))
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'$'))
}
