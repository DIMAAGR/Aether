//! Resumos criptográficos em representação hexadecimal.

use sha2::{Digest, Sha256};

/// SHA-256 de `bytes` em hexadecimal minúsculo.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    digest_hex(&Sha256::digest(bytes))
}

/// Use text only at boundaries that store or transport a hex digest.
pub(crate) fn sha256_stream_hex(source: impl std::io::Read, limit: u64) -> std::io::Result<String> {
    sha256_stream(source, limit).map(|raw| digest_hex(&raw))
}

/// Neighbour APKs already carry a binary digest. Compare those bytes
/// directly after checking that the opened file still has the same version.
pub(crate) fn sha256_stream(source: impl std::io::Read, limit: u64) -> std::io::Result<[u8; 32]> {
    bounded_digest(source, 0..=limit)?.ok_or_else(|| std::io::ErrorKind::InvalidData.into())
}

/// Decodifica exatamente 32 bytes sem aceitar sinais ou prefixos numéricos.
#[cfg(any(test, feature = "keystore"))]
pub(crate) fn parse_digest_hex(text: &str) -> std::io::Result<[u8; 32]> {
    use std::io::ErrorKind::InvalidData;
    let mut bytes = [0; 32];
    if text.len() != bytes.len() * 2 {
        return Err(InvalidData.into());
    }
    let digit = |byte: u8| char::from(byte).to_digit(16).ok_or(InvalidData);
    for (slot, pair) in bytes.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        *slot = ((digit(pair[0])? << 4) | digit(pair[1])?) as u8;
    }
    Ok(bytes)
}

pub(crate) fn digest_hex(digest: &[u8]) -> String {
    let mut bytes = Vec::with_capacity(2 * digest.len());
    append_hex(&mut bytes, digest);
    String::from_utf8(bytes).expect("hexadecimal digits are ASCII")
}

/// Append directly to a caller-owned prefix. Darwin uses this for random
/// backing names, where the directory can contain arbitrary Unix bytes.
pub(crate) fn append_hex(output: &mut Vec<u8>, bytes: &[u8]) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    for &byte in bytes {
        output.push(DIGITS[usize::from(byte >> 4)]);
        output.push(DIGITS[usize::from(byte & 15)]);
    }
}

/// Read through EOF, or one byte beyond the accepted range. Never trust a
/// prior metadata length as a substitute for verifying the complete stream.
#[cfg(feature = "keystore")]
pub(crate) fn sha256_matches(
    source: impl std::io::Read,
    sizes: std::ops::RangeInclusive<u64>,
    expected: &str,
) -> std::io::Result<bool> {
    sha256_matches_any(source, sizes, &[expected])
}

pub(crate) fn sha256_matches_any(
    source: impl std::io::Read,
    sizes: std::ops::RangeInclusive<u64>,
    expected: &[&str],
) -> std::io::Result<bool> {
    Ok(bounded_digest(source, sizes)?
        .is_some_and(|digest| expected.contains(&digest_hex(&digest).as_str())))
}

/// One bounded stream reader for both policies. None means the observed
/// length was outside the requested range. Reader errors stay errors even
/// when their ErrorKind is InvalidData. Probe one extra byte to detect
/// growth after an earlier metadata check, including at a buffer boundary.
fn bounded_digest(
    mut source: impl std::io::Read,
    sizes: std::ops::RangeInclusive<u64>,
) -> std::io::Result<Option<[u8; 32]>> {
    let mut hash = Sha256::new();
    let mut count = 0u64;
    let limit = *sizes.end();
    let mut buffer = [0u8; 65536];
    loop {
        let remaining = limit - count;
        let size = remaining.saturating_add(1).min(buffer.len() as u64) as usize;
        match source.read(&mut buffer[..size]) {
            Ok(0) => return Ok(sizes.contains(&count).then(|| hash.finalize().into())),
            Ok(n) if n as u64 > remaining => return Ok(None),
            Ok(n) => {
                hash.update(&buffer[..n]);
                count += n as u64;
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Check the exact byte length and lowercase hexadecimal spelling.
pub(crate) fn hex_text(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Check the canonical text representation of a SHA-256 digest.
pub(crate) fn hex(value: &str) -> bool {
    hex_text(value, 64)
}

#[cfg(all(test, feature = "keystore"))]
mod tests {
    use super::*;
    use std::io::{self, ErrorKind, Read};

    #[test]
    fn checks_length_and_last_byte() {
        for n in [0usize, 1, 65535, 65536, 65537, 131072] {
            let mut data = vec![7; n];
            let digest = sha256_hex(&data);
            let len = n as u64;
            assert!(sha256_matches(&data[..], 0..=len, &digest).unwrap());
            assert!(!sha256_matches(&data[..], len + 1..=len + 1, &digest).unwrap());
            data.extend([7, 7]);
            let mut input = &data[..];
            assert!(!sha256_matches(&mut input, 0..=len, &digest).unwrap());
            assert_eq!(input.len(), 1);
            if n > 0 {
                data[n - 1] ^= 1;
                assert!(!sha256_matches(&data[..n], len..=len, &digest).unwrap());
            }
        }
    }
    #[test]
    fn short_reads_and_errors() {
        struct Input(u8, bool);
        impl Read for Input {
            fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
                self.0 += 1;
                match self.0 {
                    1 => Err(ErrorKind::Interrupted.into()),
                    2 | 3 => {
                        out[0] = self.0;
                        Ok(1)
                    }
                    _ if self.1 => Err(ErrorKind::BrokenPipe.into()),
                    _ => Ok(0),
                }
            }
        }
        let expected = sha256_hex(&[2, 3]);
        assert!(sha256_matches(Input(0, false), 2..=2, &expected).unwrap());
        assert_eq!(
            sha256_matches(Input(0, true), 2..=2, &expected)
                .unwrap_err()
                .kind(),
            ErrorKind::BrokenPipe
        );
    }
}

#[cfg(test)]
mod reconstrucao_stream {
    use super::*;

    #[test]
    fn exact_hex_digest_round_trip() {
        let bytes = std::array::from_fn::<_, 32, _>(|i| (i * 7) as u8);
        assert_eq!(parse_digest_hex(&digest_hex(&bytes)).unwrap(), bytes);
        assert_eq!(parse_digest_hex(&"Af".repeat(32)).unwrap(), [0xaf; 32]);
        for bad in [
            "0".repeat(63),
            "0".repeat(65),
            "+1".repeat(32),
            "é".repeat(32),
            "0g".repeat(32),
        ] {
            assert_eq!(
                parse_digest_hex(&bad).unwrap_err().kind(),
                std::io::ErrorKind::InvalidData
            );
        }
    }
    use std::io::{self, ErrorKind, Read};

    #[test]
    fn raw_stream_and_text_keep_distinct_limit_and_io_errors() {
        let input = [0xa3; 65_537];
        for n in [0, 1, 65_535, 65_536, 65_537] {
            let slice = &input[..n];
            let raw = sha256_stream(slice, n as u64).unwrap();
            let expected = sha256_hex(slice);
            assert_eq!(digest_hex(&raw), expected);
            assert_eq!(sha256_stream_hex(slice, u64::MAX).unwrap(), expected);
            let limit = n as u64;
            assert!(sha256_matches_any(slice, limit..=limit, &["", &expected]).unwrap());
            assert!(!sha256_matches_any(slice, limit + 1..=u64::MAX, &[&expected]).unwrap());
        }

        let mut long = &input[..];
        let error = sha256_stream(&mut long, 7).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert_eq!(long.len(), input.len() - 8);
        assert!(!sha256_matches_any(&input[..], 0..=7, &[""]).unwrap());

        // A rejected length is a mismatch. An InvalidData error originating
        // in the reader itself must still propagate to the caller.
        struct Failing(bool);
        impl Read for Failing {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                if std::mem::take(&mut self.0) {
                    Err(ErrorKind::Interrupted.into())
                } else {
                    Err(ErrorKind::InvalidData.into())
                }
            }
        }
        let error = sha256_matches_any(Failing(true), 0..=99, &[""]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
    }
}
