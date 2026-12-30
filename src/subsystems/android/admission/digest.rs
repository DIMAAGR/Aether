//! The caller supplies split order. Keep it when computing package identity.
use super::Split;

impl Split {
    /// The name that the installer of Android gives the file.
    pub fn file(&self) -> String {
        split_file(&self.name)
    }
}

pub(crate) fn split_file(name: &str) -> String {
    format!("split_{name}.apk")
}

/// One digest for the APKs that go together. An app of one APK keeps its own.
pub(crate) fn set_digest<'a>(
    base: &str,
    splits: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> String {
    let mut list = String::new();
    for (name, digest) in splits {
        list.push_str(&format!("{digest} {name}\n"));
    }
    if list.is_empty() {
        return base.to_owned();
    }
    crate::shared::algorithms::digest::sha256_hex(format!("{base}\n{list}").as_bytes())
}

/// `FrameworkParsingPackageUtils.validateName` as r1 asks for a split, with
/// room for the rest of the file name.
pub(crate) fn split_name(name: &str) -> bool {
    name.len() <= 200
        && name.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphabetic())
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

/// `ComponentName.flattenToShortString`: a class inside the package keeps
/// only its leading dot, as the installer clients print it.
pub fn short_component(package: &str, class: &str) -> String {
    match class.strip_prefix(package) {
        Some(rest) if rest.len() > 1 && rest.starts_with('.') => format!("{package}/{rest}"),
        _ => format!("{package}/{class}"),
    }
}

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

/// Used for launch identities and once per stored permission. Reject long
/// input before splitting and check segments without collecting them. Both
/// callers accept letters and underscores, but only class tails allow '$'.
fn java_name(value: &str, segment: fn(u8) -> bool) -> bool {
    value.len() <= 255
        && value.contains('.')
        && value.split('.').all(|part| {
            let mut bytes = part.bytes();
            bytes
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                && bytes.all(segment)
        })
}

pub(crate) fn package_name(value: &str) -> bool {
    java_name(value, |b| b.is_ascii_alphanumeric() || b == b'_')
}

pub(crate) fn class_name(value: &str) -> bool {
    java_name(value, |b| {
        b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
    })
}

pub(super) fn file_name(value: &str) -> bool {
    value.len() <= 128
        && value.strip_suffix(".apk").is_some_and(|stem| {
            stem.bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphanumeric())
                && stem.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
                })
        })
}
