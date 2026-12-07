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

use std::borrow::Cow;
mod directory;
use std::fmt;

use crate::shared::algorithms::checksum::crc32;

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

impl<'a> ZipArchive<'a> {
    /// Conteúdo descompactado de `entry`, com no máximo `limit` bytes.
    /// Confere o tamanho declarado e o CRC-32.
    pub(crate) fn read(&self, entry: &Entry, limit: u64) -> Result<Cow<'a, [u8]>, ZipError> {
        if entry.size > limit {
            return Err(ZipError::new(
                ZipErrorKind::Limit,
                format!(
                    "`{}` declara {} bytes; limite de extração {limit}",
                    entry.name, entry.size
                ),
            ));
        }
        // Limites conferidos em `parse_central`.
        let start = entry.data_offset as usize;
        let raw = &self.bytes[start..start + entry.compressed_size as usize];
        let data: Cow<'a, [u8]> = match entry.method {
            Method::Stored => Cow::Borrowed(raw),
            Method::Deflated => {
                // O limite usa o tamanho declarado: uma bomba que tente
                // produzir mais é interrompida pela descompressão.
                let inflated =
                    miniz_oxide::inflate::decompress_to_vec_with_limit(raw, entry.size as usize)
                        .map_err(|e| {
                            ZipError::new(
                                ZipErrorKind::Checksum,
                                format!(
                                    "`{}`: deflate inválido ou maior que o declarado ({:?})",
                                    entry.name, e.status
                                ),
                            )
                        })?;
                Cow::Owned(inflated)
            }
        };
        if data.len() as u64 != entry.size {
            return Err(ZipError::new(
                ZipErrorKind::Checksum,
                format!(
                    "`{}`: {} bytes extraídos, {} declarados",
                    entry.name,
                    data.len(),
                    entry.size
                ),
            ));
        }
        let actual = crc32(&data);
        if actual != entry.crc32 {
            return Err(ZipError::new(
                ZipErrorKind::Checksum,
                format!(
                    "`{}`: CRC-32 {actual:#010x}, declarado {:#010x}",
                    entry.name, entry.crc32
                ),
            ));
        }
        Ok(data)
    }
}

/// Procura o fim do diretório central, que precisa terminar exatamente no
/// fim do arquivo (o comentário é o único conteúdo permitido depois dele).
#[cfg(test)]
pub(crate) mod tests {
    use super::directory::{
        CENTRAL_SIGNATURE, EOCD_SIGNATURE, FLAG_ENCRYPTED, LOCAL_SIGNATURE, LOCAL_SIZE,
    };
    use super::*;
    use crate::shared::codecs::binary::little_endian::u32_at;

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
}
