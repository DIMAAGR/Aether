//! Exact byte search on complete records. Prepare the Horspool shifts only
//! once per wait, including for logs with non-UTF-8 Java text.
pub(super) struct Marker<'a> {
    bytes: &'a [u8],
    shift: [usize; 256],
}

impl<'a> Marker<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> Self {
        let mut shift = [bytes.len(); 256];
        if let Some((_, prefix)) = bytes.split_last() {
            for (i, &byte) in prefix.iter().enumerate() {
                shift[usize::from(byte)] = prefix.len() - i;
            }
        }
        Self { bytes, shift }
    }

    pub(super) fn found(&self, mut line: &[u8]) -> bool {
        let len = self.bytes.len();
        if len < 4 {
            return len != 0 && line.windows(len).any(|part| part == self.bytes);
        }
        while line.len() >= len {
            let last = line[len - 1];
            if last == self.bytes[len - 1] && &line[..len] == self.bytes {
                return true;
            }
            // Align the window's last byte with its rightmost occurrence
            // before the end of the marker. Every shift is in 1..=len.
            line = &line[self.shift[usize::from(last)]..];
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_windows_match_reference() {
        for n in 1..=7 {
            for mask in 0..1u16 << n {
                let bytes: Vec<_> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                let marker = Marker::new(&bytes);
                for input in 0..1024u16 {
                    let line: [u8; 10] = std::array::from_fn(|i| ((input >> i) & 1) as u8);
                    assert_eq!(
                        marker.found(&line),
                        line.windows(n).any(|part| part == bytes)
                    );
                }
            }
        }
    }

    #[test]
    fn exact_even_for_opaque_bytes() {
        for bytes in [
            b"aaab".as_slice(),
            b"\xff",
            b"\0",
            b"\xc3\xa9",
            b"\xa9",
            b"\xef\xbf\xbd",
        ] {
            for line in [
                b"".as_slice(),
                b"aaaaab",
                b"\0\xffaaab",
                b"\xc3\xa9",
                b"\xff\xc3",
                b"\xef\xbf\xbd",
            ] {
                assert_eq!(
                    Marker::new(bytes).found(line),
                    line.windows(bytes.len()).any(|s| s == bytes)
                );
            }
        }
    }
}
