use super::{Entry, Method, ZipArchive, ZipError, ZipErrorKind};
use crate::shared::algorithms::checksum::{Crc32, crc32};
use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZFlush, MZStatus};
use std::borrow::Cow;

const STREAM_BUF: usize = 64 * 1024;

impl<'a> ZipArchive<'a> {
    /// Streams the decompressed bytes of `entry` through `on_chunk` using at most
    /// a 64 KiB scratch buffer (zero-copy slice for `Stored`), verifying exact
    /// declared length and IEEE CRC-32.
    pub(crate) fn read_stream(
        &self,
        entry: &Entry,
        limit: u64,
        mut on_chunk: impl FnMut(&[u8]),
    ) -> Result<(), ZipError> {
        if entry.size > limit {
            return Err(ZipError::new(
                ZipErrorKind::Limit,
                format!(
                    "`{}` declara {} bytes; limite de extração {limit}",
                    entry.name, entry.size
                ),
            ));
        }
        let start = entry.data_offset as usize;
        let raw = &self.bytes[start..start + entry.compressed_size as usize];
        let mut hasher = Crc32::new();
        let mut total = 0u64;
        match entry.method {
            Method::Stored => {
                total = raw.len() as u64;
                if total != entry.size {
                    return Err(ZipError::new(
                        ZipErrorKind::Checksum,
                        format!(
                            "`{}`: {} bytes extraídos, {} declarados",
                            entry.name, total, entry.size
                        ),
                    ));
                }
                hasher.update(raw);
                on_chunk(raw);
            }
            Method::Deflated => {
                let mut state = InflateState::new_boxed(DataFormat::Raw);
                let mut out = [0u8; STREAM_BUF];
                let mut in_pos = 0usize;
                loop {
                    let result = inflate(&mut state, &raw[in_pos..], &mut out, MZFlush::None);
                    in_pos += result.bytes_consumed;
                    if result.bytes_written > 0 {
                        total = total.saturating_add(result.bytes_written as u64);
                        if total > entry.size {
                            return Err(ZipError::new(
                                ZipErrorKind::Checksum,
                                format!("`{}`: deflate maior que o declarado", entry.name),
                            ));
                        }
                        let chunk = &out[..result.bytes_written];
                        hasher.update(chunk);
                        on_chunk(chunk);
                    }
                    match result.status {
                        Ok(MZStatus::StreamEnd) => break,
                        Ok(MZStatus::Ok) => {
                            if result.bytes_consumed == 0 && result.bytes_written == 0 {
                                return Err(ZipError::new(
                                    ZipErrorKind::Checksum,
                                    format!("`{}`: deflate truncado ou sem progresso", entry.name),
                                ));
                            }
                        }
                        Ok(MZStatus::NeedDict) | Err(_) => {
                            return Err(ZipError::new(
                                ZipErrorKind::Checksum,
                                format!(
                                    "`{}`: deflate inválido ({:?})",
                                    entry.name, result.status
                                ),
                            ));
                        }
                    }
                }
            }
        }
        if total != entry.size {
            return Err(ZipError::new(
                ZipErrorKind::Checksum,
                format!(
                    "`{}`: {} bytes extraídos, {} declarados",
                    entry.name, total, entry.size
                ),
            ));
        }
        let actual = hasher.finish();
        if actual != entry.crc32 {
            return Err(ZipError::new(
                ZipErrorKind::Checksum,
                format!(
                    "`{}`: CRC-32 {actual:#010x}, declarado {:#010x}",
                    entry.name, entry.crc32
                ),
            ));
        }
        Ok(())
    }

    /// Conteúdo descompactado de `entry`, com no máximo `limit` bytes.
    /// Confere o tamanho declarado e o CRC-32. Pre-allocates conservatively
    /// for `Deflated` entries to avoid repeated doubling copies.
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
                // Bomb-safe initial reservation: cap by 3x compressed size while never
                // exceeding declared entry.size or caller limit.
                let initial = (entry.compressed_size.saturating_mul(3))
                    .max(entry.compressed_size)
                    .min(entry.size)
                    .min(limit) as usize;
                let mut inflated = Vec::with_capacity(initial);
                let mut state = InflateState::new_boxed(DataFormat::Raw);
                let mut in_pos = 0usize;
                let mut out_pos = 0usize;
                loop {
                    if out_pos == inflated.len() {
                        let remaining = (entry.size as usize).saturating_sub(out_pos);
                        let grow = if remaining == 0 {
                            1
                        } else if out_pos == 0 {
                            initial.max(STREAM_BUF).min(remaining)
                        } else {
                            remaining.min(inflated.len().max(STREAM_BUF))
                        };
                        inflated.resize(out_pos + grow, 0);
                    }
                    let result = inflate(
                        &mut state,
                        &raw[in_pos..],
                        &mut inflated[out_pos..],
                        MZFlush::None,
                    );
                    in_pos += result.bytes_consumed;
                    out_pos += result.bytes_written;
                    if out_pos as u64 > entry.size {
                        return Err(ZipError::new(
                            ZipErrorKind::Checksum,
                            format!("`{}`: deflate maior que o declarado", entry.name),
                        ));
                    }
                    match result.status {
                        Ok(MZStatus::StreamEnd) => {
                            inflated.truncate(out_pos);
                            break;
                        }
                        Ok(MZStatus::Ok) => {
                            if result.bytes_consumed == 0 && result.bytes_written == 0 {
                                return Err(ZipError::new(
                                    ZipErrorKind::Checksum,
                                    format!("`{}`: deflate truncado ou sem progresso", entry.name),
                                ));
                            }
                        }
                        Ok(MZStatus::NeedDict) | Err(_) => {
                            return Err(ZipError::new(
                                ZipErrorKind::Checksum,
                                format!(
                                    "`{}`: deflate inválido ({:?})",
                                    entry.name, result.status
                                ),
                            ));
                        }
                    }
                }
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
