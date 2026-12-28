//! Leitura estrita de arquivos ZIP, sem extração para o disco.
//!
//! O diretório central é validado por inteiro antes de qualquer leitura de
//! conteúdo: limites no arquivo, cabeçalhos locais coerentes, caminhos
//! relativos e seguros, nomes únicos e entradas sem sobreposição. A
//! extração acontece em memória, com limite de tamanho informado pelo
//! chamador, e confere tamanho e CRC-32.
//!
//! Fora do recorte: ZIP64, arquivos em vários discos, criptografia e
//! métodos diferentes de `stored` (0) e `deflate` (8).

mod directory;
mod extraction;
#[cfg(feature = "keystore")]
mod file;
#[cfg(feature = "keystore")]
pub(crate) use file::{ZipFile, directory_offset};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ZipErrorKind {
    /// Estrutura termina antes do esperado.
    Truncated,
    /// Estrutura presente, mas incoerente.
    Malformed,
    /// Recurso de ZIP válido fora do recorte.
    Unsupported,
    /// Nome repetido no diretório central.
    Duplicate,
    /// Nome absoluto, com `..`, `\`, componente vazio ou não UTF-8.
    Path,
    /// Conteúdo maior que o limite de extração.
    Limit,
    /// Tamanho ou CRC-32 diferente do declarado.
    Checksum,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ZipError {
    pub(crate) kind: ZipErrorKind,
    pub(crate) message: String,
}

impl ZipError {
    fn new(kind: ZipErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for ZipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

fn truncated(message: impl Into<String>) -> ZipError {
    ZipError::new(ZipErrorKind::Truncated, message)
}

fn malformed(message: impl Into<String>) -> ZipError {
    ZipError::new(ZipErrorKind::Malformed, message)
}

fn unsupported(message: impl Into<String>) -> ZipError {
    ZipError::new(ZipErrorKind::Unsupported, message)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    Stored,
    Deflated,
}

/// Entrada validada do diretório central.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) name: String,
    pub(crate) method: Method,
    pub(crate) compressed_size: u64,
    pub(crate) size: u64,
    pub(crate) crc32: u32,
    /// Offset do cabeçalho local no arquivo.
    pub(crate) header_offset: u64,
    /// Offset do primeiro byte de dados no arquivo.
    pub(crate) data_offset: u64,
}

/// Arquivo ZIP com o diretório central validado.
#[derive(Debug)]
pub(crate) struct ZipArchive<'a> {
    bytes: &'a [u8],
    entries: Vec<Entry>,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::directory::{
        CENTRAL_SIGNATURE, EOCD_SIGNATURE, FLAG_ENCRYPTED, LOCAL_SIGNATURE, LOCAL_SIZE,
    };
    use super::*;
    use crate::shared::algorithms::checksum::crc32;
    use crate::shared::codecs::binary::little_endian::u32_at;

    #[test]
    fn one_entry_is_read_from_a_file_alone() {
        let path = std::env::temp_dir().join(format!("aether-peek-{}", std::process::id()));
        let mut zip = build(&[("a", b"first", false), ("b", &[7; 5000], true)]);
        std::fs::write(&path, &zip).unwrap();
        let peek =
            |name, limit| ZipArchive::peek(&std::fs::File::open(&path).unwrap(), name, limit);
        assert_eq!(peek("a", 9000).unwrap().unwrap(), b"first");
        assert_eq!(peek("b", 9000).unwrap().unwrap(), [7; 5000]);
        assert!(peek("c", 9000).unwrap().is_none() && peek("b", 100).is_err());
        let last = zip.len() - 1;
        zip.truncate(last);
        std::fs::write(&path, &zip).unwrap();
        assert!(peek("a", 9000).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn read_stream_matches_read_and_rejects_bad_crc_and_limits() {
        let payload: Vec<u8> = (0..150_000u32).map(|i| (i.wrapping_mul(37) % 251) as u8).collect();
        let zip = build(&[("stored", b"hello-stream", false), ("deflated", &payload, true)]);
        let archive = ZipArchive::parse(&zip).unwrap();
        let mut s_out = Vec::new();
        archive.read_stream(archive.find("stored").unwrap(), 100, |c| s_out.extend_from_slice(c)).unwrap();
        assert_eq!(s_out, b"hello-stream");
        let mut d_out = Vec::new();
        archive.read_stream(archive.find("deflated").unwrap(), 200_000, |c| d_out.extend_from_slice(c)).unwrap();
        assert_eq!(d_out, payload);
        assert_eq!(archive.read(archive.find("deflated").unwrap(), 200_000).unwrap().as_ref(), payload.as_slice());
        assert!(archive.read_stream(archive.find("deflated").unwrap(), 100, |_| {}).is_err());
        // Flip CRC bit in central directory and confirm stream fails closed.
        let mut bad = zip.clone();
        let eocd = bad.len() - 22;
        let cd_off = u32_at(&bad, eocd + 16) as usize;
        bad[cd_off + 16] ^= 1;
        let bad_arch = ZipArchive::parse(&bad).unwrap();
        assert!(bad_arch.read_stream(bad_arch.find("stored").unwrap(), 100, |_| {}).is_err());
    }

    /// Monta um ZIP com as entradas dadas; `deflate` comprime o conteúdo.
    pub(crate) fn build(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for &(name, data, deflate) in entries {
            let offset = out.len() as u32;
            let (method, payload) = if deflate {
                (8u16, miniz_oxide::deflate::compress_to_vec(data, 6))
            } else {
                (0u16, data.to_vec())
            };
            let crc = crc32(data);
            let header = |sig: u32, central: bool| {
                let mut h = Vec::new();
                h.extend_from_slice(&sig.to_le_bytes());
                if central {
                    h.extend_from_slice(&20u16.to_le_bytes());
                }
                h.extend_from_slice(&20u16.to_le_bytes());
                h.extend_from_slice(&0u16.to_le_bytes());
                h.extend_from_slice(&method.to_le_bytes());
                h.extend_from_slice(&[0; 4]);
                h.extend_from_slice(&crc.to_le_bytes());
                h.extend_from_slice(&(payload.len() as u32).to_le_bytes());
                h.extend_from_slice(&(data.len() as u32).to_le_bytes());
                h.extend_from_slice(&(name.len() as u16).to_le_bytes());
                h.extend_from_slice(&0u16.to_le_bytes());
                if central {
                    // Comentário, disco, atributos internos e externos.
                    h.extend_from_slice(&[0; 10]);
                    h.extend_from_slice(&offset.to_le_bytes());
                }
                h.extend_from_slice(name.as_bytes());
                h
            };
            out.extend(header(LOCAL_SIGNATURE, false));
            out.extend_from_slice(&payload);
            central.extend(header(CENTRAL_SIGNATURE, true));
        }
        let cd_offset = out.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&EOCD_SIGNATURE.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn kind(bytes: &[u8]) -> ZipErrorKind {
        ZipArchive::parse(bytes).unwrap_err().kind
    }

    #[test]
    fn reads_stored_and_deflated_entries() {
        let text = b"conteudo repetido ".repeat(50);
        let zip = build(&[("a.txt", b"abc", false), ("dir/b.txt", &text, true)]);
        let archive = ZipArchive::parse(&zip).unwrap();
        assert_eq!(archive.entries().len(), 2);
        let a = archive.find("a.txt").unwrap();
        assert_eq!(archive.read(a, 3).unwrap().as_ref(), b"abc");
        let b = archive.find("dir/b.txt").unwrap();
        assert_eq!(b.method, Method::Deflated);
        assert_eq!(
            archive.read(b, text.len() as u64).unwrap().as_ref(),
            &text[..]
        );
    }

    #[test]
    fn rejects_truncation_anywhere() {
        let zip = build(&[("a.txt", b"abc", false), ("b.txt", b"def", false)]);
        for len in [0, 10, zip.len() / 2, zip.len() - 1] {
            assert_eq!(kind(&zip[..len]), ZipErrorKind::Truncated, "len {len}");
        }
    }

    #[test]
    fn rejects_duplicate_names() {
        let zip = build(&[("a.txt", b"1", false), ("a.txt", b"2", false)]);
        assert_eq!(kind(&zip), ZipErrorKind::Duplicate);
    }

    #[test]
    fn rejects_unsafe_paths() {
        for name in [
            "../evil.so",
            "lib/../../evil.so",
            "/abs.so",
            "lib//x.so",
            "lib\\x.so",
            "./x.so",
            "a\0b",
        ] {
            let zip = build(&[(name, b"x", false)]);
            assert_eq!(kind(&zip), ZipErrorKind::Path, "{name:?}");
        }
        let zip = build(&[("lib/", b"", false), ("lib/x.so", b"x", false)]);
        assert!(ZipArchive::parse(&zip).is_ok());
    }

    #[test]
    fn rejects_overlapping_entries() {
        let mut zip = build(&[("a.txt", b"abc", false), ("b.txt", b"def", false)]);
        // Faz os dados declarados de a.txt cobrirem o cabeçalho de b.txt.
        let cd = u32_at(&zip, zip.len() - 6) as usize;
        let covering = (3 + LOCAL_SIZE + "b.txt".len() + 3) as u32;
        zip[cd + 20..cd + 24].copy_from_slice(&covering.to_le_bytes());
        zip[cd + 24..cd + 28].copy_from_slice(&covering.to_le_bytes());
        assert_eq!(kind(&zip), ZipErrorKind::Malformed);
    }

    #[test]
    fn enforces_extraction_limit_and_crc() {
        let big = vec![0u8; 1 << 20];
        let zip = build(&[("bomb.bin", &big, true)]);
        let archive = ZipArchive::parse(&zip).unwrap();
        let entry = archive.find("bomb.bin").unwrap();
        assert!(
            entry.compressed_size < 4096,
            "deflate deveria comprimir zeros"
        );
        assert_eq!(
            archive.read(entry, 1024).unwrap_err().kind,
            ZipErrorKind::Limit
        );

        let mut zip = build(&[("a.txt", b"abc", false)]);
        zip[LOCAL_SIZE + "a.txt".len()] ^= 0xff;
        let archive = ZipArchive::parse(&zip).unwrap();
        let entry = archive.find("a.txt").unwrap();
        assert_eq!(
            archive.read(entry, 16).unwrap_err().kind,
            ZipErrorKind::Checksum
        );
    }

    #[test]
    fn stops_inflating_past_the_declared_size() {
        let big = vec![0u8; 1 << 20];
        let mut zip = build(&[("bomb.bin", &big, true)]);
        // Declara 16 bytes nos dois cabeçalhos; a descompressão produziria 1 MiB.
        let cd = u32_at(&zip, zip.len() - 6) as usize;
        zip[22..26].copy_from_slice(&16u32.to_le_bytes());
        zip[cd + 24..cd + 28].copy_from_slice(&16u32.to_le_bytes());
        let archive = ZipArchive::parse(&zip).unwrap();
        let entry = archive.find("bomb.bin").unwrap();
        assert_eq!(
            archive.read(entry, 1 << 30).unwrap_err().kind,
            ZipErrorKind::Checksum
        );
    }

    #[test]
    fn rejects_unsupported_features() {
        let mut zip = build(&[("a.txt", b"abc", false)]);
        let cd = u32_at(&zip, zip.len() - 6) as usize;
        zip[cd + 8] |= FLAG_ENCRYPTED as u8;
        assert_eq!(kind(&zip), ZipErrorKind::Unsupported);

        let mut zip = build(&[("a.txt", b"abc", false)]);
        let cd = u32_at(&zip, zip.len() - 6) as usize;
        zip[cd + 10] = 12; // bzip2
        assert_eq!(kind(&zip), ZipErrorKind::Unsupported);
    }

    #[cfg(feature = "keystore")]
    #[test]
    fn apk_sig_block_from_file_bounds_and_rejects_invalid() {
        let mut zip = build(&[("a.txt", b"abc", false)]);
        let cd_offset = u32_at(&zip, zip.len() - 6) as usize;
        let payload = b"pairdata12345678";
        let size = (payload.len() + 24) as u64;
        let mut block = Vec::new();
        block.extend_from_slice(&size.to_le_bytes());
        block.extend_from_slice(payload);
        block.extend_from_slice(&size.to_le_bytes());
        block.extend_from_slice(b"APK Sig Block 42");
        let new_cd_offset = (cd_offset + block.len()) as u32;
        let mut with_block = zip[..cd_offset].to_vec();
        with_block.extend_from_slice(&block);
        with_block.extend_from_slice(&zip[cd_offset..]);
        let eocd_cd = with_block.len() - 6;
        with_block[eocd_cd..eocd_cd + 4].copy_from_slice(&new_cd_offset.to_le_bytes());

        let path = std::env::temp_dir().join(format!("aether-sigblock-{}.apk", std::process::id()));
        std::fs::write(&path, &with_block).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let extracted = ZipArchive::apk_sig_block_from_file(&file, 1024).unwrap();
        assert_eq!(extracted, block);
        // Oversized limit rejected.
        assert!(ZipArchive::apk_sig_block_from_file(&file, 16).is_err());

        // Missing magic rejected.
        zip.truncate(zip.len());
        std::fs::write(&path, &zip).unwrap();
        let plain = std::fs::File::open(&path).unwrap();
        assert!(ZipArchive::apk_sig_block_from_file(&plain, 1024).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn peek_streams_central_directory_across_64k_window() {
        let mut entries: Vec<(String, Vec<u8>, bool)> = (0..1800)
            .map(|i| (format!("res/drawable/item_{i:04}_padding_name.png"), b"x".to_vec(), false))
            .collect();
        entries.push(("AndroidManifest.xml".into(), b"<manifest/>".to_vec(), true));
        let borrowed: Vec<(&str, &[u8], bool)> = entries
            .iter()
            .map(|(n, d, c)| (n.as_str(), d.as_slice(), *c))
            .collect();
        let zip = build(&borrowed);
        let cd_size = u32_at(&zip, zip.len() - 10) as usize;
        assert!(cd_size > 128 * 1024, "cd_size={cd_size}");

        let path = std::env::temp_dir().join(format!("aether-peek-cd-{}.apk", std::process::id()));
        std::fs::write(&path, &zip).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        assert_eq!(
            ZipArchive::peek(&file, "AndroidManifest.xml", 1024).unwrap(),
            Some(b"<manifest/>".to_vec())
        );
        assert_eq!(
            ZipArchive::peek(&file, "missing.xml", 1024).unwrap(),
            None
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    #[cfg(feature = "keystore")]
    fn peek_stored_span_and_peek_match_for_stored_entry() {
        let payload = b"stored resources payload 0123456789";
        let zip = build(&[
            ("resources.arsc", payload.as_slice(), false),
            ("AndroidManifest.xml", b"<manifest/>", true),
        ]);
        let path = std::env::temp_dir().join(format!("aether-peek-stored-{}.apk", std::process::id()));
        std::fs::write(&path, &zip).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let (off, size, crc, total) =
            ZipArchive::peek_stored_span(&file, "resources.arsc", 1024)
                .unwrap()
                .expect("stored span");
        assert_eq!(total as usize, zip.len());
        assert_eq!(size as usize, payload.len());
        assert_eq!(&zip[off as usize..(off + size) as usize], payload);
        assert_eq!(crc, crc32(payload));
        assert_eq!(
            ZipArchive::peek(&file, "resources.arsc", 1024).unwrap(),
            Some(payload.to_vec())
        );
        // Deflated entries return None from peek_stored_span so callers fall back to peek.
        assert_eq!(
            ZipArchive::peek_stored_span(&file, "AndroidManifest.xml", 1024).unwrap(),
            None
        );
        let _ = std::fs::remove_file(&path);
    }
}
