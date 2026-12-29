use super::{Entry, Method, ZipArchive, ZipError, ZipErrorKind};
use crate::shared::algorithms::checksum::{Crc32, crc32};
use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZFlush, MZStatus, StreamResult};
use std::borrow::Cow;

const STREAM_BUF: usize = 64 * 1024;

fn corrupt(entry: &Entry, why: impl std::fmt::Display) -> ZipError {
    ZipError::new(ZipErrorKind::Checksum, format!("`{}`: {why}", entry.name))
}

/// A stream that passed its declared size stops before its end.
fn within(entry: &Entry, produced: u64) -> Result<(), ZipError> {
    if produced > entry.size {
        return Err(corrupt(entry, "deflate maior que o declarado"));
    }
    Ok(())
}

fn whole(entry: &Entry, produced: u64) -> Result<(), ZipError> {
    if produced != entry.size {
        let declared = entry.size;
        return Err(corrupt(
            entry,
            format_args!("{produced} bytes extraídos, {declared} declarados"),
        ));
    }
    Ok(())
}

fn intact(entry: &Entry, actual: u32) -> Result<(), ZipError> {
    if actual != entry.crc32 {
        let declared = entry.crc32;
        return Err(corrupt(
            entry,
            format_args!("CRC-32 {actual:#010x}, declarado {declared:#010x}"),
        ));
    }
    Ok(())
}

/// Whether a step of the inflater was the last one. The caller already took
/// what the step produced and checked it with [`within`].
fn ended(entry: &Entry, step: &StreamResult) -> Result<bool, ZipError> {
    match step.status {
        Ok(MZStatus::StreamEnd) => Ok(true),
        Ok(MZStatus::Ok) if step.bytes_consumed == 0 && step.bytes_written == 0 => {
            Err(corrupt(entry, "deflate truncado ou sem progresso"))
        }
        Ok(MZStatus::Ok) => Ok(false),
        Ok(MZStatus::NeedDict) | Err(_) => Err(corrupt(
            entry,
            format_args!("deflate inválido ({:?})", step.status),
        )),
    }
}

impl<'a> ZipArchive<'a> {
    /// The bytes of `entry` in the archive, if its content may be extracted.
    /// `parse_central` already checked where they begin and end.
    fn admitted(&self, entry: &Entry, limit: u64) -> Result<&'a [u8], ZipError> {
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
        Ok(&self.bytes[start..start + entry.compressed_size as usize])
    }

    /// Streams the decompressed bytes of `entry` through `on_chunk` using at most
    /// a 64 KiB scratch buffer (zero-copy slice for `Stored`), verifying exact
    /// declared length and IEEE CRC-32.
    pub(crate) fn read_stream(
        &self,
        entry: &Entry,
        limit: u64,
        mut on_chunk: impl FnMut(&[u8]),
    ) -> Result<(), ZipError> {
        let raw = self.admitted(entry, limit)?;
        let mut hasher = Crc32::new();
        match entry.method {
            Method::Stored => {
                // Nothing of a stored entry goes out before its size matches.
                whole(entry, raw.len() as u64)?;
                hasher.update(raw);
                on_chunk(raw);
            }
            Method::Deflated => {
                let mut state = InflateState::new_boxed(DataFormat::Raw);
                let mut out = [0u8; STREAM_BUF];
                let mut in_pos = 0usize;
                let mut total = 0u64;
                loop {
                    let result = inflate(&mut state, &raw[in_pos..], &mut out, MZFlush::None);
                    in_pos += result.bytes_consumed;
                    if result.bytes_written > 0 {
                        total = total.saturating_add(result.bytes_written as u64);
                        within(entry, total)?;
                        let chunk = &out[..result.bytes_written];
                        hasher.update(chunk);
                        on_chunk(chunk);
                    }
                    if ended(entry, &result)? {
                        break;
                    }
                }
                whole(entry, total)?;
            }
        }
        intact(entry, hasher.finish())
    }

    /// Conteúdo descompactado de `entry`, com no máximo `limit` bytes.
    /// Confere o tamanho declarado e o CRC-32. Pre-allocates conservatively
    /// for `Deflated` entries to avoid repeated doubling copies.
    pub(crate) fn read(&self, entry: &Entry, limit: u64) -> Result<Cow<'a, [u8]>, ZipError> {
        let raw = self.admitted(entry, limit)?;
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
                    within(entry, out_pos as u64)?;
                    if ended(entry, &result)? {
                        inflated.truncate(out_pos);
                        break;
                    }
                }
                Cow::Owned(inflated)
            }
        };
        whole(entry, data.len() as u64)?;
        intact(entry, crc32(&data))?;
        Ok(data)
    }
}
