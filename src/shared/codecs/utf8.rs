/// Reuse a valid buffer on the Rust 1.85 baseline.
pub(crate) fn decode_lossy(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding_matches_the_standard_replacement_policy() {
        for bytes in [
            b"".as_slice(),
            "ação".as_bytes(),
            b"a\xffb\xe2\x82",
            b"\xc0\x80",
        ] {
            assert_eq!(decode_lossy(bytes.to_vec()), String::from_utf8_lossy(bytes));
        }
    }
}
