//! The QuickCore activity authority (AET-169 G9): process attachment and
//! the activity lifecycle an admitted app goes through, as r1
//! `ActivityManagerService` and `ActivityTaskManagerService` drive it.
//!
//! This first part holds the r1 parcel codecs the authority writes to the
//! app: `bindApplication`, `scheduleTransaction` and what they carry.
#![cfg_attr(
    not(any(test, feature = "keystore")),
    expect(
        dead_code,
        reason = "composed by the QuickCore regime (AET-169 G12); remove when it lands"
    )
)]
pub(crate) mod authority;
pub(crate) mod bind;
pub(crate) mod configuration;
pub(crate) mod intent;
pub(crate) mod transaction;

#[cfg(test)]
pub(crate) mod tests {
    pub(crate) const CAPTURES: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/quickcore/r1-counter-captures-g9.txt"
    ));

    pub(crate) fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
        line.split(' ')
            .find_map(|part| part.strip_prefix(key)?.strip_prefix('='))
    }

    pub(crate) fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    /// The captured requests to `descriptor` with `code`: bytes and the
    /// offsets of their objects.
    pub(crate) fn captured(descriptor: &str, code: u32) -> Vec<(Vec<u8>, Vec<u64>)> {
        let code = code.to_string();
        CAPTURES
            .lines()
            .filter(|line| {
                field(line, "dir") == Some("request")
                    && field(line, "interface") == Some(descriptor)
                    && field(line, "code") == Some(code.as_str())
            })
            .map(|line| {
                let objects = match field(line, "objects").unwrap() {
                    "-" => Vec::new(),
                    list => list.split(',').map(|o| o.parse().unwrap()).collect(),
                };
                (hex(field(line, "hex").unwrap()), objects)
            })
            .collect()
    }

    /// Without what belongs to one run: the caller's strict mode policy and
    /// work source, and each object's type, flags, pointer or handle and
    /// cookie. A binder's stability word stays compared.
    pub(crate) fn masked(bytes: &[u8], objects: &[u64]) -> Vec<u8> {
        let mut bytes = bytes.to_vec();
        bytes[..8].fill(0);
        for &offset in objects {
            let offset = offset as usize;
            bytes[offset..offset + 24].fill(0);
        }
        bytes
    }
}
