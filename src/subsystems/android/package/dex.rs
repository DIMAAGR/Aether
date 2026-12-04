//! Cabeçalho de arquivos DEX.
//! [Formato DEX](https://source.android.com/docs/core/runtime/dex-format#header-item)

use crate::shared::algorithms::checksum::adler32;
use crate::shared::codecs::binary::little_endian::u32_at;

const HEADER_SIZE: usize = 0x70;
const ENDIAN_CONSTANT: u32 = 0x1234_5678;

/// Cabeçalho DEX validado. A soma Adler-32 é conferida; a assinatura SHA-1
/// do cabeçalho não é.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DexHeader {
    /// Versão do formato, como `035` ou `039`.
    pub version: String,
    pub file_size: u32,
    pub class_defs: u32,
}

pub(super) fn parse(bytes: &[u8]) -> Result<DexHeader, String> {
    if bytes.len() < HEADER_SIZE {
        return Err(format!(
            "{} bytes; o cabeçalho DEX exige {HEADER_SIZE}",
            bytes.len()
        ));
    }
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
    if file_size as usize != bytes.len() {
        return Err(format!(
            "file_size {file_size} difere dos {} bytes da entrada",
            bytes.len()
        ));
    }
    let declared = u32_at(bytes, 8);
    let actual = adler32(&bytes[12..]);
    if declared != actual {
        return Err(format!(
            "Adler-32 {actual:#010x}, declarado {declared:#010x}"
        ));
    }
    Ok(DexHeader {
        version,
        file_size,
        class_defs: u32_at(bytes, 96),
    })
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
    }
}
