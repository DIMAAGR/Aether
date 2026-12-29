use super::{Entry, Method, ZipArchive, ZipError, ZipErrorKind, malformed, truncated, unsupported};
use crate::shared::codecs::binary::little_endian::{u16_at, u32_at};
use crate::shared::codecs::entry_path::unsafe_reason;
use std::collections::HashSet;

/// Maior número de entradas aceito (o limite do ZIP sem ZIP64).
pub(crate) const MAX_ENTRIES: usize = 0xffff;
/// Maior nome de entrada aceito, em bytes.
pub(crate) const MAX_NAME_LEN: usize = 1024;

pub(super) const EOCD_SIGNATURE: u32 = 0x0605_4b50;
pub(super) const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
pub(super) const LOCAL_SIGNATURE: u32 = 0x0403_4b50;
pub(super) const EOCD_SIZE: usize = 22;
const CENTRAL_SIZE: usize = 46;
pub(super) const LOCAL_SIZE: usize = 30;
pub(super) const MAX_COMMENT: usize = 0xffff;

pub(super) const FLAG_ENCRYPTED: u16 = 0x0001;
const FLAG_STRONG_ENCRYPTION: u16 = 0x0040;

/// A single lookup for inspection only. Borrow the same descriptor for both
/// the location and the read. This never stands in for a validated directory.
pub(crate) struct Preview<'f> {
    file: &'f std::fs::File,
    name: &'f str,
    data: u64,
    method: Method,
    compressed: u64,
    uncompressed: u64,
    crc32: u32,
    #[cfg(feature = "keystore")]
    length: u64,
}

impl<'a> ZipArchive<'a> {
    pub(crate) fn parse(bytes: &'a [u8]) -> Result<Self, ZipError> {
        let eocd = find_eocd(bytes)?;
        let end = End::read(bytes, eocd, eocd as u64)?;
        let start = end.offset as usize;
        let directory = &bytes[start..start + end.size as usize];
        let entries = read_directory::<ZipError>(directory, &end, |at, out| {
            let at = at as usize;
            out.copy_from_slice(&bytes[at..at + out.len()]);
            Ok(())
        })?;
        // All validated local records end before the directory.
        Ok(Self {
            bytes: &bytes[..start],
            entries,
        })
    }

    /// One entry of a file, without reading the others. Nothing here proves
    /// that the rest of the file is well formed or whose it is.
    pub(crate) fn preview<'f>(
        file: &'f std::fs::File,
        name: &'f str,
        limit: u64,
    ) -> std::io::Result<Option<Preview<'f>>> {
        use std::{io, os::unix::fs::FileExt};
        let invalid = |error: ZipError| io::Error::new(io::ErrorKind::InvalidData, error.message);
        let read = |offset: u64, size: usize| -> io::Result<Vec<u8>> {
            let mut bytes = vec![0; size];
            file.read_exact_at(&mut bytes, offset)?;
            Ok(bytes)
        };
        let length = file.metadata()?.len();
        let tail = length.min((EOCD_SIZE + MAX_COMMENT) as u64);
        let tail = read(length - tail, tail as usize)?;
        let end = find_eocd(&tail).map_err(invalid)?;
        let (size, start) = (u32_at(&tail, end + 12), u32_at(&tail, end + 16));
        if u64::from(start) + u64::from(size) > length {
            return Err(invalid(truncated("diretório central fora do arquivo")));
        }
        let cd_start = u64::from(start);
        let cd_size = u64::from(size);
        let target = name.as_bytes();
        // Scan the central directory in fixed <=64 KiB windows so peeking a
        // manifest never allocates multi-megabyte directories from neighbor APKs.
        const CD_WINDOW: usize = 64 * 1024;
        let mut buf = vec![0u8; CD_WINDOW.min(cd_size as usize)];
        let mut pos: u64 = 0;
        let mut at: usize = 0;
        let mut filled: usize = 0;
        let mut header_entry: Option<(u64, Method, u64, u64, u32)> = None;
        while pos + (at as u64) + (CENTRAL_SIZE as u64) <= cd_size {
            if filled - at < CENTRAL_SIZE {
                let rem = filled - at;
                buf.copy_within(at..filled, 0);
                pos += at as u64;
                at = 0;
                filled = rem;
                let left =
                    (cd_size - pos - filled as u64).min((buf.len() - filled) as u64) as usize;
                file.read_exact_at(
                    &mut buf[filled..filled + left],
                    cd_start + pos + filled as u64,
                )?;
                filled += left;
                if filled < CENTRAL_SIZE {
                    break;
                }
            }
            let entry = &buf[at..at + CENTRAL_SIZE];
            let field = |offset| u32_at(entry, offset);
            let long = |offset| usize::from(u16_at(entry, offset));
            if field(0) != CENTRAL_SIGNATURE {
                break;
            }
            let name_len = long(28);
            let extra_len = long(30);
            let comment_len = long(32);
            let entry_len = CENTRAL_SIZE + name_len + extra_len + comment_len;
            let entry_abs = pos + at as u64;
            if entry_abs + entry_len as u64 > cd_size {
                break;
            }
            let matches_name = if at + CENTRAL_SIZE + name_len <= filled {
                &buf[at + CENTRAL_SIZE..at + CENTRAL_SIZE + name_len] == target
            } else if name_len == target.len() {
                let cand = read(cd_start + entry_abs + CENTRAL_SIZE as u64, name_len)?;
                cand.as_slice() == target
            } else {
                false
            };
            if matches_name {
                let method = match long(10) {
                    0 => Method::Stored,
                    8 => Method::Deflated,
                    _ => return Err(invalid(unsupported("método de compressão"))),
                };
                header_entry = Some((
                    u64::from(field(42)),
                    method,
                    u64::from(field(20)),
                    u64::from(field(24)),
                    field(16),
                ));
                break;
            }
            if at + entry_len <= filled {
                at += entry_len;
            } else {
                pos = entry_abs + entry_len as u64;
                at = 0;
                filled = 0;
            }
        }
        if let Some((header, method, compressed, uncompressed, crc32)) = header_entry {
            let mut local = [0; LOCAL_SIZE];
            file.read_exact_at(&mut local, header)?;
            if u32_at(&local, 0) != LOCAL_SIGNATURE || compressed > limit || uncompressed > limit {
                return Err(invalid(malformed("cabeçalho local")));
            }
            let data = header
                .checked_add(LOCAL_SIZE as u64)
                .and_then(|v| v.checked_add(u64::from(u16_at(&local, 26))))
                .and_then(|v| v.checked_add(u64::from(u16_at(&local, 28))))
                .ok_or_else(|| invalid(malformed("cabeçalho local")))?;
            if data.checked_add(compressed).is_none_or(|end| end > length) {
                return Err(invalid(truncated("entrada fora do arquivo")));
            }
            return Ok(Some(Preview {
                file,
                name,
                data,
                method,
                compressed,
                uncompressed,
                crc32,
                #[cfg(feature = "keystore")]
                length,
            }));
        }
        Ok(None)
    }

    /// Compatibility entry point for consumers interested only in stored bytes.
    #[cfg(feature = "keystore")]
    #[allow(dead_code)]
    pub(crate) fn peek_stored_span(
        file: &std::fs::File,
        name: &str,
        limit: u64,
    ) -> std::io::Result<Option<(u64, u64, u32, u64)>> {
        match Self::preview(file, name, limit)? {
            Some(entry) => entry.stored_span(),
            None => Ok(None),
        }
    }

    pub(crate) fn peek(
        file: &std::fs::File,
        name: &str,
        limit: u64,
    ) -> std::io::Result<Option<Vec<u8>>> {
        Self::preview(file, name, limit)?
            .map(Preview::read)
            .transpose()
    }

    /// Reads only the APK Signing Block immediately preceding the central
    /// directory, avoiding materializing the whole archive.
    #[cfg(feature = "keystore")]
    pub(crate) fn apk_sig_block_from_file(
        file: &std::fs::File,
        limit: u64,
    ) -> std::io::Result<Vec<u8>> {
        use std::{io, os::unix::fs::FileExt};
        let invalid = |error: ZipError| io::Error::new(io::ErrorKind::InvalidData, error.message);
        let read = |offset: u64, size: usize| -> io::Result<Vec<u8>> {
            let mut bytes = vec![0; size];
            file.read_exact_at(&mut bytes, offset)?;
            Ok(bytes)
        };
        let length = file.metadata()?.len();
        let tail_len = length.min((EOCD_SIZE + MAX_COMMENT) as u64);
        let tail = read(length - tail_len, tail_len as usize)?;
        let end = find_eocd(&tail).map_err(invalid)?;
        let cd_offset = u64::from(u32_at(&tail, end + 16));
        if cd_offset < 24 || cd_offset > length {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let footer = read(cd_offset - 24, 24)?;
        if &footer[8..] != b"APK Sig Block 42" {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let size = u64::from_le_bytes(footer[..8].try_into().expect("eight bytes"));
        let total = size.checked_add(8).ok_or(io::ErrorKind::InvalidData)?;
        if size < 24 || total > cd_offset || total > limit {
            return Err(io::ErrorKind::InvalidData.into());
        }
        read(cd_offset - total, total as usize)
    }

    /// Unclaimed interval after the last payload, before the directory.
    /// May include a data descriptor. No interpretation of container metadata.
    #[cfg(feature = "keystore")]
    pub(crate) fn trailing_data(&self) -> &'a [u8] {
        let end = self
            .entries
            .iter()
            .map(|e| e.data_offset + e.compressed_size)
            .max()
            .unwrap_or(0);
        &self.bytes[end as usize..]
    }

    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub(crate) fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }
}

impl Preview<'_> {
    /// A stored payload can be visited in place. The caller still checks
    /// the file length around the visit and the CRC before exposing bytes.
    #[cfg(feature = "keystore")]
    pub(crate) fn stored_span(&self) -> std::io::Result<Option<(u64, u64, u32, u64)>> {
        if self.method != Method::Stored {
            return Ok(None);
        }
        if self.compressed != self.uncompressed {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "entrada stored com tamanho divergente",
            ));
        }
        Ok(Some((
            self.data,
            self.uncompressed,
            self.crc32,
            self.length,
        )))
    }

    /// Both lengths were checked against the caller's limit during lookup.
    pub(crate) fn read(self) -> std::io::Result<Vec<u8>> {
        use std::{io, os::unix::fs::FileExt};
        let invalid = |error: ZipError| io::Error::new(io::ErrorKind::InvalidData, error.message);
        let mut bytes = vec![0; self.compressed as usize];
        self.file.read_exact_at(&mut bytes, self.data)?;
        if self.method == Method::Stored {
            if self.compressed != self.uncompressed
                || crate::shared::algorithms::checksum::crc32(&bytes) != self.crc32
            {
                return Err(invalid(malformed("entrada stored corrompida")));
            }
            return Ok(bytes);
        }
        let entry = Entry {
            name: self.name.into(),
            method: self.method,
            compressed_size: self.compressed,
            size: self.uncompressed,
            crc32: self.crc32,
            header_offset: 0,
            data_offset: 0,
        };
        let one = ZipArchive {
            bytes: &bytes,
            entries: Vec::new(),
        };
        one.read(&entry, self.uncompressed)
            .map(|data| data.into_owned())
            .map_err(invalid)
    }
}

/// Procura o fim do diretório central, que precisa terminar exatamente no
/// fim do arquivo (o comentário é o único conteúdo permitido depois dele).
pub(super) fn find_eocd(bytes: &[u8]) -> Result<usize, ZipError> {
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

/// What the end record says of the central directory.
pub(super) struct End {
    total: usize,
    pub(super) size: u64,
    pub(super) offset: u64,
}

impl End {
    /// Reads the record at `at` of `bytes`, which is at `position` of the file.
    pub(super) fn read(bytes: &[u8], at: usize, position: u64) -> Result<Self, ZipError> {
        let disk = u16_at(bytes, at + 4);
        let cd_disk = u16_at(bytes, at + 6);
        let on_disk = u16_at(bytes, at + 8) as usize;
        let total = u16_at(bytes, at + 10) as usize;
        let size = u32_at(bytes, at + 12) as u64;
        let offset = u32_at(bytes, at + 16) as u64;

        if total == 0xffff || size == 0xffff_ffff || offset == 0xffff_ffff {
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
        if offset + size > position {
            return Err(truncated("diretório central fora do arquivo"));
        }
        Ok(Self {
            total,
            size,
            offset,
        })
    }
}

/// Validates the whole central directory in `bytes`. `local` fills a slice
/// from the area before it, where the local headers are.
pub(super) fn read_directory<E: From<ZipError>>(
    bytes: &[u8],
    end: &End,
    mut local: impl FnMut(u64, &mut [u8]) -> Result<(), E>,
) -> Result<Vec<Entry>, E> {
    // A count alone cannot justify reserving thousands of entries. Preserve
    // parse order so the first malformed record still determines the error.
    let capacity = end.total.min(bytes.len() / CENTRAL_SIZE);
    let mut entries = Vec::with_capacity(capacity);
    let mut names = HashSet::with_capacity(capacity);
    let mut at = 0;
    for index in 0..end.total {
        let (name, entry) = parse_central(bytes, &mut at, end.offset, index, &mut local)?;
        // The directory lives through the entire scan. Only Entry needs a
        // name that outlives it, including when the file buffer is dropped.
        if !names.insert(name) {
            return Err(ZipError::new(
                ZipErrorKind::Duplicate,
                format!("entrada duplicada `{}`", entry.name),
            )
            .into());
        }
        entries.push(entry);
    }
    if at != bytes.len() {
        return Err(malformed("tamanho do diretório central não confere com as entradas").into());
    }
    check_overlaps(&entries)?;
    Ok(entries)
}

fn parse_central<'d, E: From<ZipError>>(
    bytes: &'d [u8],
    at: &mut usize,
    cd_offset: u64,
    index: usize,
    read_local: &mut impl FnMut(u64, &mut [u8]) -> Result<(), E>,
) -> Result<(&'d str, Entry), E> {
    let cd_end = bytes.len();
    let here = *at;
    let fixed_end = here
        .checked_add(CENTRAL_SIZE)
        .filter(|&end| end <= cd_end)
        .ok_or_else(|| truncated(format!("entrada {index} do diretório central truncada")))?;
    if u32_at(bytes, here) != CENTRAL_SIGNATURE {
        return Err(malformed(format!(
            "assinatura inválida na entrada {index} do diretório central"
        ))
        .into());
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
        return Err(truncated(format!("entrada {index} do diretório central truncada")).into());
    }
    if name_len > MAX_NAME_LEN {
        return Err(ZipError::new(
            ZipErrorKind::Path,
            format!("nome da entrada {index} com {name_len} bytes; máximo {MAX_NAME_LEN}"),
        )
        .into());
    }
    let raw_name = &bytes[fixed_end..fixed_end + name_len];
    let name = validate_name(raw_name, index)?;
    *at = record_end;

    if flags & (FLAG_ENCRYPTED | FLAG_STRONG_ENCRYPTION) != 0 {
        return Err(unsupported(format!("`{name}` está criptografada")).into());
    }
    if disk != 0 {
        return Err(unsupported(format!("`{name}` está em outro disco")).into());
    }
    if compressed_size == 0xffff_ffff || size == 0xffff_ffff || header_offset == 0xffff_ffff {
        return Err(unsupported(format!("`{name}` usa ZIP64")).into());
    }
    let method = match method {
        0 => Method::Stored,
        8 => Method::Deflated,
        other => {
            return Err(unsupported(format!("`{name}` usa o método de compressão {other}")).into());
        }
    };
    if method == Method::Stored && compressed_size != size {
        return Err(malformed(format!("`{name}` sem compressão com tamanhos diferentes")).into());
    }
    if name.ends_with('/') && size != 0 {
        return Err(malformed(format!("diretório `{name}` com conteúdo")).into());
    }

    // Cabeçalho local: precisa estar antes do diretório central e repetir
    // o nome. Os tamanhos valem pelo diretório central (o local pode usar
    // descritor de dados).
    if header_offset + LOCAL_SIZE as u64 > cd_offset {
        return Err(truncated(format!("cabeçalho local de `{name}` fora da área de dados")).into());
    }
    let mut local = [0; LOCAL_SIZE];
    read_local(header_offset, &mut local)?;
    if u32_at(&local, 0) != LOCAL_SIGNATURE {
        return Err(malformed(format!(
            "assinatura do cabeçalho local de `{name}` inválida"
        ))
        .into());
    }
    let local_name_len = u16_at(&local, 26) as usize;
    let local_extra_len = u16_at(&local, 28) as usize;
    let data_offset = header_offset + (LOCAL_SIZE + local_name_len + local_extra_len) as u64;
    if data_offset > cd_offset {
        return Err(truncated(format!("cabeçalho local de `{name}` fora da área de dados")).into());
    }
    let mut local_name = [0; MAX_NAME_LEN];
    let local_name = &mut local_name[..name_len];
    if local_name_len == name_len {
        read_local(header_offset + LOCAL_SIZE as u64, local_name)?;
    }
    if local_name_len != name_len || local_name != raw_name {
        return Err(malformed(format!("nome do cabeçalho local difere de `{name}`")).into());
    }
    if data_offset + compressed_size > cd_offset {
        return Err(truncated(format!("dados de `{name}` terminam após a área de dados")).into());
    }

    Ok((
        name,
        Entry {
            name: name.to_owned(),
            method,
            compressed_size,
            size,
            crc32: crc,
            header_offset,
            data_offset,
        },
    ))
}

/// Aceita só caminhos relativos, UTF-8, com componentes não vazios e sem
/// `.`, `..`, `\` ou NUL. Diretórios terminam com `/`.
fn validate_name(raw: &[u8], index: usize) -> Result<&str, ZipError> {
    let invalid = |why: &str, shown: &str| {
        ZipError::new(ZipErrorKind::Path, format!("caminho `{shown}` {why}"))
    };
    let name = std::str::from_utf8(raw)
        .map_err(|_| invalid("não é UTF-8", &format!("da entrada {index}")))?;
    if let Some(why) = unsafe_reason(name) {
        return Err(if name.is_empty() {
            invalid(why, &format!("da entrada {index}"))
        } else {
            invalid(why, &name.escape_debug().to_string())
        });
    }
    Ok(name)
}

/// Rejeita entradas cujo cabeçalho e dados se sobrepõem a outra entrada.
fn check_overlaps(entries: &[Entry]) -> Result<(), ZipError> {
    // If each range ends before the next header, directory order already
    // proves disjointness. Otherwise sort a copy to preserve order and errors.
    if entries
        .windows(2)
        .all(|pair| pair[0].data_offset + pair[0].compressed_size <= pair[1].header_offset)
    {
        return Ok(());
    }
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
