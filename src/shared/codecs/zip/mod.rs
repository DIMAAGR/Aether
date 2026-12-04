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
use std::collections::HashSet;
use std::fmt;

use crate::shared::algorithms::checksum::crc32;
use crate::shared::codecs::binary::little_endian::{u16_at, u32_at};

/// Maior número de entradas aceito (o limite do ZIP sem ZIP64).
pub(crate) const MAX_ENTRIES: usize = 0xffff;
/// Maior nome de entrada aceito, em bytes.
pub(crate) const MAX_NAME_LEN: usize = 1024;

const EOCD_SIGNATURE: u32 = 0x0605_4b50;
const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const LOCAL_SIGNATURE: u32 = 0x0403_4b50;
const EOCD_SIZE: usize = 22;
const CENTRAL_SIZE: usize = 46;
const LOCAL_SIZE: usize = 30;
const MAX_COMMENT: usize = 0xffff;

const FLAG_ENCRYPTED: u16 = 0x0001;
const FLAG_STRONG_ENCRYPTION: u16 = 0x0040;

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
    pub(crate) fn parse(bytes: &'a [u8]) -> Result<Self, ZipError> {
        let eocd = find_eocd(bytes)?;
        let disk = u16_at(bytes, eocd + 4);
        let cd_disk = u16_at(bytes, eocd + 6);
        let on_disk = u16_at(bytes, eocd + 8) as usize;
        let total = u16_at(bytes, eocd + 10) as usize;
        let cd_size = u32_at(bytes, eocd + 12) as u64;
        let cd_offset = u32_at(bytes, eocd + 16) as u64;

        if total == 0xffff || cd_size == 0xffff_ffff || cd_offset == 0xffff_ffff {
            return Err(unsupported("ZIP64"));
        }
        if disk != 0 || cd_disk != 0 || on_disk != total {
            return Err(unsupported("ZIP em vários discos"));
        }
        if total > MAX_ENTRIES {
            return Err(ZipError::new(
                ZipErrorKind::Limit,
                format!("{total} entradas; máximo {MAX_ENTRIES}"),
            ));
        }
        let cd_end = cd_offset
            .checked_add(cd_size)
            .filter(|&end| end <= eocd as u64)
            .ok_or_else(|| truncated("diretório central fora do arquivo"))?;

        let mut entries = Vec::with_capacity(total);
        let mut names = HashSet::with_capacity(total);
        let mut at = cd_offset as usize;
        for index in 0..total {
            let entry = parse_central(bytes, &mut at, cd_end as usize, cd_offset, index)?;
            if !names.insert(entry.name.clone()) {
                return Err(ZipError::new(
                    ZipErrorKind::Duplicate,
                    format!("entrada duplicada `{}`", entry.name),
                ));
            }
            entries.push(entry);
        }
        if at as u64 != cd_end {
            return Err(malformed(
                "tamanho do diretório central não confere com as entradas",
            ));
        }
        check_overlaps(&entries)?;
        Ok(Self { bytes, entries })
    }

    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub(crate) fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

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
fn find_eocd(bytes: &[u8]) -> Result<usize, ZipError> {
    if bytes.len() < EOCD_SIZE {
        return Err(truncated(format!(
            "arquivo de {} bytes; o fim do diretório central exige {EOCD_SIZE}",
            bytes.len()
        )));
    }
    let lowest = bytes.len().saturating_sub(EOCD_SIZE + MAX_COMMENT);
    (lowest..=bytes.len() - EOCD_SIZE)
        .rev()
        .find(|&at| {
            u32_at(bytes, at) == EOCD_SIGNATURE
                && at + EOCD_SIZE + u16_at(bytes, at + 20) as usize == bytes.len()
        })
        .ok_or_else(|| {
            truncated("fim do diretório central não encontrado; arquivo truncado ou não é ZIP")
        })
}

fn parse_central(
    bytes: &[u8],
    at: &mut usize,
    cd_end: usize,
    cd_offset: u64,
    index: usize,
) -> Result<Entry, ZipError> {
    let here = *at;
    let fixed_end = here
        .checked_add(CENTRAL_SIZE)
        .filter(|&end| end <= cd_end)
        .ok_or_else(|| truncated(format!("entrada {index} do diretório central truncada")))?;
    if u32_at(bytes, here) != CENTRAL_SIGNATURE {
        return Err(malformed(format!(
            "assinatura inválida na entrada {index} do diretório central"
        )));
    }
    let flags = u16_at(bytes, here + 8);
    let method = u16_at(bytes, here + 10);
    let crc = u32_at(bytes, here + 16);
    let compressed_size = u32_at(bytes, here + 20) as u64;
    let size = u32_at(bytes, here + 24) as u64;
    let name_len = u16_at(bytes, here + 28) as usize;
    let extra_len = u16_at(bytes, here + 30) as usize;
    let comment_len = u16_at(bytes, here + 32) as usize;
    let disk = u16_at(bytes, here + 34);
    let header_offset = u32_at(bytes, here + 42) as u64;

    let record_end = fixed_end + name_len + extra_len + comment_len;
    if record_end > cd_end {
        return Err(truncated(format!(
            "entrada {index} do diretório central truncada"
        )));
    }
    if name_len > MAX_NAME_LEN {
        return Err(ZipError::new(
            ZipErrorKind::Path,
            format!("nome da entrada {index} com {name_len} bytes; máximo {MAX_NAME_LEN}"),
        ));
    }
    let raw_name = &bytes[fixed_end..fixed_end + name_len];
    let name = validate_name(raw_name, index)?;
    *at = record_end;

    if flags & (FLAG_ENCRYPTED | FLAG_STRONG_ENCRYPTION) != 0 {
        return Err(unsupported(format!("`{name}` está criptografada")));
    }
    if disk != 0 {
        return Err(unsupported(format!("`{name}` está em outro disco")));
    }
    if compressed_size == 0xffff_ffff || size == 0xffff_ffff || header_offset == 0xffff_ffff {
        return Err(unsupported(format!("`{name}` usa ZIP64")));
    }
    let method = match method {
        0 => Method::Stored,
        8 => Method::Deflated,
        other => {
            return Err(unsupported(format!(
                "`{name}` usa o método de compressão {other}"
            )));
        }
    };
    if method == Method::Stored && compressed_size != size {
        return Err(malformed(format!(
            "`{name}` sem compressão com tamanhos diferentes"
        )));
    }
    if name.ends_with('/') && size != 0 {
        return Err(malformed(format!("diretório `{name}` com conteúdo")));
    }

    // Cabeçalho local: precisa estar antes do diretório central e repetir
    // o nome. Os tamanhos valem pelo diretório central (o local pode usar
    // descritor de dados).
    let local = header_offset as usize;
    if header_offset + LOCAL_SIZE as u64 > cd_offset {
        return Err(truncated(format!(
            "cabeçalho local de `{name}` fora da área de dados"
        )));
    }
    if u32_at(bytes, local) != LOCAL_SIGNATURE {
        return Err(malformed(format!(
            "assinatura do cabeçalho local de `{name}` inválida"
        )));
    }
    let local_name_len = u16_at(bytes, local + 26) as usize;
    let local_extra_len = u16_at(bytes, local + 28) as usize;
    let data_offset = header_offset + (LOCAL_SIZE + local_name_len + local_extra_len) as u64;
    if data_offset > cd_offset {
        return Err(truncated(format!(
            "cabeçalho local de `{name}` fora da área de dados"
        )));
    }
    if &bytes[local + LOCAL_SIZE..local + LOCAL_SIZE + local_name_len] != raw_name {
        return Err(malformed(format!(
            "nome do cabeçalho local difere de `{name}`"
        )));
    }
    if data_offset + compressed_size > cd_offset {
        return Err(truncated(format!(
            "dados de `{name}` terminam após a área de dados"
        )));
    }

    Ok(Entry {
        name,
        method,
        compressed_size,
        size,
        crc32: crc,
        header_offset,
        data_offset,
    })
}

/// Aceita só caminhos relativos, UTF-8, com componentes não vazios e sem
/// `.`, `..`, `\` ou NUL. Diretórios terminam com `/`.
fn validate_name(raw: &[u8], index: usize) -> Result<String, ZipError> {
    let invalid = |why: &str, shown: &str| {
        ZipError::new(ZipErrorKind::Path, format!("caminho `{shown}` {why}"))
    };
    let name = std::str::from_utf8(raw)
        .map_err(|_| invalid("não é UTF-8", &format!("da entrada {index}")))?;
    if name.is_empty() {
        return Err(invalid("vazio", &format!("da entrada {index}")));
    }
    if name.contains('\0') || name.contains('\\') {
        return Err(invalid(
            "contém NUL ou `\\`",
            &name.escape_debug().to_string(),
        ));
    }
    if name.starts_with('/') {
        return Err(invalid("é absoluto", name));
    }
    let path = name.strip_suffix('/').unwrap_or(name);
    for component in path.split('/') {
        match component {
            "" => return Err(invalid("tem componente vazio", name)),
            "." | ".." => return Err(invalid("contém `.` ou `..`", name)),
            _ => {}
        }
    }
    Ok(name.to_owned())
}

/// Rejeita entradas cujo cabeçalho e dados se sobrepõem a outra entrada.
fn check_overlaps(entries: &[Entry]) -> Result<(), ZipError> {
    let mut spans: Vec<(u64, u64, &str)> = entries
        .iter()
        .map(|e| {
            (
                e.header_offset,
                e.data_offset + e.compressed_size,
                e.name.as_str(),
            )
        })
        .collect();
    spans.sort_unstable();
    for pair in spans.windows(2) {
        let ((_, end, first), (start, _, second)) = (pair[0], pair[1]);
        if start < end {
            return Err(malformed(format!(
                "entradas `{first}` e `{second}` se sobrepõem"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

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
