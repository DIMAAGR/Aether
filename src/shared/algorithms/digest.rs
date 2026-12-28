//! Resumos criptográficos em representação hexadecimal.

use sha2::{Digest, Sha256};

/// SHA-256 de `bytes` em hexadecimal minúsculo.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    digest_hex(&Sha256::digest(bytes))
}

/// Streaming SHA-256 of a reader using a single 64 KiB buffer, enforcing `limit`.
/// PackageInstaller checks staged bytes even without a credentials backend.
pub(crate) fn sha256_stream_hex(
    mut source: impl std::io::Read,
    limit: u64,
) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    let mut count = 0u64;
    let mut buffer = [0u8; 65536];
    loop {
        let remaining = limit.saturating_sub(count);
        let size = remaining.saturating_add(1).min(buffer.len() as u64) as usize;
        match source.read(&mut buffer[..size]) {
            Ok(0) => return Ok(digest_hex(&hash.finalize())),
            Ok(n) if n as u64 > remaining => {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            Ok(n) => {
                hash.update(&buffer[..n]);
                count += n as u64;
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

pub(crate) fn digest_hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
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
    mut source: impl std::io::Read,
    sizes: std::ops::RangeInclusive<u64>,
    expected: &[&str],
) -> std::io::Result<bool> {
    let mut hash = Sha256::new();
    let mut count = 0u64;
    let limit = *sizes.end();
    let mut buffer = [0u8; 65536];
    loop {
        let remaining = limit - count;
        let size = remaining.saturating_add(1).min(buffer.len() as u64) as usize;
        match source.read(&mut buffer[..size]) {
            Ok(0) => {
                return Ok(sizes.contains(&count)
                    && expected.contains(&digest_hex(&hash.finalize()).as_str()));
            }
            Ok(n) if n as u64 > remaining => return Ok(false),
            Ok(n) => {
                hash.update(&buffer[..n]);
                count += n as u64;
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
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
