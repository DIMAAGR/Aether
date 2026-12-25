//! Somas de verificação usadas por formatos de arquivo.

const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

/// Incremental CRC-32 IEEE 802.3 hasher for streaming ZIP verification.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crc32(u32);

impl Crc32 {
    pub(crate) const fn new() -> Self {
        Self(!0u32)
    }
    pub(crate) fn update(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |crc, &b| {
            CRC32_TABLE[((crc ^ b as u32) & 0xff) as usize] ^ (crc >> 8)
        });
    }
    pub(crate) const fn finish(self) -> u32 {
        !self.0
    }
}

/// CRC-32 IEEE 802.3 (polinômio refletido `0xEDB88320`), usado pelo ZIP.
pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    let mut h = Crc32::new();
    h.update(bytes);
    h.finish()
}

/// Incremental Adler-32 hasher for streaming DEX header verification.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Adler32 {
    a: u32,
    b: u32,
    pending: usize,
}

impl Adler32 {
    const MOD: u32 = 65_521;
    const NMAX: usize = 5552;

    pub(crate) const fn new() -> Self {
        Self {
            a: 1,
            b: 0,
            pending: 0,
        }
    }
    pub(crate) fn update(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let take = (Self::NMAX - self.pending).min(bytes.len());
            for &byte in &bytes[..take] {
                self.a += byte as u32;
                self.b += self.a;
            }
            self.pending += take;
            if self.pending == Self::NMAX {
                self.a %= Self::MOD;
                self.b %= Self::MOD;
                self.pending = 0;
            }
            bytes = &bytes[take..];
        }
    }
    pub(crate) const fn finish(self) -> u32 {
        let a = self.a % Self::MOD;
        let b = self.b % Self::MOD;
        (b << 16) | a
    }
}

/// Adler-32, usado no cabeçalho DEX.
#[cfg(test)]
pub(crate) fn adler32(bytes: &[u8]) -> u32 {
    let mut h = Adler32::new();
    h.update(bytes);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_check_value() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let mut h = Crc32::new();
        h.update(b"1234");
        h.update(b"56789");
        assert_eq!(h.finish(), 0xCBF4_3926);
    }

    #[test]
    fn adler32_matches_reference_values() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        let big = vec![0xff; 100_000];
        assert_eq!(adler32(&big), 0x149a_302c);
        for chunk in [1usize, 7, 5551, 5552, 5553, 8192] {
            let mut h = Adler32::new();
            for part in big.chunks(chunk) {
                h.update(part);
            }
            assert_eq!(h.finish(), 0x149a_302c, "chunk={chunk}");
        }
    }
}
