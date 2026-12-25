//! Cabeçalho de arquivos DEX.
//! [Formato DEX](https://source.android.com/docs/core/runtime/dex-format#header-item)

use crate::shared::algorithms::checksum::Adler32;
#[cfg(test)]
use crate::shared::algorithms::checksum::adler32;
use crate::shared::codecs::binary::little_endian::u32_at;

const HEADER_SIZE: usize = 0x70;
const ENDIAN_CONSTANT: u32 = 0x1234_5678;

/// Incremental DEX verifier: retains only the 112-byte header and streams
/// the remaining bytes through Adler-32.
pub(super) struct DexStream {
    header: [u8; HEADER_SIZE],
    header_len: usize,
    total_len: usize,
    checksum: Adler32,
}

impl DexStream {
    pub(super) const fn new() -> Self {
        Self {
            header: [0; HEADER_SIZE],
            header_len: 0,
            total_len: 0,
            checksum: Adler32::new(),
        }
    }

    pub(super) fn push(&mut self, chunk: &[u8]) {
        let mut rest = chunk;
        if self.header_len < HEADER_SIZE {
            let take = (HEADER_SIZE - self.header_len).min(rest.len());
            self.header[self.header_len..self.header_len + take].copy_from_slice(&rest[..take]);
            let start_cs = if self.header_len < 12 {
                12usize.saturating_sub(self.header_len)
            } else {
                0
            };
            if start_cs < take {
                self.checksum.update(&rest[start_cs..take]);
            }
            self.header_len += take;
            rest = &rest[take..];
        }
        if !rest.is_empty() {
            self.checksum.update(rest);
        }
        self.total_len += chunk.len();
    }

    pub(super) fn finish(self) -> Result<DexHeader, String> {
        if self.total_len < HEADER_SIZE {
            return Err(format!(
                "{} bytes; o cabeçalho DEX exige {HEADER_SIZE}",
                self.total_len
            ));
        }
        let header = parse_header_fields(&self.header, self.total_len)?;
        let declared = u32_at(&self.header, 8);
        let actual = self.checksum.finish();
        if declared != actual {
            return Err(format!(
                "Adler-32 {actual:#010x}, declarado {declared:#010x}"
            ));
        }
        Ok(header)
    }
}

fn parse_header_fields(bytes: &[u8], total_len: usize) -> Result<DexHeader, String> {
    let magic = &bytes[..8];
    if &magic[..4] != b"dex\n" || magic[7] != 0 || !magic[4..7].iter().all(u8::is_ascii_digit) {
        return Err("assinatura DEX ausente".into());
    }
    let version = String::from_utf8_lossy(&magic[4..7]).into_owned();
    if u32_at(bytes, 40) != ENDIAN_CONSTANT {
        return Err("DEX com ordem de bytes não suportada".into());
    }
    if u32_at(bytes, 36) as usize != HEADER_SIZE {
        return Err("tamanho do cabeçalho DEX inválido".into());
    }
    let file_size = u32_at(bytes, 32);
    if file_size as usize != total_len {
        return Err(format!(
            "file_size {file_size} difere dos {total_len} bytes da entrada"
        ));
    }
    Ok(DexHeader {
        version,
        file_size,
        class_defs: u32_at(bytes, 96),
    })
}

/// Cabeçalho DEX validado. A soma Adler-32 é conferida; a assinatura SHA-1
/// do cabeçalho não é.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DexHeader {
    /// Versão do formato, como `035` ou `039`.
    pub version: String,
    pub file_size: u32,
    pub class_defs: u32,
}

#[cfg(test)]
pub(super) fn parse(bytes: &[u8]) -> Result<DexHeader, String> {
    if bytes.len() < HEADER_SIZE {
        return Err(format!(
            "{} bytes; o cabeçalho DEX exige {HEADER_SIZE}",
            bytes.len()
        ));
    }
    let header = parse_header_fields(bytes, bytes.len())?;
    let declared = u32_at(bytes, 8);
    let actual = adler32(&bytes[12..]);
    if declared != actual {
        return Err(format!(
            "Adler-32 {actual:#010x}, declarado {declared:#010x}"
        ));
    }
    Ok(header)
}

/// `classes.dex`, `classes2.dex`, `classes3.dex`... na raiz do APK.
pub(super) fn is_dex_entry(name: &str) -> bool {
    name.strip_prefix("classes")
        .and_then(|rest| rest.strip_suffix(".dex"))
        .is_some_and(|n| {
            n.is_empty()
                || (n.bytes().all(|b| b.is_ascii_digit()) && !n.starts_with('0') && n != "1")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_multidex_names() {
        for name in ["classes.dex", "classes2.dex", "classes10.dex"] {
            assert!(is_dex_entry(name), "{name}");
        }
        for name in [
            "classes1.dex",
            "classes0.dex",
            "lib/classes.dex",
            "classesA.dex",
        ] {
            assert!(!is_dex_entry(name), "{name}");
        }
    }

    #[test]
    fn validates_header_and_checksum() {
        let mut dex = vec![0u8; HEADER_SIZE];
        dex[..8].copy_from_slice(b"dex\n039\0");
        dex[32..36].copy_from_slice(&(HEADER_SIZE as u32).to_le_bytes());
        dex[36..40].copy_from_slice(&(HEADER_SIZE as u32).to_le_bytes());
        dex[40..44].copy_from_slice(&ENDIAN_CONSTANT.to_le_bytes());
        let sum = adler32(&dex[12..]);
        dex[8..12].copy_from_slice(&sum.to_le_bytes());
        assert_eq!(parse(&dex).unwrap().version, "039");

        dex[100] ^= 1;
        assert!(parse(&dex).unwrap_err().contains("Adler-32"));
        assert!(parse(&dex[..50]).is_err());

        // Stream equivalence across arbitrary chunk boundaries.
        dex[100] ^= 1;
        for chunk in [1usize, 3, 11, 12, 13, 64, 112, 256] {
            let mut s = DexStream::new();
            for part in dex.chunks(chunk) {
                s.push(part);
            }
            assert_eq!(s.finish().unwrap().version, "039", "chunk={chunk}");
        }
        dex[100] ^= 1;
        let mut bad = DexStream::new();
        bad.push(&dex);
        assert!(bad.finish().unwrap_err().contains("Adler-32"));
    }
}
