//! The one rule for names inside an archive, whatever its format.

/// Why `path` could leave the folder it is meant for, or `None` when it
/// cannot. A directory may end with one `/`.
pub(crate) fn unsafe_reason(path: &str) -> Option<&'static str> {
    if path.is_empty() {
        return Some("vazio");
    }
    if path.contains('\0') || path.contains('\\') {
        return Some("contém NUL ou `\\`");
    }
    if path.starts_with('/') {
        return Some("é absoluto");
    }
    for component in path.strip_suffix('/').unwrap_or(path).split('/') {
        match component {
            "" => return Some("tem componente vazio"),
            "." | ".." => return Some("contém `.` ou `..`"),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::unsafe_reason;

    #[test]
    fn only_plain_relative_paths_pass() {
        for good in ["a", "a/b.apk", "dir/", "a/..b", "é/ü"] {
            assert_eq!(unsafe_reason(good), None, "{good}");
        }
        for bad in [
            "", "/", "/a", "a//b", "a/../b", "..", "./a", "a/.", "a\\b", "a\0b", "a//",
        ] {
            assert!(unsafe_reason(bad).is_some(), "{bad:?}");
        }
    }
}
